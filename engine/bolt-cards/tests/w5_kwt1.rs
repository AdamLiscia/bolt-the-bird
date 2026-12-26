//! Cards push 5, core lane kwt1 (round 2): the cards its pieces unlock (src/scripts/w5_kwt1.rs).
//! Helpers copied from tests/w5_cond.rs and tests/w5_post1.rs.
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

/// Two seats with plenty of mana (six of each basic land).
fn game2() -> Game {
    game_with(2, 6)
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

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.objects[x.0 as usize].counters
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

/// `Yes` when offered, else the first legal action.
fn yes(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::Yes) {
        Action::Yes
    } else {
        l[0]
    }
}

/// `No` when offered, else the first legal action.
fn no(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::No) {
        Action::No
    } else {
        l[0]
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

fn settle(g: &mut Game) {
    run(g, first);
}

/// Passes until `done` (no attacks or blocks; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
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
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

fn to_attacks(g: &mut Game) {
    advance(g, |g| {
        matches!(g.pending, Pending::DeclareAttackers(_)) || g.step == Step::Main2
    });
}

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// The active seat attacks seat `q` with `attackers`, unblocked, through combat damage.
fn attack_seat(g: &mut Game, attackers: &[ObjId], q: usize) {
    to_attacks(g);
    for &a in attackers {
        let at = Action::AttackPlayer(a, q);
        act(g, if legal(g, at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| g.step == Step::Main2);
}

/// Answers the first target offered of `want` (else `f`).
fn pick_or(want: Vec<Target>, f: fn(&Game) -> Action) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| f(g))
    }
}

fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    pick_or(want, first)
}

fn obj(x: ObjId) -> Target {
    Target::Object(x)
}

/// Casts `card` with `action`, answering targets with `want`, and resolves everything.
fn cast_at(g: &mut Game, action: Action, want: Vec<Target>) {
    act(g, action);
    run(g, pick(want));
}

/// Passes priority around until seat `q` has it.
fn priority_to(g: &mut Game, q: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(q) {
        guard += 1;
        assert!(guard < 20, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// Player 0 casts Surgical Precision's "draw a card and gain 2 life" mode (a dilemma).
fn dilemma(g: &mut Game) {
    let c = hand(g, 0, "Surgical Precision");
    act(g, Action::CastModal(c, 1));
    settle(g);
}

// ---- attacks and isn't blocked ----

#[test]
fn guiltfeeder_drains_by_the_defenders_graveyard_four_seats() {
    supported("Guiltfeeder");
    let mut g = game_with(4, 1);
    let gf = put(&mut g, 0, "Guiltfeeder");
    for _ in 0..3 {
        graveyard(&mut g, 2, "Grizzly Bears");
    }
    graveyard(&mut g, 1, "Grizzly Bears");
    attack_seat(&mut g, &[gf], 2);
    assert_eq!(life(&g), vec![40, 40, 37, 40], "seat 2's three cards");
}

// ---- dilemmas ----

#[test]
fn elim_garak_drains_two_on_a_modal_spell_only() {
    supported("Elim Garak, Simple Tailor");
    let mut g = game_with(4, 4);
    put(&mut g, 0, "Elim Garak, Simple Tailor");
    let d = hand(&mut g, 0, "Divination");
    act(&mut g, Action::Cast(d));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 40, 40, 40], "not modal: no dilemma");
    dilemma(&mut g);
    assert_eq!(life(&g), vec![44, 38, 38, 38], "2 from Garak, 2 from the spell");
}

#[test]
fn obsidian_order_operative_drains_one() {
    supported("Obsidian Order Operative");
    let mut g = game2();
    put(&mut g, 0, "Obsidian Order Operative");
    dilemma(&mut g);
    assert_eq!(life(&g), vec![43, 39]);
}

#[test]
fn seven_of_nine_draws_on_a_dilemma() {
    supported("Seven of Nine");
    let mut g = game2();
    put(&mut g, 0, "Seven of Nine");
    let before = hand_len(&g, 0);
    dilemma(&mut g);
    assert_eq!(hand_len(&g, 0), before + 2, "the spell's card and Seven's");
}

#[test]
fn melkotian_adjudicator_grows_on_each_dilemma() {
    supported("Melkotian Adjudicator");
    let mut g = game2();
    let m = put(&mut g, 0, "Melkotian Adjudicator");
    dilemma(&mut g);
    dilemma(&mut g);
    assert_eq!(counters(&g, m), 2);
}

#[test]
fn jett_reno_grows_on_a_dilemma_and_draws_when_tapped_at_power_four() {
    supported("Jett Reno, Problem Solver");
    let mut g = game2();
    let j = put(&mut g, 0, "Jett Reno, Problem Solver");
    dilemma(&mut g);
    assert_eq!(counters(&g, j), 1);
    let before = hand_len(&g, 0);
    attack_seat(&mut g, &[j], 1);
    assert_eq!(hand_len(&g, 0), before, "power 2: surveil, no draw");
    let mut g = game2();
    let j = put(&mut g, 0, "Jett Reno, Problem Solver");
    g.objects[j.0 as usize].counters = 3;
    let before = hand_len(&g, 0);
    attack_seat(&mut g, &[j], 1);
    assert_eq!(hand_len(&g, 0), before + 1, "power 4: draw instead");
}

#[test]
fn gabriel_lorca_returns_from_the_graveyard_for_b() {
    supported("Gabriel Lorca, Mirror Menace");
    let mut g = game2();
    let l = graveyard(&mut g, 0, "Gabriel Lorca, Mirror Menace");
    let c = hand(&mut g, 0, "Surgical Precision");
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, yes);
    assert_eq!(zone(&g, l), Zone::Hand);
    // On the battlefield it doesn't trigger.
    let mut g = game2();
    let l = put(&mut g, 0, "Gabriel Lorca, Mirror Menace");
    dilemma(&mut g);
    assert_eq!(zone(&g, l), Zone::Battlefield);
    // Declining to pay leaves it.
    let mut g = game2();
    let l = graveyard(&mut g, 0, "Gabriel Lorca, Mirror Menace");
    let c = hand(&mut g, 0, "Surgical Precision");
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, no);
    assert_eq!(zone(&g, l), Zone::Graveyard);
}

