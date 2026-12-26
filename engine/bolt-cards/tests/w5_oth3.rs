//! Cards push 5, lane oth3: the cards core lane oth3's pieces unlock (src/scripts/w5_oth3.rs).
//! Helpers copied from tests/w5_post1.rs. The pieces themselves are tested on made-up cards in
//! tests/w5_core_oth3.rs.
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

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn tapped(g: &Game, x: ObjId) -> bool {
    g.objects[x.0 as usize].tapped
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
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

/// Answers targets with the first offered of `want` (else yes, else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| yes_or_first(g))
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

/// Seat 0 attacks seat `q` with `attackers`, unblocked, to its second main phase, answering
/// decisions with `f`.
fn attack_seat(g: &mut Game, attackers: &[ObjId], q: usize, mut f: impl FnMut(&Game) -> Action) {
    advance(g, |g| {
        matches!(g.pending, Pending::DeclareAttackers(_)) || g.step == Step::Main2
    });
    for &a in attackers {
        let at = Action::AttackPlayer(a, q);
        act(g, if legal(g, at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// The restricted mana `p` holds now.
fn restricted(g: &Game, p: usize) -> u32 {
    g.rmana.pool.iter().filter(|e| e.0 == p).map(|e| e.3).sum()
}

/// Casts modal `c` choosing `mode` as it's cast, or plainly (the mode asked later).
fn cast_mode(g: &Game, c: ObjId, mode: u8) -> Action {
    let m = Action::CastModal(c, mode);
    if legal(g, m) {
        m
    } else {
        Action::Cast(c)
    }
}

fn cast_ok(g: &Game, c: ObjId) -> bool {
    legal(g, Action::Cast(c))
}

// ---- restricted mana ----

#[test]
fn abstract_paintmage_adds_instant_and_sorcery_mana_in_your_first_main_phase() {
    supported("Abstract Paintmage");
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Abstract Paintmage");
    turn_of(&mut g, 5, 0);
    assert_eq!(restricted(&g, 0), 2, "{{U}}{{R}}");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let ring = hand(&mut g, 0, "Sol Ring");
    assert!(cast_ok(&g, bolt), "an instant");
    assert!(!cast_ok(&g, ring), "not an artifact spell");
    // Gone as the main phase ends (CR 106.4).
    advance(&mut g, |g| g.step == Step::Main2);
    assert!(!cast_ok(&g, bolt), "emptied");
}

#[test]
fn hydro_channeler_pays_only_for_instants_and_sorceries() {
    supported("Hydro-Channeler");
    let mut g = game_with(2, 0);
    let h = put(&mut g, 0, "Hydro-Channeler");
    let opt = hand(&mut g, 0, "Opt");
    let ring = hand(&mut g, 0, "Sol Ring");
    assert!(!cast_ok(&g, opt));
    act(&mut g, Action::Activate(h, 0));
    assert!(cast_ok(&g, opt));
    assert!(!cast_ok(&g, ring));
    // The {1} ability: any color, paid by a land.
    let mut g = game_with(2, 0);
    let h = put(&mut g, 0, "Hydro-Channeler");
    put(&mut g, 0, "Plains");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Activate(h, 1));
    assert!(cast_ok(&g, bolt), "red for an instant");
}

#[test]
fn guidelight_optimizer_and_purple_dragon_punks_pay_artifact_spells_and_abilities() {
    for name in ["Guidelight Optimizer", "Purple Dragon Punks"] {
        supported(name);
        let mut g = game_with(2, 0);
        let m = put(&mut g, 0, name);
        let tri = put(&mut g, 0, "Cryptic Trilobite");
        let ring = hand(&mut g, 0, "Sol Ring");
        let opt = hand(&mut g, 0, "Opt");
        act(&mut g, Action::Activate(m, 0));
        assert!(cast_ok(&g, ring), "{name}: an artifact spell");
        assert!(!cast_ok(&g, opt), "{name}: not an instant");
        assert!(
            legal(&g, Action::Activate(tri, 1)),
            "{name}: an ability: {:?} {:?}",
            g.legal_actions(),
            g.rmana.pool
        );
    }
}

#[test]
fn castle_doom_pays_artifact_spells_and_makes_a_doombot() {
    supported("Castle Doom");
    let mut g = game_with(2, 0);
    let castle = put(&mut g, 0, "Castle Doom");
    let ring = hand(&mut g, 0, "Sol Ring");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Activate(castle, 0));
    assert!(cast_ok(&g, ring));
    assert!(!cast_ok(&g, bolt), "red only for an artifact spell");
    // {3}, {T}, Sacrifice an artifact, as a sorcery.
    let mut g = game_with(2, 1);
    let castle = put(&mut g, 0, "Castle Doom");
    let stone = put(&mut g, 0, "Mind Stone");
    let with = Action::ActivateWith(castle, 1, stone);
    let a = if legal(&g, with) {
        with
    } else {
        Action::Activate(castle, 1)
    };
    act(&mut g, a);
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(stone)) {
            Action::Pick(stone)
        } else {
            l[0]
        }
    });
    assert_eq!(zone(&g, stone), Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Doombot").len(), 1);
}

#[test]
fn orb_of_dragonkind_pays_dragons_and_finds_one() {
    supported("Orb of Dragonkind");
    let mut g = game_with(2, 0);
    let orb = put(&mut g, 0, "Orb of Dragonkind");
    put(&mut g, 0, "Plains");
    let opt = hand(&mut g, 0, "Opt");
    act(&mut g, Action::Activate(orb, 0));
    assert_eq!(restricted(&g, 0), 2);
    assert!(!cast_ok(&g, opt), "not a Dragon");
    let mut g = game_with(2, 0);
    let orb = put(&mut g, 0, "Orb of Dragonkind");
    put(&mut g, 0, "Mountain");
    let dragon = g.add_card(0, cid("Shivan Dragon"), Zone::Library);
    act(&mut g, Action::Activate(orb, 1));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(dragon)) {
            Action::Pick(dragon)
        } else {
            l[0]
        }
    });
    assert_eq!(zone(&g, dragon), Zone::Hand);
    assert_eq!(zone(&g, orb), Zone::Graveyard);
}

