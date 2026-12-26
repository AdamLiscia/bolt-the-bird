//! Cards push 5, lane cost1: the cards core lane cost1's pieces unlock (src/scripts/w5_cost1.rs),
//! plus cost reductions already priced by earlier lanes' pieces. Helpers copied from
//! tests/w5_post1.rs; tests/w5_core_cost1.rs plays the pieces themselves.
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

fn library(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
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
    // Played through, not `start_turn`, which skips the cleanup step's "until end of turn".
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

/// Passes to the declare-attackers step of this turn (or its second main phase, when nothing can
/// attack and the step offers no declaration).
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

/// Seat 0 attacks seat `q` with `attackers`, unblocked, through combat damage, answering with `f`.
fn attack_seat(g: &mut Game, attackers: &[ObjId], q: usize) {
    to_attacks(g);
    for &a in attackers {
        let at = Action::AttackPlayer(a, q);
        act(g, if legal(g, at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| g.step == Step::Main2);
}

/// Casts `card` from hand, answering with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Picks a card when asked to (a search), else the first legal action.
fn pick_card(g: &Game) -> Action {
    let l = g.legal_actions();
    l.iter()
        .copied()
        .find(|a| matches!(a, Action::Pick(_)))
        .unwrap_or(l[0])
}

fn lands(g: &mut Game, p: usize, name: &str, n: usize) {
    for _ in 0..n {
        put(g, p, name);
    }
}

fn victims(g: &Game, id: ObjId, n: usize) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::ActivateWith(s, m, v) if s == id && m == n => Some(v),
            _ => None,
        })
        .collect()
}

fn power(g: &Game, x: ObjId) -> i32 {
    g.power(x)
}

fn toughness(g: &Game, x: ObjId) -> i32 {
    g.toughness(x)
}

/// Passes until player 0 has priority in the declare blockers step, `attacker` attacking seat `q`.
fn sneak_window(g: &mut Game, attacker: ObjId, q: usize) {
    to_attacks(g);
    let at = Action::AttackPlayer(attacker, q);
    act(
        g,
        if legal(g, at) {
            at
        } else {
            Action::Attack(attacker)
        },
    );
    act(g, Action::FinishAttacks);
    advance(g, |g| {
        g.step == Step::DeclareBlockers && g.pending == Pending::Priority(0)
    });
}

/// Sneaks `card` in for `scout` (attacking seat `q`) and resolves it, answering with `f`.
fn sneak_in(g: &mut Game, card: ObjId, scout: ObjId, q: usize, f: impl FnMut(&Game) -> Action) {
    sneak_window(g, scout, q);
    assert!(legal(g, Action::CastWith(card, scout)), "sneak offered");
    act(g, Action::CastWith(card, scout));
    run(g, f);
}

// ---- cost reductions ----

#[test]
fn primeval_protector_costs_less_per_opposing_creature_and_grows_the_others() {
    let mut g = game_with(4, 0);
    lands(&mut g, 0, "Forest", 6);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let card = hand(&mut g, 0, "Primeval Protector");
    for _ in 0..4 {
        put(&mut g, 2, "Grizzly Bears");
    }
    assert!(!legal(&g, Action::Cast(card)), "{{10}}{{G}} less 4 is 7");
    put(&mut g, 3, "Grizzly Bears");
    cast_with(&mut g, card, first);
    assert_eq!(zone(&g, card), Zone::Battlefield);
    assert_eq!(power(&g, mine), 3);
    assert_eq!(power(&g, card), 10, "only the others");
}

#[test]
fn cloak_and_phaser_costs_less_per_differently_named_land() {
    let mut g = game_with(2, 0);
    lands(&mut g, 0, "Island", 4);
    let card = hand(&mut g, 0, "Cloak and Phaser");
    assert!(!legal(&g, Action::Cast(card)));
    for l in ["Plains", "Swamp", "Mountain", "Forest"] {
        put(&mut g, 0, l);
    }
    // Five names: {8}{U} costs {3}{U}.
    let before = g.players[0].hand.len();
    cast_with(&mut g, card, first);
    assert_eq!(tokens(&g, 0, "Romulan").len(), 2);
    assert_eq!(g.players[0].hand.len(), before - 1 + 2 - 1);
}