#[test]
fn tell_me_what_you_see_punishes_a_refusal_and_returns_on_a_dilemma() {
    supported("Tell Me What You See");
    let mut g = game_with(4, 4);
    let t = hand(&mut g, 0, "Tell Me What You See");
    act(&mut g, Action::Cast(t));
    let before = hand_len(&g, 0);
    run(&mut g, pick_or(vec![Target::Player(2)], no));
    assert_eq!(life(&g)[2], 36, "seat 2 refused: loses 4");
    assert_eq!(hand_len(&g, 0), before, "no draw");
    assert_eq!(zone(&g, t), Zone::Battlefield);
    let c = hand(&mut g, 0, "Surgical Precision");
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, yes);
    assert_eq!(zone(&g, t), Zone::Hand, "returned on the dilemma");
}

#[test]
fn the_caretaker_casts_from_an_opponents_library_after_a_dilemma() {
    supported("The Caretaker");
    // No dilemma this turn: nothing at the end step (checked before seat 1's draw).
    let mut g = game2();
    put(&mut g, 0, "The Caretaker");
    g.add_card(1, cid("Grizzly Bears"), Zone::Library);
    let land = g.add_card(1, cid("Plains"), Zone::Library); // the top card
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(zone(&g, land), Zone::Library);
    // A dilemma: the Plains is exiled, and the Grizzly Bears cast free.
    let mut g = game2();
    put(&mut g, 0, "The Caretaker");
    let bears = g.add_card(1, cid("Grizzly Bears"), Zone::Library);
    let land = g.add_card(1, cid("Plains"), Zone::Library);
    dilemma(&mut g);
    // Through the end step, casting the Grizzly Bears in the free-cast window.
    let mut guard = 0;
    while g.turn != 4 {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::FreeCast(_) if legal(&g, Action::Cast(bears)) => Action::Cast(bears),
            Pending::Priority(_) => Action::PassPriority,
            _ => first(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(zone(&g, land), Zone::Exile, "exiled until a nonland card");
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(g.objects[bears.0 as usize].controller, 0);
}

// ---- casts ----

#[test]
fn bygone_bishop_investigates_for_small_creature_spells() {
    supported("Bygone Bishop");
    let mut g = game2();
    put(&mut g, 0, "Bygone Bishop");
    let b = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(b));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
    let a = hand(&mut g, 0, "Serra Angel");
    act(&mut g, Action::Cast(a));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1, "mana value 5");
    let s = hand(&mut g, 0, "Divination");
    act(&mut g, Action::Cast(s));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1, "not a creature spell");
}