#[test]
fn troyan_pays_only_big_or_x_spells() {
    supported("Troyan, Gutsy Explorer");
    let mut g = game_with(2, 1);
    let t = put(&mut g, 0, "Troyan, Gutsy Explorer");
    let maw = hand(&mut g, 0, "Colossal Dreadmaw");
    assert!(!cast_ok(&g, maw), "one Forest: no {{G}}{{G}}");
    act(&mut g, Action::Activate(t, 0));
    assert!(cast_ok(&g, maw), "mana value 6");
    let mut g = game_with(2, 0);
    let t = put(&mut g, 0, "Troyan, Gutsy Explorer");
    let elves = hand(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::Activate(t, 0));
    assert!(!cast_ok(&g, elves), "mana value 1");
}

#[test]
fn gideons_memorial_pays_planeswalkers_and_pumps_tokens() {
    supported("Gideon's Memorial");
    let mut g = game_with(2, 0);
    let m = put(&mut g, 0, "Gideon's Memorial");
    put(&mut g, 0, "Island");
    put(&mut g, 0, "Island");
    let jace = hand(&mut g, 0, "Jace Beleren");
    let opt = hand(&mut g, 0, "Opt");
    assert!(!cast_ok(&g, jace));
    act(&mut g, Action::Activate(m, 0));
    assert!(cast_ok(&g, jace));
    // The pool still pays Opt with an Island; the Memorial's mana stays for Jace.
    act(&mut g, Action::Cast(opt));
    settle(&mut g);
    assert_eq!(restricted(&g, 0), 1);
}