#[test]
fn blood_for_the_blood_god_costs_less_per_creature_that_died() {
    let mut g = game_with(4, 0);
    lands(&mut g, 0, "Swamp", 2);
    lands(&mut g, 0, "Mountain", 4);
    let card = hand(&mut g, 0, "Blood for the Blood God!");
    assert!(!legal(&g, Action::Cast(card)));
    for q in [1, 2, 3, 0, 2] {
        let b = put(&mut g, q, "Grizzly Bears");
        let t = Target::Object(b);
        let bolt_card = hand(&mut g, 0, "Lightning Bolt");
        put(&mut g, 0, "Mountain");
        cast_with(&mut g, bolt_card, pick(vec![t]));
    }
    hand(&mut g, 0, "Grizzly Bears");
    let lib = library(&g, 0);
    cast_with(&mut g, card, first);
    assert_eq!(g.players[0].hand.len(), 8, "discarded, then drew eight");
    assert_eq!(library(&g, 0), lib - 8);
    assert_eq!(life(&g), vec![40, 32, 32, 32]);
    assert_eq!(zone(&g, card), Zone::Exile);
}

#[test]
fn wrath_of_the_bloodmane_costs_less_with_a_legendary_creature() {
    let mut g = game_with(2, 0);
    lands(&mut g, 0, "Mountain", 2);
    let card = hand(&mut g, 0, "Wrath of the Bloodmane");
    assert!(!legal(&g, Action::Cast(card)));
    put(&mut g, 0, "Marwyn, the Clearcutter");
    let ogre = put(&mut g, 1, "Wall of Omens");
    cast_with(&mut g, card, pick(vec![Target::Object(ogre)]));
    assert_eq!(zone(&g, ogre), Zone::Graveyard);
}

#[test]
fn dreaded_bat_cloud_costs_three_less_after_a_death() {
    let mut g = game_with(2, 0);
    lands(&mut g, 0, "Swamp", 2);
    let card = hand(&mut g, 0, "Dreaded Bat-Cloud");
    assert!(!legal(&g, Action::Cast(card)));
    let b = put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 0, "Mountain");
    let bolt_card = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt_card, pick(vec![Target::Object(b)]));
    cast_with(&mut g, card, first);
    assert_eq!(zone(&g, card), Zone::Battlefield);
}

#[test]
fn hour_of_revelation_costs_less_with_ten_nonland_permanents() {
    let mut g = game_with(2, 0);
    lands(&mut g, 0, "Plains", 3);
    let card = hand(&mut g, 0, "Hour of Revelation");
    let mut all = vec![];
    for i in 0..9 {
        all.push(put(&mut g, i % 2, "Grizzly Bears"));
    }
    assert!(!legal(&g, Action::Cast(card)), "nine");
    all.push(put(&mut g, 1, "Sol Ring"));
    cast_with(&mut g, card, first);
    assert!(all.iter().all(|&x| zone(&g, x) == Zone::Graveyard));
    assert_eq!(g.permanents(0).count(), 3, "lands stay");
}

#[test]
fn punishing_punch_costs_less_with_two_creature_cards_and_hits_for_twice_power() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Forest");
    let card = hand(&mut g, 0, "Punishing Punch");
    graveyard(&mut g, 0, "Grizzly Bears");
    assert!(!legal(&g, Action::Cast(card)));
    graveyard(&mut g, 0, "Grizzly Bears");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let wall = put(&mut g, 1, "Serra Angel");
    cast_with(
        &mut g,
        card,
        pick(vec![Target::Object(bear), Target::Object(wall)]),
    );
    assert_eq!(zone(&g, wall), Zone::Graveyard, "4 damage to a 4/4");
}

#[test]
fn the_lord_of_the_eagles_costs_less_by_flying_power() {
    let mut g = game_with(2, 0);
    lands(&mut g, 0, "Island", 3);
    let card = hand(&mut g, 0, "The Lord of the Eagles");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Ornithopter");
    assert!(!legal(&g, Action::Cast(card)), "ground power doesn't count");
    put(&mut g, 0, "Serra Angel");
    put(&mut g, 0, "Birds of Paradise");
    put(&mut g, 0, "Ornithopter");
    // Flying power 0 + 4 + 0 + 0... {7}{U}{U} less 5 needs 4.
    assert!(!legal(&g, Action::Cast(card)));
    put(&mut g, 0, "Island");
    cast_with(&mut g, card, first);
    assert_eq!(zone(&g, card), Zone::Battlefield);
}

#[test]
fn orysa_costs_less_with_total_toughness_ten() {
    let mut g = game_with(2, 0);
    lands(&mut g, 0, "Island", 2);
    let card = hand(&mut g, 0, "Orysa, Tide Choreographer");
    put(&mut g, 0, "Serra Angel");
    put(&mut g, 0, "Wall of Omens");
    assert!(!legal(&g, Action::Cast(card)), "toughness 8");
    put(&mut g, 0, "Grizzly Bears");
    let before = g.players[0].hand.len();
    cast_with(&mut g, card, first);
    assert_eq!(g.players[0].hand.len(), before - 1 + 2);
}