#[test]
fn solarium_sentry_gains_on_an_opponents_cheap_spell() {
    supported("Solarium Sentry");
    let mut g = game2();
    put(&mut g, 1, "Solarium Sentry");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_at(&mut g, Action::Cast(bolt), vec![Target::Player(1)]);
    assert_eq!(life(&g), vec![40, 39], "2 gained, 3 dealt");
    let d = hand(&mut g, 0, "Divination");
    act(&mut g, Action::Cast(d));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 39], "mana value 3");
}

#[test]
fn tokka_and_rahzar_hit_a_player_who_paid_less_than_the_mana_value() {
    supported("Tokka & Rahzar, Terrible Twos");
    let mut g = game_with(4, 4);
    put(&mut g, 0, "Tokka & Rahzar, Terrible Twos");
    for _ in 0..4 {
        put(&mut g, 0, "Memnite");
    }
    let f = hand(&mut g, 0, "Frogmite");
    act(&mut g, Action::Cast(f));
    settle(&mut g);
    assert_eq!(life(&g), vec![37, 40, 40, 40], "Frogmite for {{0}}: its caster");
    let b = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(b));
    settle(&mut g);
    assert_eq!(life(&g), vec![37, 40, 40, 40], "paid in full");
}

#[test]
fn colleen_wing_grows_when_your_spell_targets_your_creature() {
    supported("Colleen Wing, Street Samurai");
    let mut g = game2();
    let cw = put(&mut g, 0, "Colleen Wing, Street Samurai");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let gg = hand(&mut g, 0, "Giant Growth");
    cast_at(&mut g, Action::Cast(gg), vec![obj(theirs)]);
    assert_eq!(counters(&g, cw), 0, "an opponent's creature");
    let gg = hand(&mut g, 0, "Giant Growth");
    cast_at(&mut g, Action::Cast(gg), vec![obj(cw)]);
    assert_eq!(counters(&g, cw), 1);
}

// ---- entering permanents ----

#[test]
fn conquest_mission_makes_borgs_for_nontoken_artifacts() {
    supported("Conquest Mission");
    let mut g = game2();
    let m = put(&mut g, 0, "Conquest Mission");
    let a = hand(&mut g, 0, "Memnite");
    act(&mut g, Action::Cast(a));
    settle(&mut g);
    assert_eq!(
        tokens(&g, 0, "Borg").len(),
        1,
        "the Borg token doesn't trigger it again"
    );
    assert_eq!(g.objects[m.0 as usize].quest, 1);
    g.objects[m.0 as usize].quest = 5;
    let a = hand(&mut g, 0, "Memnite");
    act(&mut g, Action::Cast(a));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Borg").len(), 3, "six counters: two more");
    let b = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(b));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Borg").len(), 3, "not an artifact");
}

#[test]
fn arni_gets_the_entering_creatures_power() {
    supported("Arni, Renowned Champion");
    let mut g = game2();
    let arni = put(&mut g, 0, "Arni, Renowned Champion");
    let a = hand(&mut g, 0, "Serra Angel");
    act(&mut g, Action::Cast(a));
    settle(&mut g);
    assert_eq!(g.power(arni), 5);
    let theirs = hand(&mut g, 1, "Grizzly Bears");
    let _ = theirs;
}

#[test]
fn pyrogoyf_deals_its_power_when_it_enters() {
    supported("Pyrogoyf");
    let mut g = game2();
    graveyard(&mut g, 1, "Grizzly Bears"); // creature
    graveyard(&mut g, 1, "Plains"); // land
    graveyard(&mut g, 1, "Divination"); // sorcery
    let p = hand(&mut g, 0, "Pyrogoyf");
    act(&mut g, Action::Cast(p));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(g.power(p), 3);
    assert_eq!(life(&g)[1], 37);
}