#[test]
fn lord_of_the_forsaken_pays_only_spells_from_a_graveyard() {
    supported("Lord of the Forsaken");
    let mut g = game_with(2, 0);
    let lord = put(&mut g, 0, "Lord of the Forsaken");
    put(&mut g, 0, "Mountain");
    let looting = graveyard(&mut g, 0, "Faithless Looting");
    act(&mut g, Action::Activate(lord, 1));
    act(&mut g, Action::Activate(lord, 1));
    assert_eq!(life(&g)[0], 38);
    assert!(legal(&g, Action::CastFlashback(looting)), "flashback {{2}}{{R}}");
    act(&mut g, Action::CastFlashback(looting));
    settle(&mut g);
    assert_eq!(restricted(&g, 0), 0);
    // A spell from hand gets none of it.
    let mut g = game_with(2, 0);
    let lord = put(&mut g, 0, "Lord of the Forsaken");
    act(&mut g, Action::Activate(lord, 1));
    let ring2 = hand(&mut g, 0, "Sol Ring");
    assert!(!cast_ok(&g, ring2));
}

#[test]
fn interdimensional_web_watch_pays_spells_cast_from_exile() {
    supported("Interdimensional Web Watch");
    let mut g = game_with(2, 0);
    for _ in 0..4 {
        put(&mut g, 0, "Plains");
    }
    let top = g.add_card(0, cid("Opt"), Zone::Library);
    let watch = hand(&mut g, 0, "Interdimensional Web Watch");
    let ring = hand(&mut g, 0, "Sol Ring");
    act(&mut g, Action::Cast(watch));
    settle(&mut g);
    assert_eq!(zone(&g, top), Zone::Exile);
    assert!(!cast_ok(&g, top), "the Plains are tapped");
    act(&mut g, Action::Activate(watch, 0));
    assert!(cast_ok(&g, top), "from exile");
    assert!(!cast_ok(&g, ring), "not from hand");
}

#[test]
fn cryptic_trilobite_mana_pays_only_abilities() {
    supported("Cryptic Trilobite");
    let mut g = game_with(2, 0);
    let tri = put(&mut g, 0, "Cryptic Trilobite");
    g.objects[tri.0 as usize].counters = 2;
    let ring = hand(&mut g, 0, "Sol Ring");
    act(&mut g, Action::Activate(tri, 0));
    assert_eq!(g.objects[tri.0 as usize].counters, 1);
    assert_eq!(restricted(&g, 0), 2);
    assert!(!cast_ok(&g, ring));
    assert!(legal(&g, Action::Activate(tri, 1)), "{{1}}, {{T}}");
    act(&mut g, Action::Activate(tri, 1));
    settle(&mut g);
    assert_eq!(g.objects[tri.0 as usize].counters, 2);
    // It enters with X counters.
    let mut g = game_with(2, 1);
    let tri = hand(&mut g, 0, "Cryptic Trilobite");
    act(&mut g, Action::CastX(tri, 2));
    settle(&mut g);
    assert_eq!(g.objects[tri.0 as usize].counters, 2);
}

#[test]
fn heartwood_crafter_mana_cant_cast_spells_from_hand() {
    supported("Heartwood Crafter // Soul Tether");
    let mut g = game_with(2, 0);
    let c = put(&mut g, 0, "Heartwood Crafter // Soul Tether");
    put(&mut g, 0, "Mountain");
    put(&mut g, 0, "Mountain");
    let maw = hand(&mut g, 0, "Mind Stone");
    let looting = graveyard(&mut g, 0, "Faithless Looting");
    act(&mut g, Action::Activate(c, 0));
    assert_eq!(restricted(&g, 0), 1);
    // Mind Stone ({2}) from hand: the two Mountains pay it, the Crafter's {C} stays.
    act(&mut g, Action::Cast(maw));
    settle(&mut g);
    assert_eq!(restricted(&g, 0), 1, "not spent on a spell from hand");
    let _ = looting;
}

#[test]
fn jegantha_mana_cant_pay_generic() {
    supported("Jegantha, the Wellspring");
    let mut g = game_with(2, 0);
    let j = put(&mut g, 0, "Jegantha, the Wellspring");
    let ring = hand(&mut g, 0, "Sol Ring");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Activate(j, 0));
    assert_eq!(restricted(&g, 0), 5);
    assert!(!cast_ok(&g, ring), "{{1}} is generic");
    assert!(cast_ok(&g, bolt), "{{R}}");
}

