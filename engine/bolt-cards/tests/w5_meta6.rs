//! Cards push 5, lane meta6: the cards core lane meta6's pieces unlock (src/scripts/w5_meta6.rs).
//! Helpers copied from handoff/push4/test_helpers.rs.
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

// ---- Consign to Memory ----

#[test]
fn consign_to_memory_counters_a_colorless_spell_not_a_colored_one() {
    let mut g = game_with(2, 2);
    let ring = hand(&mut g, 0, "Sol Ring");
    let opt = hand(&mut g, 0, "Opt");
    let consign = hand(&mut g, 0, "Consign to Memory");
    act(&mut g, Action::Cast(ring));
    act(&mut g, Action::Cast(opt));
    act(&mut g, Action::CastX(consign, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&ring), "{offered:?}");
    assert!(!offered.contains(&opt), "a colored spell isn't a target");
    act(&mut g, Action::Target(obj(ring)));
    run(&mut g, first);
    assert_eq!(zone(&g, ring), Zone::Graveyard);
}

#[test]
fn consign_to_memory_counters_a_triggered_ability() {
    let mut g = game_with(2, 2);
    let scholar = hand(&mut g, 0, "Steamcore Scholar");
    let consign = hand(&mut g, 0, "Consign to Memory");
    act(&mut g, Action::Cast(scholar));
    pass_until(&mut g, |g| {
        zone(g, scholar) == Zone::Battlefield && !g.items.is_empty()
    });
    let before = hand_len(&g, 0);
    act(&mut g, Action::CastX(consign, 0));
    assert!(object_targets(&g).contains(&scholar));
    act(&mut g, Action::Target(obj(scholar)));
    run(&mut g, first);
    // The draw-two trigger was countered: only Consign left the hand.
    assert_eq!(hand_len(&g, 0), before - 1);
}

#[test]
fn consign_to_memory_cant_target_an_activated_ability() {
    let mut g = game_with(2, 2);
    let frog = put(&mut g, 0, "Psychic Frog");
    let card = hand(&mut g, 0, "Plains");
    let consign = hand(&mut g, 0, "Consign to Memory");
    act(&mut g, Action::ActivateWith(frog, 0, card));
    assert!(!g.items.is_empty());
    // Its only ability on the stack is activated: no target, so it can't be cast.
    assert!(!g.legal_actions().contains(&Action::Cast(consign)));
}

// ---- Engineered Explosives ----

#[test]
fn engineered_explosives_sunburst_and_destroys_that_mana_value() {
    let mut g = with_lands(2, &["Plains", "Island", "Swamp"]);
    let ee = hand(&mut g, 0, "Engineered Explosives");
    act(&mut g, Action::CastX(ee, 3));
    run(&mut g, first);
    assert_eq!(zone(&g, ee), Zone::Battlefield);
    assert_eq!(kind(&g, ee), 3, "three colors spent");
    let three = put(&mut g, 1, "Steamcore Scholar");
    let two = put(&mut g, 1, "Psychic Frog");
    put(&mut g, 0, "Mountain");
    put(&mut g, 0, "Mountain");
    activate(&mut g, ee, 0, first);
    assert_eq!(zone(&g, ee), Zone::Graveyard);
    assert_eq!(zone(&g, three), Zone::Graveyard);
    assert_eq!(zone(&g, two), Zone::Battlefield);
    assert_eq!(untapped_lands(&g, 1), 0); // seat 1 had no lands: nothing else to check
}

#[test]
fn engineered_explosives_one_color_twice_is_one_counter() {
    let mut g = with_lands(2, &["Island", "Island"]);
    let ee = hand(&mut g, 0, "Engineered Explosives");
    act(&mut g, Action::CastX(ee, 2));
    run(&mut g, first);
    assert_eq!(kind(&g, ee), 1);
}

#[test]
fn engineered_explosives_put_onto_the_battlefield_has_none() {
    let mut g = game_with(2, 1);
    let ee = put(&mut g, 0, "Engineered Explosives");
    assert_eq!(kind(&g, ee), 0);
}

// ---- Psychic Frog ----

#[test]
fn psychic_frog_draws_on_combat_damage_to_a_player_four_seats() {
    let mut g = game_with(4, 1);
    let frog = put(&mut g, 0, "Psychic Frog");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(frog, 2));
    act(&mut g, Action::FinishAttacks);
    let before = hand_len(&g, 0);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
    assert_eq!(hand_len(&g, 0), before + 1);
}