#[test]
fn valiant_changeling_costs_less_per_type_capped_at_five() {
    let mut g = game_with(2, 0);
    lands(&mut g, 0, "Plains", 3);
    let card = hand(&mut g, 0, "Valiant Changeling");
    let elves = put(&mut g, 0, "Llanowar Elves"); // Elf Druid
    g.objects[elves.0 as usize].tapped = true; // not for mana
    put(&mut g, 0, "Grizzly Bears"); // Bear
    assert!(
        !legal(&g, Action::Cast(card)),
        "three types: {{2}}{{W}}{{W}} left"
    );
    put(&mut g, 0, "Changeling Outcast"); // every type, capped at {5}
    cast_with(&mut g, card, first);
    assert_eq!(zone(&g, card), Zone::Battlefield);
}

#[test]
fn wilt_in_the_heat_costs_less_after_a_card_left_your_graveyard() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Mountain");
    put(&mut g, 0, "Plains");
    let card = hand(&mut g, 0, "Wilt in the Heat");
    assert!(!legal(&g, Action::Cast(card)));
    g.graveyard_left_this_turn[1] = true;
    assert!(!legal(&g, Action::Cast(card)), "an opponent's graveyard");
    g.graveyard_left_this_turn[0] = true;
    let angel = put(&mut g, 1, "Serra Angel");
    cast_with(&mut g, card, pick(vec![Target::Object(angel)]));
    assert_eq!(zone(&g, angel), Zone::Exile);
}

#[test]
fn suus_mahna_practitioner_taps_for_less_per_land_name() {
    let mut g = game_with(2, 0);
    let s = put(&mut g, 0, "Suus Mahna Practitioner");
    put(&mut g, 0, "Island");
    assert!(!legal(&g, Action::Activate(s, 0)));
    for l in ["Plains", "Swamp", "Mountain"] {
        put(&mut g, 0, l);
    }
    let b = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert!(tapped(&g, b));
}

#[test]
fn astute_terraformer_pumps_for_less_once_a_turn() {
    let mut g = game_with(2, 0);
    let t = put(&mut g, 0, "Astute Terraformer");
    for l in ["Plains", "Island", "Swamp", "Mountain", "Forest", "Wastes"] {
        put(&mut g, 0, l);
    }
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!(power(&g, t), 4);
    assert!(!legal(&g, Action::Activate(t, 0)), "once each turn");
}

#[test]
fn warp_speed_lands_enter_untapped_and_it_draws_for_less() {
    let mut g = game_with(2, 0);
    lands(&mut g, 0, "Forest", 3);
    let card = hand(&mut g, 0, "Warp Speed");
    cast_with(&mut g, card, pick_card);
    let gate = hand(&mut g, 0, "Jungle Hollow");
    act(&mut g, Action::PlayLand(gate));
    settle(&mut g);
    assert!(!tapped(&g, gate));
    for l in ["Plains", "Island", "Swamp", "Mountain"] {
        put(&mut g, 0, l);
    }
    // Seven names: {7}{U}{U} costs {U}{U}... only one Island, so not yet.
    assert!(!legal(&g, Action::Activate(card, 0)));
    put(&mut g, 0, "Island");
    let before = g.players[0].hand.len();
    act(&mut g, Action::Activate(card, 0));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), before + 2);
    assert_eq!(zone(&g, card), Zone::Graveyard);
}

#[test]
fn diary_of_dreams_page_counters_make_it_cheaper() {
    let mut g = game_with(2, 0);
    let diary = put(&mut g, 0, "Diary of Dreams");
    lands(&mut g, 0, "Island", 2);
    put(&mut g, 0, "Mountain");
    for _ in 0..2 {
        let opt = hand(&mut g, 0, "Opt");
        cast_with(&mut g, opt, yes_or_first);
    }
    assert_eq!(g.objects[diary.0 as usize].kind_counters, 2);
    lands(&mut g, 0, "Wastes", 3);
    assert!(legal(&g, Action::Activate(diary, 0)));
    let before = g.players[0].hand.len();
    act(&mut g, Action::Activate(diary, 0));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), before + 1);
}

#[test]
fn eject_the_warp_core_kicked_by_a_sacrifice() {
    let mut g = game_with(2, 2);
    let ring = put(&mut g, 0, "Sol Ring");
    let angel = put(&mut g, 1, "Serra Angel");
    let card = hand(&mut g, 0, "Eject the Warp Core");
    act(&mut g, Action::CastWith(card, ring));
    run(&mut g, pick(vec![Target::Object(angel)]));
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    assert_eq!(zone(&g, angel), Zone::Graveyard);
    let angel = put(&mut g, 1, "Serra Angel");
    let card = hand(&mut g, 0, "Eject the Warp Core");
    cast_with(&mut g, card, pick(vec![Target::Object(angel)]));
    assert_eq!(toughness(&g, angel), 2, "unkicked -2/-2");
}