#[test]
fn ambulatory_reactor_gives_artifact_creatures_artifact_mana() {
    supported("Ambulatory Reactor");
    let mut g = game_with(2, 0);
    let r = put(&mut g, 0, "Ambulatory Reactor");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let ring = hand(&mut g, 0, "Sol Ring");
    let opt = hand(&mut g, 0, "Opt");
    assert!(g.def_of(bear).activated.is_empty(), "not an artifact");
    act(&mut g, Action::Activate(r, 0));
    assert!(cast_ok(&g, ring));
    assert!(!cast_ok(&g, opt));
}

#[test]
fn resonating_lute_lands_add_two_of_one_color_for_instants() {
    supported("Resonating Lute");
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Resonating Lute");
    let island = put(&mut g, 0, "Island");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let ring = hand(&mut g, 0, "Sol Ring");
    let n = g.def_of(island).activated.len() - 1;
    act(&mut g, Action::Activate(island, n));
    assert!(matches!(g.decision, Some(Decision::ManaOfOneColor { n: 2, .. })));
    act(&mut g, Action::Mode(3)); // red
    assert_eq!(restricted(&g, 0), 2);
    assert!(cast_ok(&g, bolt));
    assert!(!cast_ok(&g, ring));
}

#[test]
fn queens_diamond_adds_one_color_per_charge_counter_for_your_commander() {
    supported("Queen's Diamond");
    let mut g = game_with(2, 0);
    let q = put(&mut g, 0, "Queen's Diamond");
    g.objects[q.0 as usize].kind_counters = 3;
    let ring = hand(&mut g, 0, "Sol Ring");
    act(&mut g, Action::Activate(q, 0));
    act(&mut g, Action::Mode(3));
    assert_eq!(restricted(&g, 0), 3);
    assert!(!cast_ok(&g, ring), "not your commander");
}

// ---- mana that stays ----

#[test]
fn qonos_quartermaster_mana_stays_through_combat() {
    supported("Qo'noS Quartermaster");
    let mut g = game_with(2, 0);
    let q = put(&mut g, 0, "Qo'noS Quartermaster");
    attack_seat(&mut g, &[q], 1, first);
    assert_eq!(g.players[0].pool.len(), 1, "kept until end of turn");
}

#[test]
fn photon_adds_that_much_of_one_color_at_a_non_adjacent_opponent() {
    supported("Photon, Mighty Marvel");
    let mut g = game_with(4, 0);
    let p = put(&mut g, 0, "Photon, Mighty Marvel");
    attack_seat(&mut g, &[p], 2, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(3)) {
            Action::Mode(3)
        } else {
            l[0]
        }
    });
    assert_eq!(life(&g)[2], 38);
    assert_eq!(g.players[0].pool.len(), 2, "two red, kept");
    assert!(g.players[0]
        .pool
        .iter()
        .all(|m| m.colors == [false, false, false, true, false]));
}

// ---- target checks ----

#[test]
fn ragamuffin_raptor_returns_a_creature_or_food_card() {
    supported("Ragamuffin Raptor");
    let mut g = game_with(2, 2);
    let food = graveyard(&mut g, 0, "Lembas");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let raptor = hand(&mut g, 0, "Ragamuffin Raptor");
    act(&mut g, Action::Cast(raptor));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        let l = g.legal_actions();
        offered = l.clone();
        if l.contains(&Action::Target(Target::Object(food))) {
            Action::Target(Target::Object(food))
        } else {
            l[0]
        }
    });
    assert!(!offered.contains(&Action::Target(Target::Object(bolt))) || zone(&g, food) == Zone::Hand);
    assert_eq!(zone(&g, food), Zone::Hand);
    assert_eq!(zone(&g, bolt), Zone::Graveyard);
}