#[test]
fn psychic_frog_draws_on_combat_damage_to_a_planeswalker() {
    let mut g = game_with(4, 1);
    let frog = put(&mut g, 0, "Psychic Frog");
    let walker = put(&mut g, 2, "The Wandering Emperor");
    g.objects[walker.0 as usize].loyalty = 3;
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlaneswalker(frog, walker));
    act(&mut g, Action::FinishAttacks);
    let before = hand_len(&g, 0);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.objects[walker.0 as usize].loyalty, 2);
    assert_eq!(hand_len(&g, 0), before + 1);
}

#[test]
fn psychic_frog_discards_for_a_counter_and_exiles_three_for_flying() {
    let mut g = game_with(2, 1);
    let frog = put(&mut g, 0, "Psychic Frog");
    let card = hand(&mut g, 0, "Plains");
    act(&mut g, Action::ActivateWith(frog, 0, card));
    run(&mut g, first);
    assert_eq!(counters(&g, frog), 1);
    assert_eq!(zone(&g, card), Zone::Graveyard);
    // Two cards in the graveyard: not enough to exile three.
    graveyard(&mut g, 0, "Plains");
    assert!(!g
        .legal_actions()
        .iter()
        .any(|a| matches!(a, Action::ActivateWith(f, 1, _) if *f == frog)));
    let third = graveyard(&mut g, 0, "Island");
    act(&mut g, Action::ActivateWith(frog, 1, third));
    let rest: Vec<ObjId> = g.players[0]
        .graveyard
        .iter()
        .copied()
        .filter(|&c| c != third)
        .collect();
    assert!(is_pick(&g, rest[0]) && !is_pick(&g, third));
    act(&mut g, Action::Pick(rest[0]));
    act(&mut g, Action::Pick(rest[1]));
    run(&mut g, first);
    assert!(g.players[0].graveyard.is_empty());
    assert!(g.keywords(frog).has(Keywords::FLYING));
}

// ---- Spoils of the Vault ----

#[test]
fn spoils_of_the_vault_reveals_until_the_name() {
    let mut g = game_with(2, 1);
    let wanted = lib(&mut g, 0, "Sol Ring");
    let a = lib(&mut g, 0, "Island");
    let b = lib(&mut g, 0, "Grizzly Bears");
    let spoils = hand(&mut g, 0, "Spoils of the Vault");
    act(&mut g, Action::Cast(spoils));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Pick(c) if g.def_of(*c).name == "Sol Ring"))
            .unwrap_or(l[0])
    });
    assert_eq!(zone(&g, wanted), Zone::Hand);
    assert_eq!(zone(&g, a), Zone::Exile);
    assert_eq!(zone(&g, b), Zone::Exile);
    assert_eq!(life(&g)[0], 38);
}

// ---- Heartless Act ----

#[test]
fn heartless_act_destroys_only_a_creature_with_no_counters() {
    let mut g = game_with(2, 2);
    let plain = put(&mut g, 1, "Grizzly Bears");
    let grown = put(&mut g, 1, "Psychic Frog");
    g.objects[grown.0 as usize].counters = 1;
    let act_ = hand(&mut g, 0, "Heartless Act");
    act(&mut g, Action::CastModal(act_, 0));
    let offered = object_targets(&g);
    assert!(
        offered.contains(&plain) && !offered.contains(&grown),
        "{offered:?}"
    );
    act(&mut g, Action::Target(obj(plain)));
    run(&mut g, first);
    assert_eq!(zone(&g, plain), Zone::Graveyard);
}

#[test]
fn heartless_act_removes_up_to_three_counters() {
    let mut g = game_with(2, 2);
    let grown = put(&mut g, 1, "Psychic Frog");
    g.objects[grown.0 as usize].counters = 4;
    let act_ = hand(&mut g, 0, "Heartless Act");
    act(&mut g, Action::CastModal(act_, 1));
    act(&mut g, Action::Target(obj(grown)));
    run(&mut g, not_no);
    assert_eq!(counters(&g, grown), 1);
}

// ---- The Wandering Emperor ----