#[test]
fn soaring_stoneglider_exiles_two_graveyard_cards_or_pays() {
    let mut g = game_with(2, 0);
    lands(&mut g, 0, "Plains", 3);
    let card = hand(&mut g, 0, "Soaring Stoneglider");
    let a = graveyard(&mut g, 0, "Grizzly Bears");
    let b = graveyard(&mut g, 0, "Lightning Bolt");
    assert!(!legal(&g, Action::Cast(card)), "three lands can't pay both");
    let mut guard = 0;
    act(&mut g, Action::CastWith(card, a));
    while zone(&g, card) == Zone::Hand || !g.items.is_empty() || g.decision.is_some() {
        guard += 1;
        assert!(guard < 50, "{:?}", g.legal_actions());
        let l = g.legal_actions();
        let pick = l.iter().copied().find(|x| matches!(x, Action::Pick(_)));
        act(
            &mut g,
            pick.unwrap_or(if l.contains(&Action::Yes) {
                Action::Yes
            } else {
                Action::PassPriority
            }),
        );
    }
    assert_eq!(zone(&g, card), Zone::Battlefield);
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Exile, Zone::Exile));
}

// ---- object costs ----

#[test]
fn spark_reaper_sacrifices_a_creature_or_planeswalker() {
    let mut g = game_with(2, 1);
    let r = put(&mut g, 0, "Spark Reaper");
    let bear = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Sol Ring");
    let v = victims(&g, r, 0);
    assert!(
        v.contains(&r) && v.contains(&bear) && v.len() == 2,
        "itself counts"
    );
    let before = g.players[0].hand.len();
    act(&mut g, Action::ActivateWith(r, 0, bear));
    settle(&mut g);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(g.players[0].life, 41);
    assert_eq!(g.players[0].hand.len(), before + 1);
}

#[test]
fn edgar_sacrifices_another_and_gains_from_deaths() {
    let mut g = game_with(2, 1);
    let e = put(&mut g, 0, "Edgar, Ancient Bloodlord");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(victims(&g, e, 0), vec![bear], "another");
    act(&mut g, Action::ActivateWith(e, 0, bear));
    settle(&mut g);
    assert_eq!(g.players[0].life, 41, "the bear died");
    assert_eq!(power(&g, e), 3);
    assert!(g.keywords(e).has(Keywords::MENACE));
}

#[test]
fn marwyn_sacrifices_an_artifact_or_land_to_draw() {
    let mut g = game_with(2, 1);
    let m = put(&mut g, 0, "Marwyn, the Clearcutter");
    let ring = put(&mut g, 0, "Sol Ring");
    put(&mut g, 0, "Grizzly Bears");
    let v = victims(&g, m, 0);
    assert!(v.contains(&ring) && v.len() == 6, "Sol Ring and five lands");
    act(&mut g, Action::ActivateWith(m, 0, ring));
    settle(&mut g);
    assert_eq!(zone(&g, ring), Zone::Graveyard);
}

fn treasure(g: &mut Game, p: usize) -> ObjId {
    let def = g
        .defs
        .iter()
        .position(|d| d.token && d.name == "Treasure")
        .expect("Treasure token");
    g.add_card(p, def, Zone::Battlefield)
}

/// Marwyn's {2}, {T}: a Treasure named for the sacrifice can't also pay the mana (CR 601.2h).
#[test]
fn marwyn_cant_sacrifice_a_treasure_that_pays_the_mana() {
    let mut g = game_with(2, 0);
    let m = put(&mut g, 0, "Marwyn, the Clearcutter");
    put(&mut g, 0, "Mountain");
    let t = treasure(&mut g, 0);
    assert!(!victims(&g, m, 0).contains(&t), "one land and the Treasure");
    put(&mut g, 0, "Mountain");
    assert!(victims(&g, m, 0).contains(&t), "two lands pay {{2}}");
    let before = g.players[0].hand.len();
    act(&mut g, Action::ActivateWith(m, 0, t));
    settle(&mut g);
    assert!(tokens(&g, 0, "Treasure").is_empty());
    assert_eq!(g.players[0].hand.len(), before + 1);
    assert!(g
        .permanents(0)
        .filter(|&x| g.def_of(x).name == "Mountain")
        .all(|x| tapped(&g, x)));
}

/// Kicked by naming a Treasure, Eject the Warp Core's {1}{B} must come from other mana.
#[test]
fn eject_the_warp_core_cant_be_kicked_by_a_treasure_that_pays() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Swamp");
    let t = treasure(&mut g, 0);
    let angel = put(&mut g, 1, "Serra Angel");
    let card = hand(&mut g, 0, "Eject the Warp Core");
    assert!(!legal(&g, Action::CastWith(card, t)), "{{B}} and the Treasure");
    put(&mut g, 0, "Swamp");
    act(&mut g, Action::CastWith(card, t));
    run(&mut g, pick(vec![Target::Object(angel)]));
    assert_eq!(zone(&g, angel), Zone::Graveyard, "kicked");
    assert!(tokens(&g, 0, "Treasure").is_empty());
}