#[test]
fn koth_gains_on_landfall_and_grows_on_plains() {
    supported("Koth of the Homestead");
    let mut g = game_with(2, 0);
    let k = put(&mut g, 0, "Koth of the Homestead");
    let p = hand(&mut g, 0, "Plains");
    act(&mut g, Action::PlayLand(p));
    run(&mut g, pick(vec![obj(k)]));
    assert_eq!(life(&g)[0], 41);
    assert_eq!(counters(&g, k), 1);
    advance(&mut g, |g| {
        g.turn == 5 && g.step == Step::Main1 && g.pending == Pending::Priority(0)
    });
    let i = hand(&mut g, 0, "Island");
    act(&mut g, Action::PlayLand(i));
    settle(&mut g);
    assert_eq!(life(&g)[0], 42);
    assert_eq!(counters(&g, k), 1, "not a Plains");
}

#[test]
fn wingmantle_chaplain_makes_birds_for_defenders() {
    supported("Wingmantle Chaplain");
    let mut g = game2();
    put(&mut g, 0, "Wall of Omens");
    let w = hand(&mut g, 0, "Wingmantle Chaplain");
    act(&mut g, Action::Cast(w));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Bird").len(), 2, "the Wall and the Chaplain");
    let wall = hand(&mut g, 0, "Wall of Omens");
    act(&mut g, Action::Cast(wall));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Bird").len(), 3);
    let b = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(b));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Bird").len(), 3, "no defender");
}

#[test]
fn sigil_captain_grows_only_one_one_creatures() {
    supported("Sigil Captain");
    let mut g = game2();
    put(&mut g, 0, "Sigil Captain");
    let e = hand(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::Cast(e));
    settle(&mut g);
    assert_eq!(counters(&g, e), 2);
    let b = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(b));
    settle(&mut g);
    assert_eq!(counters(&g, b), 0);
}

/// The counters a creature enters with are on it as it enters (CR 614.1c, 614.12): Walking
/// Ballista for X=1 is a 1/1 then, and gets Sigil Captain's two.
#[test]
fn sigil_captain_sees_the_counters_it_enters_with_ballista() {
    let mut g = game2();
    put(&mut g, 0, "Sigil Captain");
    let b = hand(&mut g, 0, "Walking Ballista");
    act(&mut g, Action::CastX(b, 1));
    settle(&mut g);
    assert_eq!(zone(&g, b), Zone::Battlefield);
    assert_eq!(counters(&g, b), 3);
    assert_eq!((g.power(b), g.toughness(b)), (3, 3));
}

/// A 1/1 that enters with Metallic Mimic's counter is a 2/2 as it enters: nothing.
#[test]
fn sigil_captain_sees_the_counters_it_enters_with_mimic() {
    let mut g = game2();
    put(&mut g, 0, "Sigil Captain");
    let mimic = put(&mut g, 0, "Metallic Mimic");
    g.objects[mimic.0 as usize].chosen_type = Some("Elf".to_string());
    let e = hand(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::Cast(e));
    settle(&mut g);
    assert_eq!(counters(&g, e), 1, "only Mimic's");
    assert_eq!((g.power(e), g.toughness(e)), (2, 2));
}

/// "If that creature is 1/1" is checked again on resolution.
#[test]
fn sigil_captain_checks_the_size_again_on_resolution() {
    let mut g = game2();
    put(&mut g, 0, "Sigil Captain");
    let e = hand(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::Cast(e));
    // Resolve the Elves, then pump them in response to the trigger.
    let mut guard = 0;
    while zone(&g, e) != Zone::Battlefield {
        guard += 1;
        assert!(guard < 20);
        act(&mut g, Action::PassPriority);
    }
    while g.items.is_empty() {
        act(&mut g, Action::PassPriority);
    }
    let gg = hand(&mut g, 0, "Giant Growth");
    priority_to(&mut g, 0);
    act(&mut g, Action::Cast(gg));
    run(&mut g, pick(vec![obj(e)]));
    assert_eq!(counters(&g, e), 0, "4/4 as it resolved");
}