#[test]
fn wandering_emperor_activates_at_instant_speed_the_turn_she_entered() {
    let mut g = game_with(2, 2);
    let emperor = hand(&mut g, 0, "The Wandering Emperor");
    cast(&mut g, emperor, first);
    assert_eq!(zone(&g, emperor), Zone::Battlefield);
    advance(&mut g, |g| {
        g.step == Step::BeginCombat && matches!(g.pending, Pending::Priority(0))
    });
    assert!(
        g.legal_actions().contains(&Action::Loyalty(emperor, 1)),
        "the −1 in combat"
    );
    act(&mut g, Action::Loyalty(emperor, 1));
    run(&mut g, first);
    assert_eq!(tokens(&g, 0, "Samurai").len(), 1);
}

#[test]
fn wandering_emperor_is_sorcery_speed_after_that_turn() {
    let mut g = game_with(2, 2);
    let emperor = put(&mut g, 0, "The Wandering Emperor");
    g.objects[emperor.0 as usize].loyalty = 3;
    advance(&mut g, |g| {
        g.step == Step::BeginCombat && matches!(g.pending, Pending::Priority(0))
    });
    assert!(!g.legal_actions().iter().any(|a| matches!(a, Action::Loyalty(..))));
}

#[test]
fn wandering_emperor_exiles_a_tapped_creature_and_gains_two() {
    let mut g = game_with(2, 2);
    let emperor = put(&mut g, 0, "The Wandering Emperor");
    g.objects[emperor.0 as usize].loyalty = 3;
    let untapped = put(&mut g, 1, "Grizzly Bears");
    let tapped_one = put(&mut g, 1, "Psychic Frog");
    g.objects[tapped_one.0 as usize].tapped = true;
    act(&mut g, Action::Loyalty(emperor, 2));
    let offered = object_targets(&g);
    assert!(offered.contains(&tapped_one) && !offered.contains(&untapped));
    act(&mut g, Action::Target(obj(tapped_one)));
    run(&mut g, first);
    assert_eq!(zone(&g, tapped_one), Zone::Exile);
    assert_eq!(life(&g)[0], 42);
}

// ---- Intimidation Tactics, Dreams of Steel and Oil ----