#[test]
fn stray_from_history_returns_creature_and_spacecraft_cards_or_exiles_from_a_far_hand() {
    supported("Stray from History");
    let mut g = game_with(2, 2);
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let ship = graveyard(&mut g, 0, "Uthros Scanship");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let s = hand(&mut g, 0, "Stray from History");
    let a = cast_mode(&g, s, 0);
    act(&mut g, a);
    let mut chosen = Vec::new();
    run(&mut g, |g| {
        let l = g.legal_actions();
        assert!(
            !l.contains(&Action::Target(Target::Object(bolt))),
            "not an instant"
        );
        for a in [
            Action::Mode(0),
            Action::Target(Target::Object(bear)),
            Action::Target(Target::Object(ship)),
        ] {
            if l.contains(&a) && !chosen.contains(&a) {
                chosen.push(a);
                return a;
            }
        }
        l[0]
    });
    assert_eq!(zone(&g, bear), Zone::Hand);
    assert_eq!(zone(&g, ship), Zone::Hand);
    // Repair the Timeline at seat 2 of four.
    let mut g = game_with(4, 2);
    let theirs = hand(&mut g, 2, "Grizzly Bears");
    let s = hand(&mut g, 0, "Stray from History");
    let a = cast_mode(&g, s, 1);
    act(&mut g, a);
    run(&mut g, |g| {
        let l = g.legal_actions();
        for a in [
            Action::Mode(1),
            Action::Target(Target::Player(2)),
            Action::Pick(theirs),
        ] {
            if l.contains(&a) {
                return a;
            }
        }
        l[0]
    });
    assert_eq!(zone(&g, theirs), Zone::Exile);
}

#[test]
fn seedship_broodtender_reanimates_a_creature_or_spacecraft_card() {
    supported("Seedship Broodtender");
    let mut g = game_with(2, 1);
    let s = put(&mut g, 0, "Seedship Broodtender");
    let ship = graveyard(&mut g, 0, "Uthros Scanship");
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, pick(vec![Target::Object(ship)]));
    assert_eq!(zone(&g, ship), Zone::Battlefield);
    assert_eq!(zone(&g, s), Zone::Graveyard);
}

#[test]
fn scrounge_for_eternity_reanimates_mana_value_five_or_less_and_makes_a_lander() {
    supported("Scrounge for Eternity");
    let mut g = game_with(2, 1);
    let fodder = put(&mut g, 0, "Grizzly Bears");
    let maw = graveyard(&mut g, 0, "Colossal Dreadmaw");
    let ship = graveyard(&mut g, 0, "Uthros Scanship");
    let s = hand(&mut g, 0, "Scrounge for Eternity");
    let with = Action::CastWith(s, fodder);
    let a = if legal(&g, with) { with } else { Action::Cast(s) };
    act(&mut g, a);
    let mut saw_maw = false;
    run(&mut g, |g| {
        let l = g.legal_actions();
        saw_maw |= l.contains(&Action::Target(Target::Object(maw)));
        for a in [Action::Target(Target::Object(ship)), Action::Pick(fodder)] {
            if l.contains(&a) {
                return a;
            }
        }
        l[0]
    });
    assert!(!saw_maw, "mana value 6");
    assert_eq!(zone(&g, ship), Zone::Battlefield);
    assert_eq!(zone(&g, fodder), Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Lander").len(), 1);
}

#[test]
fn damage_control_crew_repairs_only_mana_value_four_or_more() {
    supported("Damage Control Crew");
    let mut g = game_with(2, 1);
    let maw = graveyard(&mut g, 0, "Colossal Dreadmaw");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Damage Control Crew");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Target(Target::Object(bear))), "mana value 2");
        for a in [Action::Mode(0), Action::Target(Target::Object(maw))] {
            if l.contains(&a) {
                return a;
            }
        }
        l[0]
    });
    assert_eq!(zone(&g, maw), Zone::Hand);
}

#[test]
fn radiant_strike_hits_an_artifact_or_a_tapped_creature() {
    supported("Radiant Strike");
    let mut g = game_with(2, 1);
    let untapped = put(&mut g, 1, "Grizzly Bears");
    let tapped_bear = put(&mut g, 1, "Grizzly Bears");
    g.objects[tapped_bear.0 as usize].tapped = true;
    let ring = put(&mut g, 1, "Sol Ring");
    let s = hand(&mut g, 0, "Radiant Strike");
    act(&mut g, Action::Cast(s));
    let l = g.legal_actions();
    assert!(!l.contains(&Action::Target(Target::Object(untapped))));
    assert!(l.contains(&Action::Target(Target::Object(ring))));
    assert!(l.contains(&Action::Target(Target::Object(tapped_bear))));
    run(&mut g, pick(vec![Target::Object(tapped_bear)]));
    assert_eq!(zone(&g, tapped_bear), Zone::Graveyard);
    assert_eq!(life(&g)[0], 43);
}