#[test]
fn gideon_the_oathless_pings_the_player_whose_creature_entered_or_who_activated_loyalty() {
    supported("Gideon the Oathless");
    let mut g = game_with(4, 4);
    put(&mut g, 0, "Gideon the Oathless");
    let mine = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(mine));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 40, 40, 40], "your own creature");
    turn_of(&mut g, 5, 2);
    let b = hand(&mut g, 2, "Grizzly Bears");
    act(&mut g, Action::Cast(b));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 40, 39, 40], "seat 2's creature");
    let e = put(&mut g, 2, "Elspeth Tirel");
    g.objects[e.0 as usize].loyalty = 4;
    act(&mut g, Action::Loyalty(e, 1)); // −2: three Soldiers (no life gained)
    settle(&mut g);
    assert_eq!(
        life(&g),
        vec![40, 40, 35, 40],
        "1 for seat 2's loyalty ability, 1 for each of its three Soldiers"
    );
}

// ---- combat damage by a group ----

#[test]
fn keeper_of_fables_draws_for_non_humans_only_four_seats() {
    supported("Keeper of Fables");
    let mut g = game_with(4, 1);
    put(&mut g, 0, "Keeper of Fables");
    let human = put(&mut g, 0, "Charity Extractor");
    let before = hand_len(&g, 0);
    attack_seat(&mut g, &[human], 2);
    assert_eq!(hand_len(&g, 0), before, "a Human");
    turn_of(&mut g, 7, 0);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let before = hand_len(&g, 0);
    attack_seat(&mut g, &[bears, human], 2);
    assert_eq!(hand_len(&g, 0), before + 1, "once for the player");
}

// ---- loyalty activations ----

#[test]
fn way_of_the_mind_sculptor_empowers_jace_and_draws_on_a_big_minus() {
    supported("Way of the Mind Sculptor");
    let mut g = game2();
    let w = hand(&mut g, 0, "Way of the Mind Sculptor");
    act(&mut g, Action::Cast(w));
    settle(&mut g);
    let jace = g
        .permanents(0)
        .find(|&x| g.is_token(x) && g.types_of(x).planeswalker)
        .expect("a Jace token");
    assert_eq!(g.objects[jace.0 as usize].loyalty, 5);
    let before = hand_len(&g, 0);
    act(&mut g, Action::Loyalty(jace, 1)); // −3: draw a card
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), before + 2, "Jace's card and Way's");
    let mut g = game2();
    let w = hand(&mut g, 0, "Way of the Mind Sculptor");
    act(&mut g, Action::Cast(w));
    settle(&mut g);
    let jace = g
        .permanents(0)
        .find(|&x| g.is_token(x) && g.types_of(x).planeswalker)
        .expect("a Jace token");
    let before = hand_len(&g, 0);
    act(&mut g, Action::Loyalty(jace, 0)); // −1: surveil 1
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), before, "one counter removed");
}

// ---- storied ----

/// Three artifacts, legendaries and/or Sagas with a storied permanent: an enduring story. The
/// storied cards here are all legendary: with Sol Ring and a cast Memnite that's three (casting and
/// resolving Memnite runs state-based actions, still in the main phase).
fn story(g: &mut Game) {
    put(g, 0, "Sol Ring");
    let m = hand(g, 0, "Memnite");
    act(g, Action::Cast(m));
    settle(g);
}

#[test]
fn fili_pumps_with_a_story_and_makes_dwarves() {
    supported("Fíli the Pathfinder");
    let mut g = game2();
    let f = hand(&mut g, 0, "Fíli the Pathfinder");
    act(&mut g, Action::Cast(f));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Dwarf").len(), 1);
    assert_eq!(g.power(f), 2, "no story yet");
    let bears = put(&mut g, 0, "Grizzly Bears");
    story(&mut g);
    assert!(g.w5ckw.enduring[0]);
    assert_eq!((g.power(f), g.toughness(f)), (3, 3));
    assert_eq!(g.power(bears), 3);
    // The story stays when the permanents go.
    let ring = g
        .permanents(0)
        .find(|&x| g.def_of(x).name == "Sol Ring")
        .expect("Sol Ring");
    let sh = hand(&mut g, 0, "Shatter");
    cast_at(&mut g, Action::Cast(sh), vec![obj(ring)]);
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    assert_eq!(g.power(bears), 3);
}