#[test]
fn knight_of_the_last_breath_sacrifices_another_nontoken_creature() {
    let mut g = game_with(2, 1);
    let k = put(&mut g, 0, "Knight of the Last Breath");
    let bear = put(&mut g, 0, "Grizzly Bears");
    lands(&mut g, 0, "Plains", 2);
    act(&mut g, Action::ActivateWith(k, 0, bear));
    settle(&mut g);
    let spirits = tokens(&g, 0, "Spirit");
    assert_eq!(spirits.len(), 1);
    assert!(!victims(&g, k, 0).contains(&spirits[0]), "a token can't pay");
    let b = Target::Object(k);
    let doom = hand(&mut g, 0, "Lightning Bolt");
    put(&mut g, 0, "Mountain");
    g.objects[k.0 as usize].damage = 1;
    cast_with(&mut g, doom, pick(vec![b]));
    assert_eq!(tokens(&g, 0, "Spirit").len(), 4, "afterlife 3");
}

#[test]
fn hostile_desert_exiles_a_land_card_to_become_a_creature() {
    let mut g = game_with(2, 1);
    let d = put(&mut g, 0, "Hostile Desert");
    assert!(victims(&g, d, 0).is_empty());
    let dead = graveyard(&mut g, 0, "Forest");
    graveyard(&mut g, 0, "Grizzly Bears");
    assert_eq!(victims(&g, d, 0), vec![dead]);
    act(&mut g, Action::ActivateWith(d, 0, dead));
    settle(&mut g);
    assert_eq!(zone(&g, dead), Zone::Exile);
    assert!(g.types_of(d).creature && g.types_of(d).land);
    assert_eq!((power(&g, d), toughness(&g, d)), (3, 4));
}

#[test]
fn postmortem_professor_returns_by_exiling_an_instant_or_sorcery() {
    let mut g = game_with(2, 1);
    let p = graveyard(&mut g, 0, "Postmortem Professor");
    let bolt_card = graveyard(&mut g, 0, "Lightning Bolt");
    graveyard(&mut g, 0, "Grizzly Bears");
    assert_eq!(victims(&g, p, 0), vec![bolt_card]);
    act(&mut g, Action::ActivateWith(p, 0, bolt_card));
    settle(&mut g);
    assert_eq!(zone(&g, p), Zone::Battlefield);
    assert_eq!(zone(&g, bolt_card), Zone::Exile);
}

#[test]
fn lys_alana_scarblade_discards_an_elf_to_shrink_by_elves() {
    let mut g = game_with(2, 0);
    let s = put(&mut g, 0, "Lys Alana Scarblade");
    put(&mut g, 0, "Llanowar Elves");
    hand(&mut g, 0, "Grizzly Bears");
    assert!(victims(&g, s, 0).is_empty(), "no Elf card in hand");
    let elf = hand(&mut g, 0, "Elvish Visionary");
    let angel = put(&mut g, 1, "Serra Angel");
    act(&mut g, Action::ActivateWith(s, 0, elf));
    run(&mut g, pick(vec![Target::Object(angel)]));
    assert_eq!(zone(&g, elf), Zone::Graveyard);
    assert_eq!(toughness(&g, angel), 2, "two Elves");
}

#[test]
fn night_soil_exiles_two_creature_cards_from_one_graveyard() {
    let mut g = game_with(4, 1);
    let n = put(&mut g, 0, "Night Soil");
    graveyard(&mut g, 1, "Grizzly Bears");
    graveyard(&mut g, 3, "Grizzly Bears");
    assert!(victims(&g, n, 0).is_empty(), "one each");
    let a = graveyard(&mut g, 2, "Grizzly Bears");
    let b = graveyard(&mut g, 2, "Wall of Omens");
    act(&mut g, Action::ActivateWith(n, 0, a));
    act(&mut g, Action::Pick(b));
    settle(&mut g);
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Exile, Zone::Exile));
    assert_eq!(tokens(&g, 0, "Saproling").len(), 1);
}

#[test]
fn halo_fountain_untaps_tapped_creatures() {
    let mut g = game_with(2, 3);
    let f = put(&mut g, 0, "Halo Fountain");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    assert!(victims(&g, f, 0).is_empty());
    g.objects[a.0 as usize].tapped = true;
    act(&mut g, Action::ActivateWith(f, 0, a));
    settle(&mut g);
    assert!(!tapped(&g, a));
    assert_eq!(tokens(&g, 0, "Citizen").len(), 1);
    g.objects[f.0 as usize].tapped = false;
    g.objects[a.0 as usize].tapped = true;
    g.objects[b.0 as usize].tapped = true;
    assert!(victims(&g, f, 2).is_empty(), "fifteen");
    let before = g.players[0].hand.len();
    act(&mut g, Action::ActivateWith(f, 1, a));
    act(&mut g, Action::Pick(b));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), before + 1);
}