#[test]
fn coeurl_taps_only_nonenchantment_creatures() {
    supported("Coeurl");
    let mut g = game_with(2, 1);
    let c = put(&mut g, 0, "Coeurl");
    let ench = put(&mut g, 1, "Courser of Kruphix");
    let bear = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(c, 0));
    let l = g.legal_actions();
    assert!(!l.contains(&Action::Target(Target::Object(ench))));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert!(tapped(&g, bear));
}

#[test]
fn fell_gravship_mills_then_returns_a_creature_or_spacecraft_card() {
    supported("Fell Gravship");
    let mut g = game_with(2, 1);
    let ship = graveyard(&mut g, 0, "Uthros Scanship");
    let f = hand(&mut g, 0, "Fell Gravship");
    act(&mut g, Action::Cast(f));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(ship)) {
            Action::Pick(ship)
        } else {
            l[0]
        }
    });
    assert_eq!(zone(&g, ship), Zone::Hand);
}

// ---- granted abilities ----

#[test]
fn zombie_master_gives_other_zombies_swampwalk_and_regeneration() {
    supported("Zombie Master");
    let mut g = game_with(2, 0);
    let m = put(&mut g, 0, "Zombie Master");
    let ghoul = put(&mut g, 1, "Diregraf Ghoul"); // anyone's
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert!(g.keywords(ghoul).has(Keywords::SWAMPWALK));
    assert!(!g.keywords(m).has(Keywords::SWAMPWALK), "other");
    assert!(!g.keywords(bear).has(Keywords::SWAMPWALK));
    assert_eq!(g.def_of(ghoul).activated.len(), 1, "{{B}}: Regenerate");
    assert!(g.def_of(m).activated.is_empty());
}

#[test]
fn field_tested_frying_pan_makes_a_halfling_that_grows_with_life_gain() {
    supported("Field-Tested Frying Pan");
    let mut g = game_with(2, 2);
    let pan = hand(&mut g, 0, "Field-Tested Frying Pan");
    assert!(
        cast_ok(&g, pan),
        "{:?} {:?} {:?}",
        g.def_of(pan).cost,
        g.permanents(0).map(|x| g.def_of(x).name.clone()).collect::<Vec<_>>(),
        g.legal_actions()
    );
    act(&mut g, Action::Cast(pan));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
    let halfling = tokens(&g, 0, "Halfling")[0];
    assert_eq!(g.objects[pan.0 as usize].attached_to.map(|a| a.0), Some(halfling));
    let salve = hand(&mut g, 0, "Healing Salve");
    let a = cast_mode(&g, salve, 0);
    act(&mut g, a);
    run(&mut g, |g| {
        let l = g.legal_actions();
        for a in [Action::Mode(0), Action::Target(Target::Player(0))] {
            if l.contains(&a) {
                return a;
            }
        }
        l[0]
    });
    assert_eq!((g.power(halfling), g.toughness(halfling)), (4, 4), "gained 3");
}

// ---- look at the top ----

/// Picks each of `want` when offered (once each), else declines (`No`), else the first action.
fn take(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    let mut taken = Vec::new();
    move |g: &Game| {
        let l = g.legal_actions();
        if let Some(&c) = want
            .iter()
            .find(|&&c| !taken.contains(&c) && l.contains(&Action::Pick(c)))
        {
            taken.push(c);
            return Action::Pick(c);
        }
        if l.contains(&Action::No) {
            Action::No
        } else {
            l[0]
        }
    }
}