#[test]
fn ori_gets_plus_one_and_vigilance_with_a_story() {
    supported("Ori, Keeper of Songs");
    let mut g = game2();
    let o = put(&mut g, 0, "Ori, Keeper of Songs");
    assert!(!g.keywords(o).has(Keywords::VIGILANCE));
    story(&mut g);
    assert_eq!(g.power(o), 4);
    assert!(g.keywords(o).has(Keywords::VIGILANCE));
}

#[test]
fn oin_gets_haste_with_a_story_and_loots() {
    supported("Óin the Brave");
    let mut g = game2();
    let o = put(&mut g, 0, "Óin the Brave");
    story(&mut g);
    assert_eq!(g.power(o), 2);
    assert!(g.keywords(o).has(Keywords::HASTE));
    hand(&mut g, 0, "Grizzly Bears");
    let before = hand_len(&g, 0);
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, 0) | Action::ActivateWith(x, 0, _) if *x == o))
        .expect("the loot");
    act(&mut g, a);
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), before, "discard one, draw one");
}

#[test]
fn bombur_untaps_only_with_a_story() {
    supported("Bombur, Gentle Dreamer");
    let mut g = game2();
    let b = put(&mut g, 0, "Bombur, Gentle Dreamer");
    g.objects[b.0 as usize].tapped = true;
    turn_of(&mut g, 5, 0);
    assert!(g.objects[b.0 as usize].tapped, "no story");
    story(&mut g);
    turn_of(&mut g, 7, 0);
    assert!(!g.objects[b.0 as usize].tapped);
}

#[test]
fn dain_taxes_attacks_on_you_with_a_story() {
    supported("Dáin, Lord of the Iron Hills");
    let mut g = game2();
    put(&mut g, 0, "Dáin, Lord of the Iron Hills");
    assert_eq!(g.attack_tax(0, false), 0);
    story(&mut g);
    assert_eq!(g.attack_tax(0, false), 1);
    assert_eq!(g.attack_tax(0, true), 0, "not your planeswalkers");
}

#[test]
fn thorin_gives_ward_with_a_story() {
    supported("Thorin Oakenshield");
    let mut g = game2();
    put(&mut g, 0, "Thorin Oakenshield");
    let bears = put(&mut g, 0, "Grizzly Bears");
    story(&mut g);
    turn_of(&mut g, 4, 1);
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    // Seat 1 declines to pay the ward: the Bolt is countered.
    run(&mut g, pick_or(vec![obj(bears)], no));
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(zone(&g, bolt), Zone::Graveyard);
}

#[test]
fn every_lane_w5_kwt1_card_is_supported() {
    for name in bolt_cards::scripts::W5_KWT1_SCRIPTED {
        supported(name);
    }
    // Still parked (each needs more than these pieces):
    // Captain Benjamin Sisko: [needs:zone-cast] casting from among the exiled top five (the dilemma
    //   count for its end-step Officers is W5cKwt1State::dilemmas now).
    // Feline Sovereign: [needs:other] protection from Dogs.
    // Scrap Trawler: [needs:other] "artifact card with lesser mana value" than the one that died.
    // Sword of Hours: [needs:other] a d12 roll compared with the damage dealt.
}

/// Only this lane's cards use core lane kwt1's pieces (`When::LaneW5cKwt1`, `Condition::W5cKwt1`,
/// `StaticCondition::W5cKwt1EnduringStory`, `Effect::LaneW5cKwt1`, `W5cKwt1Ext`).
#[test]
fn only_lane_w5_kwt1_cards_use_the_kwt1_pieces() {
    let cmd = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W5_KWT1_SCRIPTED;
    for d in cmd.defs.iter() {
        let faces: Vec<&CardDef> = std::iter::once(d).chain(d.back.as_deref()).collect();
        let uses = faces.iter().any(|f| {
            f.lp_pb.w5c_kwt1 != Default::default() || {
                let s = format!(
                    "{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
                    f.spell, f.kicked_spell, f.modes, f.triggers, f.activated, f.statics, f.omen
                );
                s.contains("LaneW5cKwt1") || s.contains("W5cKwt1(") || s.contains("W5cKwt1EnduringStory")
            }
        });
        if uses {
            assert!(
                mine.contains(&d.name.as_str()),
                "{} uses lane kwt1's pieces",
                d.name
            );
        }
    }
}