#[test]
fn key_to_the_side_door_discards_a_legendary_namesake() {
    let mut g = game_with(2, 1);
    let k = put(&mut g, 0, "Key to the Side-Door");
    put(&mut g, 0, "Marwyn, the Clearcutter");
    hand(&mut g, 0, "Edgar, Ancient Bloodlord");
    assert!(victims(&g, k, 1).is_empty());
    let twin = hand(&mut g, 0, "Marwyn, the Clearcutter");
    let before = g.players[0].hand.len();
    act(&mut g, Action::ActivateWith(k, 1, twin));
    settle(&mut g);
    assert_eq!(zone(&g, twin), Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), before - 1 + 2);
}

#[test]
fn daniels_returns_a_creature_card_and_goes_to_the_bottom_for_life() {
    let mut g = game_with(2, 2);
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let d = hand(&mut g, 0, "Daniels, Temporal Agent");
    cast_with(&mut g, d, pick(vec![Target::Object(bear)]));
    assert_eq!(zone(&g, bear), Zone::Hand);
    let d = graveyard(&mut g, 0, "Daniels, Temporal Agent");
    act(&mut g, Action::Activate(d, 0));
    settle(&mut g);
    assert_eq!(zone(&g, d), Zone::Library);
    assert_eq!(g.players[0].library.first(), Some(&d));
    assert_eq!(g.players[0].life, 42);
}

// ---- sneak ----

#[test]
fn donatello_sneaks_in_attacking_and_copies_an_artifact() {
    let mut g = game_with(4, 1);
    let scout = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 0, "Sol Ring");
    let d = hand(&mut g, 0, "Donatello, Gadget Master");
    sneak_in(&mut g, d, scout, 2, first);
    assert!(tapped(&g, d));
    advance(&mut g, |g| {
        g.step == Step::Main2
            && g.items.is_empty()
            && g.triggered.is_empty()
            && g.pending == Pending::Priority(0)
    });
    assert_eq!(g.players[2].life, 37);
    assert_eq!(named(&g, 0, "Sol Ring").len(), 2);
    let _ = ring;
}

#[test]
fn raphael_sneaks_in_and_gives_attackers_double_strike() {
    let mut g = game_with(4, 2);
    let scout = put(&mut g, 0, "Grizzly Bears");
    let r = hand(&mut g, 0, "Raphael, the Nightwatcher");
    sneak_in(&mut g, r, scout, 2, first);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[2].life, 36, "2 twice");
}

#[test]
fn karai_reanimates_only_when_sneaked() {
    let mut g = game_with(4, 1);
    let scout = put(&mut g, 0, "Grizzly Bears");
    let dead = graveyard(&mut g, 0, "Serra Angel");
    let k = hand(&mut g, 0, "Karai, Future of the Foot");
    sneak_in(&mut g, k, scout, 2, first);
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.pending == Pending::Priority(0)
    });
    assert_eq!(zone(&g, dead), Zone::Battlefield);
    let mut g = game_with(2, 2);
    let k = put(&mut g, 0, "Karai, Future of the Foot");
    let dead = graveyard(&mut g, 0, "Serra Angel");
    attack_seat(&mut g, &[k], 1);
    settle(&mut g);
    assert_eq!(zone(&g, dead), Zone::Hand, "cast normally");
}

#[test]
fn leonardo_pumps_the_team_only_when_sneaked() {
    let mut g = game_with(4, 2);
    let scout = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Grizzly Bears");
    let l = hand(&mut g, 0, "Leonardo, Leader in Blue");
    sneak_in(&mut g, l, scout, 2, first);
    assert_eq!(power(&g, other), 4);
    let mut g = game_with(2, 2);
    let other = put(&mut g, 0, "Grizzly Bears");
    let l = hand(&mut g, 0, "Leonardo, Leader in Blue");
    cast_with(&mut g, l, first);
    assert_eq!(power(&g, other), 2);
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert!(g.keywords(l).has(Keywords::FIRST_STRIKE));
}

#[test]
fn shredder_gives_another_creature_deathtouch_on_entering() {
    let mut g = game_with(4, 1);
    let scout = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Wall of Omens");
    let s = hand(&mut g, 0, "Shredder, Unrelenting");
    sneak_in(&mut g, s, scout, 2, pick(vec![Target::Object(other)]));
    assert!(g.keywords(other).has(Keywords::DEATHTOUCH));
    assert!(g.combat.as_ref().unwrap().attackers.contains(&s));
}