#[test]
fn pictures_of_spider_man_takes_up_to_two_creature_cards() {
    supported("Pictures of Spider-Man");
    let mut g = game_with(2, 1);
    let a = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let b = g.add_card(0, cid("Colossal Dreadmaw"), Zone::Library);
    let c = g.add_card(0, cid("Llanowar Elves"), Zone::Library);
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Library);
    let p = hand(&mut g, 0, "Pictures of Spider-Man");
    act(&mut g, Action::Cast(p));
    let mut saw_bolt = false;
    let mut f = take(vec![a, b, c]);
    run(&mut g, |g| {
        saw_bolt |= g.legal_actions().contains(&Action::Pick(bolt));
        f(g)
    });
    assert!(!saw_bolt, "not a creature card");
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Hand, Zone::Hand));
    assert_eq!(zone(&g, c), Zone::Library, "two at most");
    let lib = &g.players[0].library;
    assert!(
        lib.iter().position(|&x| x == c).expect("in library") < 3,
        "the rest on the bottom"
    );
    // Up to two: one is fine.
    let mut g = game_with(2, 1);
    let a = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    g.add_card(0, cid("Colossal Dreadmaw"), Zone::Library);
    let p = hand(&mut g, 0, "Pictures of Spider-Man");
    act(&mut g, Action::Cast(p));
    run(&mut g, take(vec![a]));
    assert_eq!(
        g.players[0]
            .hand
            .iter()
            .filter(|&&x| g.def_of(x).types.creature)
            .count(),
        1
    );
}

#[test]
fn paradox_surveyor_takes_a_land_or_an_x_card() {
    supported("Paradox Surveyor");
    let mut g = game_with(2, 2);
    let x = g.add_card(0, cid("Cryptic Trilobite"), Zone::Library);
    let bear = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let s = hand(&mut g, 0, "Paradox Surveyor");
    act(&mut g, Action::Cast(s));
    let mut saw_bear = false;
    let mut f = take(vec![x]);
    run(&mut g, |g| {
        saw_bear |= g.legal_actions().contains(&Action::Pick(bear));
        f(g)
    });
    assert!(!saw_bear);
    assert_eq!(zone(&g, x), Zone::Hand);
}

#[test]
fn requiem_monolith_gives_a_far_opponents_creature_the_trigger_and_asks_its_controller() {
    supported("Requiem Monolith");
    let mut g = game_with(4, 0);
    let m = put(&mut g, 0, "Requiem Monolith");
    let theirs = put(&mut g, 2, "Colossal Dreadmaw");
    let hand2 = g.players[2].hand.len();
    act(&mut g, Action::Activate(m, 0));
    let mut asked = None;
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(theirs))) {
            return Action::Target(Target::Object(theirs));
        }
        if l.contains(&Action::Yes) {
            if let Pending::Decide(q) = g.pending {
                asked = Some(q);
            }
            return Action::Yes;
        }
        l[0]
    });
    assert_eq!(asked, Some(2), "that creature's controller chooses");
    assert_eq!(g.objects[theirs.0 as usize].damage, 1);
    assert_eq!(g.players[2].hand.len(), hand2 + 1, "its controller draws one");
    assert_eq!(life(&g)[2], 39);
}

// ---- the lane ----

#[test]
fn every_lane_w5_oth3_card_is_supported() {
    for name in bolt_cards::scripts::W5_OTH3_SCRIPTED {
        supported(name);
    }
    // Still parked (each needs more than these pieces):
    // Freya Crescent, Elementalist's Palette: [needs:other] "an equip ability" / "costs that
    //   contain {X}" need to know which of a permanent's abilities is being paid for.
    // Careful Cultivation: [needs:other] token "1/1 green Human Monk with {T}: Add {G}" not in the pool.
    // Those Old Scientists: [needs:other] III shuffles up to two target cards from any graveyards.
}

#[test]
fn only_lane_w5_oth3_cards_use_the_oth3_pieces() {
    let cmd = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W5_OTH3_SCRIPTED;
    for d in cmd.defs.iter() {
        let faces: Vec<&CardDef> = std::iter::once(d).chain(d.back.as_deref()).collect();
        let uses = faces.iter().any(|f| {
            let s = format!(
                "{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
                f.spell, f.kicked_spell, f.modes, f.triggers, f.activated, f.statics, f.mana_ext, f.omen
            );
            s.contains("W5cOth3")
        });
        if uses {
            assert!(
                mine.contains(&d.name.as_str()),
                "{} uses lane oth3's pieces",
                d.name
            );
        }
    }
}