#[test]
fn intimidation_tactics_exiles_an_artifact_or_creature_card_four_seats() {
    let mut g = game_with(4, 1);
    let bears = hand(&mut g, 2, "Grizzly Bears");
    let land = hand(&mut g, 2, "Island");
    let ring = hand(&mut g, 2, "Sol Ring");
    let spell = hand(&mut g, 0, "Intimidation Tactics");
    act(&mut g, Action::Cast(spell));
    act(&mut g, Action::Target(Target::Player(2)));
    pass_until(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert!(is_pick(&g, bears) && is_pick(&g, ring) && !is_pick(&g, land));
    act(&mut g, Action::Pick(ring));
    run(&mut g, first);
    assert_eq!(zone(&g, ring), Zone::Exile);
    assert_eq!(zone(&g, bears), Zone::Hand);
}

#[test]
fn dreams_of_steel_and_oil_exiles_from_hand_and_graveyard() {
    let mut g = game_with(4, 1);
    let bears = hand(&mut g, 2, "Grizzly Bears");
    let ring = graveyard(&mut g, 2, "Sol Ring");
    let land = graveyard(&mut g, 2, "Island");
    let spell = hand(&mut g, 0, "Dreams of Steel and Oil");
    act(&mut g, Action::Cast(spell));
    act(&mut g, Action::Target(Target::Player(2)));
    pass_until(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    act(&mut g, Action::Pick(bears));
    assert!(is_pick(&g, ring) && !is_pick(&g, land));
    act(&mut g, Action::Pick(ring));
    run(&mut g, first);
    assert_eq!(zone(&g, bears), Zone::Exile);
    assert_eq!(zone(&g, ring), Zone::Exile);
    assert_eq!(zone(&g, land), Zone::Graveyard);
}

// ---- Planar Genesis ----

#[test]
fn planar_genesis_puts_a_land_tapped_else_a_card_in_hand() {
    let mut g = game_with(2, 2);
    let deep = lib(&mut g, 0, "Grizzly Bears");
    let land = lib(&mut g, 0, "Island");
    for _ in 0..3 {
        lib(&mut g, 0, "Sol Ring");
    }
    let spell = hand(&mut g, 0, "Planar Genesis");
    act(&mut g, Action::Cast(spell));
    pass_until(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert!(is_pick(&g, land) && !is_pick(&g, deep));
    act(&mut g, Action::Pick(land));
    run(&mut g, first);
    assert_eq!(zone(&g, land), Zone::Battlefield);
    assert!(tapped(&g, land));
    assert_eq!(
        g.players[0].library.last(),
        Some(&deep),
        "the other three went to the bottom"
    );
}

#[test]
fn planar_genesis_without_a_land_takes_a_card() {
    let mut g = game_with(2, 2);
    let land = lib(&mut g, 0, "Island");
    let ring = lib(&mut g, 0, "Sol Ring");
    for _ in 0..2 {
        lib(&mut g, 0, "Grizzly Bears");
    }
    let spell = hand(&mut g, 0, "Planar Genesis");
    act(&mut g, Action::Cast(spell));
    pass_until(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    act(&mut g, Action::No);
    assert!(is_pick(&g, ring) && is_pick(&g, land));
    act(&mut g, Action::Pick(ring));
    run(&mut g, first);
    assert_eq!(zone(&g, ring), Zone::Hand);
    assert_eq!(zone(&g, land), Zone::Library);
}

// ---- Sundering Titan ----

#[test]
fn sundering_titan_destroys_a_land_of_each_basic_type() {
    let mut g = game_with(2, 2);
    let titan = hand(&mut g, 0, "Sundering Titan");
    act(&mut g, Action::Cast(titan));
    pass_until(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    // Pick seat 1's land of each type.
    for _ in 0..5 {
        let l = g.legal_actions();
        let theirs = l
            .iter()
            .copied()
            .find(|a| matches!(a, Action::Pick(x) if g.objects[x.0 as usize].controller == 1))
            .expect("one of seat 1's lands");
        act(&mut g, theirs);
    }
    run(&mut g, first);
    assert_eq!(zone(&g, titan), Zone::Battlefield);
    let lands = |p: usize| g.permanents(p).filter(|&x| g.types_of(x).land).count();
    assert_eq!(lands(1), 5);
    assert_eq!(lands(0), 10);
}

// ---- Steamcore Scholar ----

#[test]
fn steamcore_scholar_discards_one_instant_or_two_others() {
    let mut g = game_with(2, 2);
    let opt = hand(&mut g, 0, "Opt");
    let scholar = hand(&mut g, 0, "Steamcore Scholar");
    act(&mut g, Action::Cast(scholar));
    pass_until(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    let before = hand_len(&g, 0);
    act(&mut g, Action::Pick(opt));
    assert!(
        g.legal_actions().contains(&Action::No),
        "the second card is optional"
    );
    act(&mut g, Action::No);
    run(&mut g, first);
    assert_eq!(hand_len(&g, 0), before - 1);
    assert_eq!(zone(&g, opt), Zone::Graveyard);
}

#[test]
fn steamcore_scholar_may_still_discard_two_after_an_instant() {
    let mut g = game_with(2, 2);
    let opt = hand(&mut g, 0, "Opt");
    let opt2 = hand(&mut g, 0, "Opt");
    let scholar = hand(&mut g, 0, "Steamcore Scholar");
    act(&mut g, Action::Cast(scholar));
    pass_until(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    let before = hand_len(&g, 0);
    act(&mut g, Action::Pick(opt));
    act(&mut g, Action::Pick(opt2));
    run(&mut g, first);
    assert_eq!(hand_len(&g, 0), before - 2);
    assert_eq!(zone(&g, opt2), Zone::Graveyard);
}

#[test]
fn steamcore_scholar_another_card_means_a_second_discard() {
    let mut g = game_with(2, 2);
    let land = hand(&mut g, 0, "Island");
    let scholar = hand(&mut g, 0, "Steamcore Scholar");
    act(&mut g, Action::Cast(scholar));
    pass_until(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    let before = hand_len(&g, 0);
    act(&mut g, Action::Pick(land));
    assert!(matches!(g.pending, Pending::Decide(_)), "a second card");
    assert!(
        !g.legal_actions().contains(&Action::No),
        "the second card is required"
    );
    run(&mut g, first);
    assert_eq!(hand_len(&g, 0), before - 2);
}

// ---- Atraxa, Grand Unifier ----

#[test]
fn atraxa_takes_one_card_of_each_type() {
    let mut g = game_with(2, 2);
    for _ in 0..6 {
        lib(&mut g, 0, "Island");
    }
    let bears = lib(&mut g, 0, "Grizzly Bears");
    let bears2 = lib(&mut g, 0, "Grizzly Bears");
    let ring = lib(&mut g, 0, "Sol Ring");
    let opt = lib(&mut g, 0, "Opt");
    let atraxa = hand(&mut g, 0, "Atraxa, Grand Unifier");
    let before = hand_len(&g, 0);
    act(&mut g, Action::Cast(atraxa));
    pass_until(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    act(&mut g, Action::Pick(bears));
    assert!(!is_pick(&g, bears2), "a second creature");
    act(&mut g, Action::Pick(ring));
    act(&mut g, Action::Pick(opt));
    let island = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Pick(_)))
        .expect("a land");
    act(&mut g, island);
    assert!(
        !g.legal_actions().iter().any(|a| matches!(a, Action::Pick(_))),
        "nothing left to take"
    );
    run(&mut g, first);
    assert_eq!(hand_len(&g, 0), before - 1 + 4);
    assert_eq!(zone(&g, bears2), Zone::Library);
    let lib_len = g.players[0].library.len();
    assert_eq!(
        g.players[0].library[..6].iter().filter(|&&c| c == bears2).count(),
        1,
        "{lib_len}"
    );
}

// ---- Ambitious Augmenter, Khan ----

#[test]
fn ambitious_augmenter_increments() {
    let mut g = game_with(2, 2);
    let aug = put(&mut g, 0, "Ambitious Augmenter");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast(&mut g, bears, first);
    assert_eq!(counters(&g, aug), 1);
}

#[test]
fn khan_sacrifices_augmenter_which_leaves_a_fractal_with_its_counters() {
    let mut g = game_with(2, 2);
    let aug = put(&mut g, 0, "Ambitious Augmenter");
    g.objects[aug.0 as usize].counters = 2;
    let khan = hand(&mut g, 0, "Khan, Vengeful Heart");
    act(&mut g, Action::Cast(khan));
    pass_until(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert!(!is_pick(&g, khan), "another creature");
    let before = hand_len(&g, 0);
    act(&mut g, Action::Pick(aug));
    run(&mut g, first);
    assert_eq!(zone(&g, aug), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), before + 2);
    let fractal = tokens(&g, 0, "Fractal");
    assert_eq!(fractal.len(), 1);
    // Two, plus increment's for Khan (four mana spent is more than its 3/3).
    assert_eq!(counters(&g, fractal[0]), 3);
}

#[test]
fn khan_declines_and_draws_nothing() {
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Grizzly Bears");
    let khan = hand(&mut g, 0, "Khan, Vengeful Heart");
    act(&mut g, Action::Cast(khan));
    pass_until(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    let before = hand_len(&g, 0);
    act(&mut g, Action::No);
    run(&mut g, first);
    assert_eq!(hand_len(&g, 0), before);
}

#[test]
fn khan_can_be_cast_from_exile() {
    let mut g = game_with(2, 2);
    let khan = g.add_card(0, cid("Khan, Vengeful Heart"), Zone::Exile);
    assert!(g.legal_actions().contains(&Action::Cast(khan)));
}

#[test]
fn augmenter_without_counters_leaves_no_fractal() {
    let mut g = game_with(2, 0);
    let aug = put(&mut g, 0, "Ambitious Augmenter");
    let bears = put(&mut g, 1, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(aug));
    act(&mut g, Action::FinishAttacks);
    pass_until(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    act(
        &mut g,
        Action::Block {
            blocker: bears,
            attacker: aug,
        },
    );
    act(&mut g, Action::FinishBlocks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(zone(&g, aug), Zone::Graveyard);
    assert!(tokens(&g, 0, "Fractal").is_empty());
}

// ---- Gemstone Mine ----

#[test]
fn gemstone_mine_enters_with_three_and_is_sacrificed_with_none_left() {
    let mut g = with_lands(2, &[]);
    let mine = hand(&mut g, 0, "Gemstone Mine");
    act(&mut g, Action::PlayLand(mine));
    assert_eq!(kind(&g, mine), 3);
    g.objects[mine.0 as usize].kind_counters = 1;
    let ring = hand(&mut g, 0, "Sol Ring");
    cast(&mut g, ring, first);
    assert_eq!(zone(&g, ring), Zone::Battlefield);
    assert_eq!(zone(&g, mine), Zone::Graveyard);
}

#[test]
fn gemstone_mine_keeps_going_while_it_has_counters() {
    let mut g = with_lands(2, &[]);
    let mine = hand(&mut g, 0, "Gemstone Mine");
    act(&mut g, Action::PlayLand(mine));
    let ring = hand(&mut g, 0, "Sol Ring");
    cast(&mut g, ring, first);
    assert_eq!(kind(&g, mine), 2);
    assert_eq!(zone(&g, mine), Zone::Battlefield);
}

// ---- Bristlebane Battler ----

#[test]
fn bristlebane_battler_sheds_a_counter_as_another_creature_enters() {
    let mut g = game_with(2, 4);
    let battler = hand(&mut g, 0, "Bristlebane Battler");
    cast(&mut g, battler, first);
    assert_eq!(counters(&g, battler), -5);
    assert_eq!(g.power(battler), 1);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast(&mut g, bears, first);
    assert_eq!(counters(&g, battler), -4);
}

// ---- support ----

#[test]
fn every_lane_w5_meta6_card_is_supported() {
    for name in bolt_cards::scripts::W5_META6_SCRIPTED {
        supported(name);
    }
    // Still parked (each needs more than these pieces):
    // Theorist's Sanctum: [needs:choice] behold a Jace: the engine beholds by itself.
    // Ajani, Nacatl Pariah // Ajani, Nacatl Avenger: [needs:token=2/1 white Cat Warrior creature token] and the back's reflexive red-permanent check.
    // Petrified Hamlet: [needs:choice] choose a land card name (no Decision names any card).
    // Superior Spider-Man: [needs:copy] enter as a copy of a graveyard creature card with its own name and a 4/4 body.
    // Pithing Needle: [needs:choice] choose any card name.
    // Uldaros Theorix: [needs:copy][needs:zone-cast] copies of exiled cards cast free, total mana value 6.
    // Pinnacle Emissary: [needs:token=1/1 colorless Drone artifact creature token with flying and "This token can block only creatures with flying."]
    // Tamiyo, Inquisitive Student: [needs:keyword-trigger] "when you draw your third card in a turn".
    // The Legend of Roku: [needs:token=4/4 red Dragon creature token with flying and firebending 4] back face.
    // Magda, the Hoardmaster: [needs:token=4/4 red Scorpion Dragon creature token with flying and haste]
    // Disruptor Flute: [needs:choice] choose any card name.
    // Murktide Regent: [needs:counters] counters per instant/sorcery exiled by delve; leaves-your-graveyard trigger.
    // The Stone Brain: [needs:choice] choose any card name (opponent's cards).
    // Outrageous Robbery: [needs:zone-cast] play face-down exiled cards, mana of any type.
    // Q, Stacking the Deck: [needs:copy] granted copy ability on an exiled card.
    // The Filigree Sylex: [needs:counters] "remove ten oil counters from among permanents you control" as a cost.
    // Chainsaw: [needs:keyword-trigger] "whenever one or more creatures die" batch trigger; +X/+0 per rev counter.
    // Kili the Resourceful: [needs:keyword-trigger] storied (enduring story).
    // Thorin, Mountain-king: [needs:choice] attach any number of target Equipment, reflexive trigger.
    // Dwalin, Weaponmaster: [needs:counters] hone counters.
    // Suppression Ray // Orderly Plaza: [needs:counters][needs:choice] pay any {E}, choose that many tapped creatures for stun counters.
    // Ancient Vendetta: [needs:choice] choose any card name.
    // Portent of Calamity: [needs:zone-cast] reveal X, one per card type, free cast if four or more.
    // Wrenn and Six: [needs:zone-cast] emblem granting retrace.
    // Ral Zarek, Guest Lecturer: [needs:random] coin flips and skipped turns; -1 any number of target players.
    // Captain America, Super-Soldier: [needs:counters] hexproof for you and other Heroes while it has a shield counter.
    // Gastal Thrillroller: [needs:counters] return from the graveyard with a finality counter (sorcery speed, discard cost).
    // Master of Barbs: [needs:keyword-trigger] "whenever one or more opponents are dealt noncombat damage".
    // Suki, Courageous Rescuer: [needs:keyword-trigger] another permanent you control leaves during your turn, once each turn.
    // Dr. Joseph M'Benga: [needs:counters] doubling every kind of counter.
    // Leyline of Resonance: [needs:copy] copy a spell that targets only a single creature you control.
    // Fable of the Mirror-Breaker: [needs:token=2/2 red Goblin Shaman creature token with "Whenever this token attacks, create a Treasure token."]
    // Kozilek's Return: [needs:zone-cast] graveyard trigger on casting a big Eldrazi creature spell.
    // Tokka & Rahzar, Terrible Twos: [needs:keyword-trigger] a spell cast for less mana than its mana value.
    // Vengevine: [needs:zone-cast] return from the graveyard on your second creature spell each turn.
    // Gonti's Machinations: [needs:keyword-trigger] first life loss each turn.
    // Uthros, Titanic Godcore: [needs:counters] station with a land.
    // Essence Channeler: [needs:other] "as long as you've lost life this turn" static; its counters onto a target as it dies.
    // Galvanic Relay: [needs:zone-cast] play the exiled card only during your next turn.
    // Way of the Paradox: [needs:keyword-trigger] "whenever you activate a loyalty ability".
    // Burnout Bashtronaut: [needs:keyword-trigger] start your engines! / max speed.
    // Ugin's Binding: [needs:zone-cast] graveyard trigger on casting a big colorless spell.
    // Tragic Trajectory: [needs:keyword-trigger] void condition.
    // Suncleanser: [needs:counters] "can't have counters put on it" while the source remains.
    // Mosswood Dreadknight: [needs:zone-cast] cast it from the graveyard as an Adventure until the end of your next turn.
    // Liliana, the Last Hope: [needs:multiplayer] -2/-1 until your next turn at 4 seats.
    // Balustrade Wurm: [needs:counters] delirium return with a finality counter.
    // Braided Net: [needs:counters] net counters; craft with artifact; abilities stopped while tapped.
    // Liliana of the Veil: [needs:choice] -6 separates permanents into piles.
    // Phantom Interference: [needs:token=2/2 white Spirit creature token with flying]
    // Phantasmagorian: [needs:choice][needs:multiplayer] any player may discard three to counter it.
    // Perilous Snare: [needs:keyword-trigger] start your engines! / max speed.
    // Silvergill Mentor: [needs:choice] behold a Merfolk: the engine beholds by itself.
    // Assemble the Players: [needs:zone-cast] cast a small creature from the top of your library once each turn.
    // Ajani Unrelenting: [needs:keyword-trigger] "whenever you activate a loyalty ability".
    // Gollum, Riddle Master: [needs:choice] odd or even as it enters, modes not chosen before.
    // Gandalf, Goblins' Bane // Flameshape: [needs:zone-cast] face-down exiled cards playable while you control a Wizard.
    // Zhao, the Moon Slayer: [needs:counters] counter-gated Blood Moon.
    // Nexus of Becoming: [needs:copy] token copy of a card in hand as a 3/3 Golem.
    // Iona, Shield of Emeria: [needs:choice] "as it enters, choose a color" is asked only when its spell resolves (a reanimated Iona never chooses).
    // Elegy Acolyte: [needs:keyword-trigger] void condition.
    // Scout for Survivors: [needs:counters] up to three targets with total mana value 3 or less.
    // Dyadrine, Synthesis Amalgam: [needs:counters] remove a counter from each of two creatures, "if you do".
    // U.S.S. Enterprise-D, Galaxy-Class: [needs:keyword-trigger] charge counters put for the first time each turn.
    // Memorial Vault: [needs:zone-cast] exile the top X, playable this turn.
    // Suspend: [needs:counters] time counters and granted suspend.
    // Curse of Silence: [needs:choice] choose any card name.
    // Lost in the Maze: [needs:counters] X targets with stun counters.
    // Adagia, Windswept Bastion: [needs:copy] token copy "except it's legendary".
    // Null Summoner: [needs:zone-cast] cast the exiled card with threshold.
    // Anointed Peacekeeper: [needs:choice] choose any card name.
    // Umezawa's Jitte: [needs:counters] charge counters on any combat damage, modal remove-a-counter ability.
    // Assimilation Aegis: [needs:copy] equipped creature becomes a copy of the exiled card.
}

/// Only this lane's cards use core lane meta6's pieces.
#[test]
fn only_lane_w5_meta6_cards_use_the_meta6_pieces() {
    let cmd = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W5_META6_SCRIPTED;
    for d in cmd.defs.iter() {
        let faces: Vec<&CardDef> = std::iter::once(d).chain(d.back.as_deref()).collect();
        let uses = faces.iter().any(|f| {
            f.lp_pb.w5c_meta6 != Default::default() || {
                let s = format!(
                    "{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
                    f.spell,
                    f.kicked_spell,
                    f.modes,
                    f.triggers,
                    f.activated,
                    f.statics,
                    f.loyalty_abilities,
                    f.lp_pb
                );
                s.contains("LaneW5cMeta6") || s.contains("W5cM6")
            }
        });
        if uses {
            assert!(
                // Lane mod1 reuses "Exile N cards from your graveyard" (Salvage Titan).
                mine.contains(&d.name.as_str())
                    || d.name == "Salvage Titan"
                    || d.name == "The Sackville-Bagginses" // w5_stdm1
                    || ["Etched Oracle", "Pentad Prism", "Hei Bai, Spirit of Balance"].contains(&d.name.as_str()), // w5_ctrs
                "{} uses lane meta6's pieces",
                d.name
            );
        }
    }
}

// ---- determinize keeps what was looked at or revealed ----

/// Determinizing for `viewer` at several seeds leaves the decider's legal actions as they are.
fn same_after_determinize(g: &Game, viewer: usize) {
    let want = g.legal_actions();
    for seed in 0..24 {
        let mut h = g.clone();
        h.determinize(viewer, seed);
        assert_eq!(h.legal_actions(), want, "viewer {viewer}, seed {seed}");
    }
}

#[test]
fn determinize_mid_planar_genesis_keeps_the_looked_at_cards() {
    let mut g = game_with(2, 2);
    for _ in 0..8 {
        lib(&mut g, 0, "Island");
    }
    lib(&mut g, 0, "Grizzly Bears");
    lib(&mut g, 0, "Island");
    lib(&mut g, 0, "Sol Ring");
    lib(&mut g, 0, "Opt");
    let spell = hand(&mut g, 0, "Planar Genesis");
    act(&mut g, Action::Cast(spell));
    pass_until(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    same_after_determinize(&g, 0);
    act(&mut g, Action::No);
    same_after_determinize(&g, 0);
}

#[test]
fn determinize_mid_atraxa_keeps_the_revealed_cards_for_everyone() {
    let mut g = game_with(2, 2);
    for _ in 0..10 {
        lib(&mut g, 0, "Opt");
    }
    for _ in 0..6 {
        lib(&mut g, 0, "Island");
    }
    let bears = lib(&mut g, 0, "Grizzly Bears");
    lib(&mut g, 0, "Sol Ring");
    let atraxa = hand(&mut g, 0, "Atraxa, Grand Unifier");
    act(&mut g, Action::Cast(atraxa));
    pass_until(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    same_after_determinize(&g, 0);
    same_after_determinize(&g, 1);
    act(&mut g, Action::Pick(bears));
    same_after_determinize(&g, 0);
    same_after_determinize(&g, 1);
}

#[test]
fn determinize_mid_intimidation_tactics_keeps_the_revealed_hand_four_seats() {
    let mut g = game_with(4, 1);
    for _ in 0..6 {
        lib(&mut g, 2, "Island");
    }
    lib(&mut g, 2, "Sol Ring");
    hand(&mut g, 2, "Grizzly Bears");
    hand(&mut g, 2, "Island");
    let spell = hand(&mut g, 0, "Intimidation Tactics");
    act(&mut g, Action::Cast(spell));
    act(&mut g, Action::Target(Target::Player(2)));
    pass_until(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    same_after_determinize(&g, 0);
    same_after_determinize(&g, 1);
}

#[test]
fn consign_to_memory_replicate_copies_it() {
    let lands_spent = |x: u8| {
        let mut g = game_with(2, 2);
        let scholar = hand(&mut g, 0, "Steamcore Scholar");
        let consign = hand(&mut g, 0, "Consign to Memory");
        act(&mut g, Action::Cast(scholar));
        pass_until(&mut g, |g| {
            zone(g, scholar) == Zone::Battlefield && !g.items.is_empty()
        });
        let (lands, cards) = (untapped_lands(&g, 0), hand_len(&g, 0));
        act(&mut g, Action::CastX(consign, x));
        act(&mut g, Action::Target(obj(scholar)));
        run(&mut g, pick(vec![obj(scholar)]));
        // The draw-two trigger was countered either way: only Consign left the hand.
        assert_eq!(hand_len(&g, 0), cards - 1, "replicate {x}");
        lands - untapped_lands(&g, 0)
    };
    assert_eq!(lands_spent(1), lands_spent(0) + 1, "replicate {{1}} paid once");
}