#[test]
fn turncoat_kunoichi_exiles_for_good_only_when_sneaked() {
    let mut g = game_with(4, 1);
    let scout = put(&mut g, 0, "Grizzly Bears");
    let foe = put(&mut g, 2, "Serra Angel");
    let k = hand(&mut g, 0, "Turncoat Kunoichi");
    sneak_in(&mut g, k, scout, 2, pick(vec![Target::Object(foe)]));
    assert_eq!(zone(&g, foe), Zone::Exile);
    assert!(g.combat.as_ref().unwrap().attacked.contains(&(k, 2)));
    let mut g = game_with(2, 2);
    let foe = put(&mut g, 1, "Serra Angel");
    let k = hand(&mut g, 0, "Turncoat Kunoichi");
    cast_with(&mut g, k, pick(vec![Target::Object(foe)]));
    assert_eq!(zone(&g, foe), Zone::Exile);
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, pick(vec![Target::Object(k)]));
    assert_eq!(zone(&g, foe), Zone::Battlefield, "back when it left");
}

// ---- the lane ----

#[test]
fn every_lane_w5_cost1_card_is_supported() {
    for name in bolt_cards::scripts::W5_COST1_SCRIPTED {
        supported(name);
    }
    // Still parked (each needs more than these pieces):
    // Skeletal Scrying: [needs:cost] exile X cards from your graveyard as an additional cost (variable object count).
    // Lieutenant Commander Data: [needs:cost] remove three counters from among creatures you control (split across objects).
    // Scotty, Miracle Worker: [needs:cost] beam me up (cast from graveyard returning a creature) is new.
    // Starfleet Academy: [needs:cost] mana equal to creature types among non-Borg creatures, color chosen.
    // Sunforger: [needs:zone-cast] unattach cost plus cast a searched instant free.
    // Rout: [needs:cost] flash for {2} more (no pay-more-for-flash cost).
    // Flameblast Dragon: [needs:cost] "you may pay {X}{R}" on an attack trigger.
    // Nils, Discipline Enforcer: [needs:multiplayer] per-player up-to-one targets; attack tax per counter.
    // Marshland Bloodcaster: [needs:cost] pay life instead of the next spell's mana cost.
    // Final Frontier: [needs:cost] beam me up.
    // Glass-Cast Heart: [needs:cost] Blood token per Vampire attack plus a thirteen-token sacrifice with itself.
    // Gavel of the Righteous: [needs:cost] equip by removing a counter.
    // Killer Service: [needs:token] 4/4 green Rhino Warrior token.
    // Anrakyr the Traveller: [needs:zone-cast] cast an artifact from hand or graveyard for life.
    // Hierophant Bio-Titan: [needs:cost] remove any number of +1/+1 counters to reduce the cost.
    // Battle Screech: [needs:cost] flashback by tapping three untapped white creatures.
    // Tam, the Possibility: [needs:count] proliferate X times by planeswalker types.
    // Loamcrafter Faun: [needs:count] discard any number of lands, return that many.
    // Broadside Bombardiers: [needs:keyword-trigger] boast with a sacrifice and damage by its mana value.
    // Thieving Skydiver: [needs:cost] kicker {X} with X at least 1.
    // Mutated Cultist: [needs:counters] remove all counters, next spell cheaper per counter.
    // Ghalta the Immovable: [needs:other] attack as though no defender; toughness damage.
    // Warrior's Blades: [needs:cost] equip cheaper by counters on its target.
    // Eliminate the Competition: [needs:cost] sacrifice X creatures as a cost.
    // Necropolis Fiend: [needs:cost] exile X cards from your graveyard as an activation cost.
    // Silence the Echo: [needs:cost] sacrifice a creature or planeswalker or pay {3} (meta4 kinds lack it).
    // Bilbo, Thief in the Night: [needs:zone-cast] cast from the graveyard on attack.
    // Skaab Ruinator: [needs:cost] graveyard exile cost plus casting itself from the graveyard.
    // Metamorphosis Fanatic: [needs:cost] miracle; lifelink counter.
    // Glamdring, Foe-hammer // Gleam of Death: [needs:cost] reduction by equipped creature's power.
    // Chorus of the Conclave: [needs:cost] pay any amount extra on creature spells.
    // My Precious // Allure of Power: [needs:cost] the Adventure's sacrifice cost.
    // Jötun Grunt: [needs:cost] cumulative upkeep with graveyard cards.
    // Springjack Pasture: [needs:token] 0/1 white Goat token; sacrifice X Goats for mana.
    // Stormscape Battlemage: [needs:cost] two separate kickers.
    // Fathom Seer: [needs:cost] morph by returning two Islands.
    // Divergent Transformations: [needs:other] reveal until a creature for each exiled creature.
    // Monastery Siege: [needs:cost] choice on entering; tax on spells targeting you.
    // Earth's Mightiest Heroes: [needs:cost] teamwork.
    // Orator of Ojutai: [needs:cost] optional Dragon reveal remembered for the trigger.
    // Taj-Nar Swordsmith: [needs:cost] "you may pay {X}" on an enters trigger.
    // Thanos, the Mad Titan: [needs:cost] power-up.
    // Myth Unbound: [needs:cost] commander reduction per command-zone cast.
    // Baron Helmut Zemo: [needs:copy] boast exiling cards by mana symbols.
    // Yuriko, the Tiger's Shadow: [needs:cost] commander ninjutsu.
    // Ironheart, Clever Champion: [needs:cost] improvise, granted.
    // Tazri, Beacon of Unity: [needs:choice] reveal up to two of five types.
    // The Scarlet Witch: [needs:cost] reduction by the source's power.
    // The Serpent Society: [needs:cost] ward—get five poison counters.
    // World War Hulk: [needs:cost] next red or green creature spell free.
    // Agent Maria Hill: [needs:cost] teamwork.
    // Bullseye, Death Dealer: [needs:cost] sacrifice an artifact or discard a nonland card (two kinds of cost).
    // Kitt Kanto, Mayhem Diva: [needs:multiplayer] optional tap-two payment on another player's combat.
    // Jessica Jones, Private Eye: [needs:cost] stun counter as a cost.
    // Loki Laufeyson: [needs:cost] power-up.
    // Notorious Throng: [needs:count] prowl; damage dealt to opponents this turn.
    // Trench Behemoth: [needs:multiplayer] "attacks during its controller's next combat".
    // Miara, Thorn of the Glade: [needs:cost] may pay {1} and 1 life on a death trigger.
    // Ethereal Valkyrie: [needs:cost] foretell a card from hand at its cost minus {2}.
    // Titania, Rugged Rumbler: [needs:cost] ward—discard a card or pay {2}.
    // Sproutback Trudge: [needs:zone-cast] cast from graveyard at end step.
    // Raft Security Officer: [needs:cost] activation reduction by target's power.
    // Gorex, the Tombshell: [needs:random] random exiled card to hand.
    // Rooftop Storm: [needs:cost] {0} alternative cost for Zombie spells.
    // Aziza, Mage Tower Captain: [needs:copy] optional tap-three payment to copy.
    // Brush Off: [needs:cost] a colored reduction ({1}{U}).
    // Oskar, Rubbish Reclaimer: [needs:zone-cast] cast discarded cards.
    // Group Project: [needs:cost] flashback by tapping three creatures.
    // Mica, Reader of Ruins: [needs:copy] may sacrifice an artifact to copy; ward—pay 3 life.
    // Dusk Mangler: [needs:cost] choice of three additional costs.
    // Order of Whiteclay: [needs:cost] {Q} on its own ability.
    // Page, Loose Leaf: [needs:cost] grandeur.
    // Rubble Rouser: [needs:cost] mana ability with a graveyard exile cost and reflexive damage.
    // Dragonkin Berserker: [needs:keyword-trigger] boast reduced by Dragons.
    // Elenda and Azor: [needs:count] pay {X}{W}{U}{B} on attack.
    // Aryel, Knight of Windgrace: [needs:cost] tap X untapped Knights.
    // Don & Raph, Hard Science: [needs:cost] next noncreature spell has affinity for artifacts.
    // Mutagen Man, Living Ooze: [needs:cost] artifact tokens' abilities cost less.
    // Shark Shredder, Killer Clone: [needs:other] reanimate tapped and attacking that player.
    // Crown of Gondor: [needs:cost] equip reduction while monarch.
    // Karai's Technique: [needs:cost] sneak on a modal spell.
    // Shredder's Armor: [needs:cost] equip by sacrificing another nonland permanent.
}

#[test]
fn only_lane_w5_cost1_cards_use_the_cost1_pieces() {
    let cmd = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W5_COST1_SCRIPTED;
    for d in cmd.defs.iter() {
        let faces: Vec<&CardDef> = std::iter::once(d).chain(d.back.as_deref()).collect();
        let uses = faces.iter().any(|f| {
            f.lp_pb.w5c_cost1 != Default::default() || {
                let s = format!(
                    "{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
                    f.spell,
                    f.kicked_spell,
                    f.modes,
                    f.triggers,
                    f.activated,
                    f.statics,
                    f.mana_ext.w3c_d,
                    f.extra_cost,
                    f.enters_counters
                );
                s.contains("w5c_cost1: Some(") || s.contains("W5cCost1")
            }
        });
        if uses {
            assert!(
                mine.contains(&d.name.as_str()),
                "{} uses lane cost1's pieces",
                d.name
            );
        }
    }
}
