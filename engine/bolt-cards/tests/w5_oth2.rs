//! Cards push 5, round 2 lane oth2: the cards core lane oth2's pieces unlock, and the cards scripted
//! with pieces that already existed (src/scripts/w5_oth2.rs). Helpers copied from tests/w5_post1.rs.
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
    Ability, Action, Activated, CardDef, CommanderOptions, Decision, Effect, Filter, Game, Keywords,
    ManaCost, ObjId, Pending, Step, Target, Zone,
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

/// Player 0 casts Lightning Bolt at `t` and resolves it.
fn bolt(g: &mut Game, t: Target) {
    let b = hand(g, 0, "Lightning Bolt");
    cast_with(g, b, pick(vec![t]));
}

/// Picks a card when asked to (a search), else the first legal action.
fn pick_card(g: &Game) -> Action {
    let l = g.legal_actions();
    l.iter()
        .copied()
        .find(|a| matches!(a, Action::Pick(_)))
        .unwrap_or(l[0])
}

/// As `pick`, but each wanted target is used once, in order (separate "target" words may repeat).
fn pick_each(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut left = want;
    move |g: &Game| {
        let l = g.legal_actions();
        if let Some(i) = left.iter().position(|&t| l.contains(&Action::Target(t))) {
            return Action::Target(left.remove(i));
        }
        yes_or_first(g)
    }
}

/// Adds a made-up card to the game's definitions; its index.
fn made_up(g: &mut Game, d: CardDef) -> usize {
    let mut all = g.defs.to_vec();
    all.push(d);
    g.defs = std::sync::Arc::new(all);
    g.defs.len() - 1
}

/// A made-up creature for `p`, there since before this turn.
fn put_made(g: &mut Game, p: usize, d: CardDef) -> ObjId {
    let def = made_up(g, d);
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

fn colored(mut d: CardDef, c: usize) -> CardDef {
    d.colors = [false; 5];
    d.colors[c] = true;
    d
}

/// Seat 0 attacks with `a` (seat 1, two seats) and stops at declare blockers.
fn to_blocks(g: &mut Game, a: ObjId) {
    to_attacks(g);
    act(g, Action::Attack(a));
    act(g, Action::FinishAttacks);
    advance(g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
}

fn may_block(g: &Game, blocker: ObjId, attacker: ObjId) -> bool {
    legal(g, Action::Block { blocker, attacker })
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// Casts `card` choosing mode `m`, answering with `f`, and resolves everything.
fn cast_mode(g: &mut Game, card: ObjId, m: u8, f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastModal(card, m));
    run(g, f);
}

fn attach(g: &mut Game, aura: ObjId, host: ObjId) {
    let zcc = g.objects[host.0 as usize].zcc;
    g.objects[aura.0 as usize].attached_to = Some((host, zcc));
}

// ---- evasion and targeting ----

#[test]
fn dauthi_horror_cant_be_blocked_by_white_shadow_creatures() {
    supported("Dauthi Horror");
    let mut g = game_with(2, 1);
    let h = put(&mut g, 0, "Dauthi Horror");
    let white = put_made(
        &mut g,
        1,
        colored(
            CardDef::creature("Test White Shade", "{1}", 2, 2, Keywords::SHADOW),
            0,
        ),
    );
    let black = put_made(
        &mut g,
        1,
        colored(
            CardDef::creature("Test Black Shade", "{1}", 2, 2, Keywords::SHADOW),
            2,
        ),
    );
    let bear = put(&mut g, 1, "Grizzly Bears");
    to_blocks(&mut g, h);
    assert!(!may_block(&g, white, h), "white");
    assert!(may_block(&g, black, h), "black, with shadow");
    assert!(!may_block(&g, bear, h), "shadow");
}

#[test]
fn silhana_ledgewalker_is_blocked_only_by_fliers() {
    supported("Silhana Ledgewalker");
    let mut g = game_with(2, 1);
    let s = put(&mut g, 0, "Silhana Ledgewalker");
    let angel = put(&mut g, 1, "Serra Angel");
    let reach = put_made(
        &mut g,
        1,
        CardDef::creature("Test Reacher", "{1}", 1, 4, Keywords::REACH),
    );
    let bear = put(&mut g, 1, "Grizzly Bears");
    to_blocks(&mut g, s);
    assert!(may_block(&g, angel, s));
    assert!(!may_block(&g, reach, s), "reach isn't flying");
    assert!(!may_block(&g, bear, s));
    assert!(g.keywords(s).has(Keywords::HEXPROOF));
}

#[test]
fn species_8472_gains_life_per_land_name_and_dodges_artifact_creatures() {
    supported("Species 8472");
    let mut g = game_with(2, 2);
    let c = hand(&mut g, 0, "Species 8472");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), vec![45, 40], "five differently named lands (ten lands)");
    let s = named(&g, 0, "Species 8472")[0];
    g.objects[s.0 as usize].since_turn = 0;
    let thopter = put(&mut g, 1, "Ornithopter");
    let bear = put(&mut g, 1, "Grizzly Bears");
    to_blocks(&mut g, s);
    assert!(!may_block(&g, thopter, s));
    assert!(may_block(&g, bear, s));
}

#[test]
fn species_8472_cant_be_targeted_by_an_opponents_artifact_ability() {
    let mut g = game_with(4, 1);
    let s = put(&mut g, 0, "Species 8472");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let mut pinger = CardDef::creature("Test Ping Bot", "{1}", 1, 1, Keywords::NONE);
    pinger.types.artifact = true;
    pinger.activated.push(Activated {
        ability: Ability::new(
            vec![Filter::CREATURE],
            vec![Effect::Pump {
                slot: 0,
                power: -1,
                toughness: -1,
            }],
        ),
        ..Activated::default()
    });
    let theirs = put_made(&mut g, 2, pinger.clone());
    let mine = put_made(&mut g, 0, pinger);
    // Seat 2 gets priority on seat 0's turn.
    act(&mut g, Action::PassPriority);
    advance(&mut g, |g| g.pending == Pending::Priority(2));
    act(&mut g, Action::Activate(theirs, 0));
    assert!(
        !legal(&g, Action::Target(Target::Object(s))),
        "an opponent's artifact source"
    );
    assert!(legal(&g, Action::Target(Target::Object(bear))));
    act(&mut g, Action::Target(Target::Object(bear)));
    settle(&mut g);
    // Seat 0's own artifact may target it.
    advance(&mut g, |g| {
        g.pending == Pending::Priority(0) && g.items.is_empty()
    });
    act(&mut g, Action::Activate(mine, 0));
    assert!(legal(&g, Action::Target(Target::Object(s))), "your own artifact");
}

#[test]
fn aura_gnarlid_counts_every_aura_and_evades_lesser_power() {
    supported("Aura Gnarlid");
    let mut g = game_with(2, 1);
    let gn = put(&mut g, 0, "Aura Gnarlid");
    let dread = put(&mut g, 1, "Colossal Dreadmaw");
    let rancor = put(&mut g, 1, "Rancor");
    attach(&mut g, rancor, dread);
    assert_eq!(
        (g.power(gn), g.toughness(gn)),
        (3, 3),
        "an opponent's Aura counts"
    );
    let bear = put(&mut g, 1, "Grizzly Bears");
    to_blocks(&mut g, gn);
    assert!(!may_block(&g, bear, gn), "power 2 is less than 3");
    assert!(may_block(&g, dread, gn));
}

// ---- damage doublers ----

#[test]
fn angraths_marauders_doubles_your_sources_only() {
    supported("Angrath's Marauders");
    let mut g = game_with(4, 2);
    put(&mut g, 0, "Angrath's Marauders");
    bolt(&mut g, Target::Player(2));
    let bear = put(&mut g, 2, "Colossal Dreadmaw");
    bolt(&mut g, Target::Object(bear));
    assert_eq!(life(&g), vec![40, 40, 34, 40]);
    assert_eq!(zone(&g, bear), Zone::Graveyard, "6 damage to the 6/6");
}

#[test]
fn collective_inferno_doubles_the_chosen_type() {
    supported("Collective Inferno");
    let mut g = game_with(2, 1);
    let inferno = put(&mut g, 0, "Collective Inferno");
    g.objects[inferno.0 as usize].chosen_type = Some("Goblin".to_string());
    let guide = put(&mut g, 0, "Goblin Guide");
    let bear = put(&mut g, 0, "Grizzly Bears");
    attack_seat(&mut g, &[guide, bear], 1);
    assert_eq!(g.players[1].life, 40 - 4 - 2);
    // As it enters it asks for a creature type.
    let mut h = game_with(2, 3);
    let c = hand(&mut h, 0, "Collective Inferno");
    cast_with(&mut h, c, first);
    let x = named(&h, 0, "Collective Inferno")[0];
    assert!(h.objects[x.0 as usize].chosen_type.is_some());
}

#[test]
fn uncivil_unrest_doubles_creatures_with_a_counter() {
    supported("Uncivil Unrest");
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Uncivil Unrest");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[a.0 as usize].counters = 1;
    attack_seat(&mut g, &[a, b], 1);
    assert_eq!(g.players[1].life, 40 - 6 - 2);
}

#[test]
fn kuja_makes_a_wizard_and_transforms_with_four_then_doubles_wizards() {
    supported("Kuja, Genome Sorcerer // Trance Kuja, Fate Defied");
    let mut g = game_with(2, 1);
    let k = put(&mut g, 0, "Kuja, Genome Sorcerer // Trance Kuja, Fate Defied");
    advance(&mut g, |g| g.active == 1);
    let w = tokens(&g, 0, "Wizard");
    assert_eq!(w.len(), 1);
    assert!(tapped(&g, w[0]));
    assert_eq!(
        g.def_of(k).name,
        "Kuja, Genome Sorcerer // Trance Kuja, Fate Defied",
        "two Wizards"
    );
    let mut g = game_with(2, 1);
    let k = put(&mut g, 0, "Kuja, Genome Sorcerer // Trance Kuja, Fate Defied");
    put(&mut g, 0, "Prodigal Sorcerer");
    put(&mut g, 0, "Prodigal Sorcerer");
    advance(&mut g, |g| g.active == 1);
    assert_eq!(
        g.def_of(k).name,
        "Trance Kuja, Fate Defied",
        "four Wizards with the token"
    );
    turn_of(&mut g, 5, 0);
    attack_seat(&mut g, &[k], 1);
    assert_eq!(g.players[1].life, 40 - 8, "a Wizard you control: double");
}

// ---- delayed token removal ----

#[test]
fn old_hob_makes_a_hasty_mutant_destroyed_at_end_step() {
    supported("Old Hob, Alleycat Blues");
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Old Hob, Alleycat Blues");
    to_attacks(&mut g);
    let m = tokens(&g, 0, "Mutant");
    assert_eq!(m.len(), 1);
    assert_eq!((g.power(m[0]), g.toughness(m[0])), (2, 2));
    assert!(may_attack(&g, m[0]), "haste");
    act(&mut g, Action::Attack(m[0]));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    assert_eq!(g.players[1].life, 38);
    // {1}{W}: an attacking token only; then the end step destroys it.
    advance(&mut g, |g| g.active == 1);
    assert!(tokens(&g, 0, "Mutant").is_empty());
}

#[test]
fn kav_landseeker_sacrifices_the_lander_at_the_end_of_your_next_turn() {
    supported("Kav Landseeker");
    let mut g = game_with(2, 2);
    let c = hand(&mut g, 0, "Kav Landseeker");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Lander").len(), 1);
    advance(&mut g, |g| g.active == 1);
    assert_eq!(tokens(&g, 0, "Lander").len(), 1, "not this turn's end step");
    turn_of(&mut g, 5, 0);
    assert_eq!(tokens(&g, 0, "Lander").len(), 1);
    advance(&mut g, |g| g.active == 1);
    assert!(tokens(&g, 0, "Lander").is_empty(), "your next turn's end step");
}

// ---- creature-or-X targets ----

#[test]
fn gravkill_exiles_a_spacecraft_but_not_another_artifact() {
    supported("Gravkill");
    let mut g = game_with(2, 2);
    let ship = put(&mut g, 1, "Uthros Scanship");
    let stone = put(&mut g, 1, "Mind Stone");
    let c = hand(&mut g, 0, "Gravkill");
    act(&mut g, Action::Cast(c));
    assert!(legal(&g, Action::Target(Target::Object(ship))));
    assert!(!legal(&g, Action::Target(Target::Object(stone))));
    act(&mut g, Action::Target(Target::Object(ship)));
    settle(&mut g);
    assert_eq!(zone(&g, ship), Zone::Exile);
}

#[test]
fn embrace_oblivion_sacrifices_then_destroys_a_spacecraft() {
    supported("Embrace Oblivion");
    let mut g = game_with(2, 2);
    let ship = put(&mut g, 1, "Uthros Scanship");
    let stone = put(&mut g, 0, "Mind Stone");
    let c = hand(&mut g, 0, "Embrace Oblivion");
    let with = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::CastWith(x, v) if x == c && v == stone))
        .expect("sacrifice the Mind Stone");
    act(&mut g, with);
    run(&mut g, pick(vec![Target::Object(ship)]));
    assert_eq!(zone(&g, stone), Zone::Graveyard);
    assert_eq!(zone(&g, ship), Zone::Graveyard);
}

#[test]
fn light_years_exiles_and_its_controller_may_fetch_a_basic_to_hand() {
    supported("70,000 Light-Years from Home");
    let mut g = game_with(4, 1);
    let bear = put(&mut g, 2, "Grizzly Bears");
    let before = (hand_len(&g, 2), library(&g, 2));
    let c = hand(&mut g, 0, "70,000 Light-Years from Home");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(bear)));
    run(&mut g, pick_card);
    assert_eq!(zone(&g, bear), Zone::Exile);
    assert_eq!(
        (hand_len(&g, 2), library(&g, 2)),
        (before.0 + 1, before.1 - 1),
        "a Plains to seat 2's hand"
    );
    assert_eq!(g.permanents(2).count(), 5, "not onto the battlefield");
}

#[test]
fn broodheart_engine_returns_a_vehicle_card() {
    supported("Broodheart Engine");
    let mut g = game_with(2, 2);
    let e = put(&mut g, 0, "Broodheart Engine");
    let copter = graveyard(&mut g, 0, "Smuggler's Copter");
    let stone = graveyard(&mut g, 0, "Mind Stone");
    act(&mut g, Action::Activate(e, 0));
    assert!(legal(&g, Action::Target(Target::Object(copter))));
    assert!(!legal(&g, Action::Target(Target::Object(stone))));
    act(&mut g, Action::Target(Target::Object(copter)));
    settle(&mut g);
    assert_eq!(zone(&g, copter), Zone::Battlefield);
    assert_eq!(zone(&g, e), Zone::Graveyard, "sacrificed");
}

#[test]
fn tractor_beam_steals_and_keeps_it_tapped() {
    supported("Tractor Beam");
    let mut g = game_with(2, 2);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Tractor Beam");
    cast_with(&mut g, c, pick(vec![Target::Object(bear)]));
    assert_eq!(g.objects[bear.0 as usize].controller, 0);
    assert!(tapped(&g, bear));
    turn_of(&mut g, 5, 0);
    assert!(tapped(&g, bear), "doesn't untap");
    assert_eq!(g.objects[bear.0 as usize].controller, 0);
}

// ---- effects ----

#[test]
fn gomazoa_tucks_itself_and_the_creature_it_blocks() {
    supported("Gomazoa");
    let mut g = game_with(2, 1);
    let goma = put(&mut g, 0, "Gomazoa");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let libs = (library(&g, 0), library(&g, 1));
    advance(&mut g, |g| {
        g.active == 1 && matches!(g.pending, Pending::DeclareAttackers(_))
    });
    act(&mut g, Action::Attack(bear));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    act(
        &mut g,
        Action::Block {
            blocker: goma,
            attacker: bear,
        },
    );
    act(&mut g, Action::FinishBlocks);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    act(&mut g, Action::Activate(goma, 0));
    settle(&mut g);
    assert_eq!((zone(&g, goma), zone(&g, bear)), (Zone::Library, Zone::Library));
    assert_eq!(
        (library(&g, 0), library(&g, 1)),
        (libs.0 + 1, libs.1 - 1 + 1),
        "seat 1 drew for its turn"
    );
}

#[test]
fn gomazoa_still_tucks_what_it_blocked_if_it_leaves_in_response() {
    let mut g = game_with(2, 1);
    let goma = put(&mut g, 0, "Gomazoa");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let lib = library(&g, 1);
    advance(&mut g, |g| {
        g.active == 1 && matches!(g.pending, Pending::DeclareAttackers(_))
    });
    act(&mut g, Action::Attack(bear));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    act(
        &mut g,
        Action::Block {
            blocker: goma,
            attacker: bear,
        },
    );
    act(&mut g, Action::FinishBlocks);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    act(&mut g, Action::Activate(goma, 0));
    // In response, seat 0 bolts its own Gomazoa (0/3): it dies before the ability resolves.
    bolt(&mut g, Target::Object(goma));
    assert_eq!(zone(&g, goma), Zone::Graveyard);
    assert_eq!(
        zone(&g, bear),
        Zone::Library,
        "the creature it was blocking still goes"
    );
    assert_eq!(library(&g, 1), lib - 1 + 1, "seat 1 drew for its turn");
}

#[test]
fn duskmantle_seer_reveals_each_top_card_to_hand_for_life() {
    supported("Duskmantle Seer");
    let mut g = game_with(4, 1);
    put(&mut g, 0, "Duskmantle Seer");
    advance(&mut g, |g| g.turn == 7 && g.step == Step::Upkeep);
    for p in 0..4 {
        g.add_card(p, cid("Shivan Dragon"), Zone::Library);
    }
    let hands: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    settle(&mut g);
    assert_eq!(life(&g), vec![34, 34, 34, 34]);
    for p in 0..4 {
        assert_eq!(hand_len(&g, p), hands[p] + 1);
        assert!(g.players[p]
            .hand
            .iter()
            .any(|&c| g.def_of(c).name == "Shivan Dragon"));
    }
}

#[test]
fn shields_of_velis_vel_gives_a_players_creatures_every_type() {
    supported("Shields of Velis Vel");
    let mut g = game_with(4, 1);
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Shields of Velis Vel");
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    assert_eq!(g.toughness(theirs), 3);
    assert!(g.has_subtype(theirs, "Goblin") && g.has_subtype(theirs, "Wizard"));
    assert_eq!(g.toughness(mine), 2);
    assert!(!g.has_subtype(mine, "Goblin"));
}

#[test]
fn mr_spock_draws_two_for_each_draw() {
    supported("Mr. Spock, Science Officer");
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Mr. Spock, Science Officer");
    let lib = library(&g, 0);
    let d = hand(&mut g, 0, "Divination");
    cast_with(&mut g, d, first);
    assert_eq!(library(&g, 0), lib - 4);
}

#[test]
fn serra_avenger_cant_be_cast_in_your_first_three_turns() {
    supported("Serra Avenger");
    let mut g = game_with(2, 2);
    let c = hand(&mut g, 0, "Serra Avenger");
    g.w5co2.turns[0] = 3;
    assert!(!legal(&g, Action::Cast(c)), "your third turn");
    g.w5co2.turns[0] = 4;
    assert!(legal(&g, Action::Cast(c)), "your fourth turn");
}

/// Played from the game's first turn (Serra Avenger in seat 0's deck): seat 0 can't cast it on its
/// first three turns and can on its fourth.
#[test]
fn serra_avenger_played_from_the_start() {
    let mut deck = vec![cid("Plains"); 98];
    deck.push(cid("Serra Avenger"));
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = vec![deck.as_slice(), plains.as_slice()];
    let cmd: Vec<Vec<usize>> = vec![
        vec![cid("Bello, Bard of the Brambles")],
        vec![cid("Ms. Bumbleflower")],
    ];
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    for _ in 0..3 {
        put(&mut g, 0, "Plains");
    }
    g.start_turn(1, 0);
    for (k, turn) in [1u32, 3, 5, 7].into_iter().enumerate() {
        if turn > 1 {
            turn_of(&mut g, turn, 0);
        } else {
            advance(&mut g, |g| {
                g.step == Step::Main1 && g.pending == Pending::Priority(0)
            });
        }
        let c = hand(&mut g, 0, "Serra Avenger");
        assert_eq!(legal(&g, Action::Cast(c)), k == 3, "seat 0's turn {}", k + 1);
    }
}

#[test]
fn rhonas_needs_another_big_creature_and_pumps_another() {
    supported("Rhonas the Indomitable");
    let mut g = game_with(2, 3);
    let r = put(&mut g, 0, "Rhonas the Indomitable");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(r, 0));
    assert!(!legal(&g, Action::Target(Target::Object(r))), "another");
    act(&mut g, Action::Target(Target::Object(bear)));
    settle(&mut g);
    assert_eq!(g.power(bear), 4);
    assert!(g.keywords(bear).has(Keywords::TRAMPLE));
    to_attacks(&mut g);
    assert!(may_attack(&g, r), "the pumped Bears has power 4");
    let mut g = game_with(2, 1);
    let r = put(&mut g, 0, "Rhonas the Indomitable");
    put(&mut g, 0, "Grizzly Bears");
    to_attacks(&mut g);
    assert!(!may_attack(&g, r));
}

#[test]
fn faiths_fetters_gains_four_and_stops_attacks_and_nonmana_abilities() {
    supported("Faith's Fetters");
    supported("Merfolk Looter");
    let mut g = game_with(2, 2);
    let looter = put(&mut g, 0, "Merfolk Looter");
    assert!(legal(&g, Action::Activate(looter, 0)));
    let c = hand(&mut g, 0, "Faith's Fetters");
    cast_with(&mut g, c, pick(vec![Target::Object(looter)]));
    assert_eq!(g.players[0].life, 44);
    let f = named(&g, 0, "Faith's Fetters")[0];
    let zcc = g.objects[looter.0 as usize].zcc;
    assert_eq!(g.objects[f.0 as usize].attached_to, Some((looter, zcc)));
    assert!(!legal(&g, Action::Activate(looter, 0)));
    to_attacks(&mut g);
    assert!(!may_attack(&g, looter));
    // Enchant permanent: it stays on a noncreature permanent.
    let mut g = game_with(2, 2);
    let ench = put(&mut g, 1, "Phyrexian Arena");
    let c = hand(&mut g, 0, "Faith's Fetters");
    cast_with(&mut g, c, pick(vec![Target::Object(ench)]));
    let f = named(&g, 0, "Faith's Fetters")[0];
    assert_eq!(g.objects[f.0 as usize].attached_to.map(|a| a.0), Some(ench));
}

#[test]
fn megatons_fate_detonate_hits_each_creature_and_gives_rad() {
    supported("Megaton's Fate");
    let mut g = game_with(4, 2);
    let a = put(&mut g, 2, "Colossal Dreadmaw");
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Megaton's Fate");
    cast_mode(&mut g, c, 1, first);
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Graveyard, Zone::Graveyard));
    for q in 0..4 {
        assert_eq!(g.t8.rad[q].0, 4);
    }
    // Disarm: destroy an artifact, four Treasures.
    let mut g = game_with(2, 3);
    let stone = put(&mut g, 1, "Mind Stone");
    let c = hand(&mut g, 0, "Megaton's Fate");
    cast_mode(&mut g, c, 0, pick(vec![Target::Object(stone)]));
    assert_eq!(zone(&g, stone), Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 4);
}

// ---- repeated modes ----

#[test]
fn cabaretti_confluence_copies_exiles_and_pumps() {
    supported("Cabaretti Confluence");
    let mut g = game_with(4, 2);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let stone = put(&mut g, 2, "Mind Stone");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Cabaretti Confluence");
    // Mode 4: one of each (copy, exile, pump seat 2's creatures).
    cast_mode(
        &mut g,
        c,
        4,
        pick(vec![
            Target::Object(bear),
            Target::Object(stone),
            Target::Player(2),
        ]),
    );
    assert_eq!(zone(&g, stone), Zone::Exile);
    let copy = tokens(&g, 0, "Grizzly Bears");
    assert_eq!(copy.len(), 1);
    assert!(g.keywords(copy[0]).has(Keywords::HASTE));
    assert_eq!(g.power(theirs), 3);
    assert!(g.keywords(theirs).has(Keywords::FIRST_STRIKE));
    assert_eq!(g.power(bear), 2, "seat 0's creatures aren't pumped");
    advance(&mut g, |g| g.active == 1);
    assert!(
        tokens(&g, 0, "Grizzly Bears").is_empty(),
        "sacrificed at the end step"
    );
}

#[test]
fn cabaretti_confluence_may_copy_the_same_creature_twice() {
    let mut g = game_with(2, 2);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Cabaretti Confluence");
    cast_mode(&mut g, c, 0, pick(vec![Target::Object(bear)]));
    assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 3);
}

#[test]
fn maestros_confluence_returns_monocolored_shrinks_and_goads() {
    supported("Maestros Confluence");
    let mut g = game_with(4, 2);
    let bolt_card = graveyard(&mut g, 0, "Lightning Bolt");
    let div = graveyard(&mut g, 0, "Divination");
    let gold = graveyard(&mut g, 0, "Lightning Helix");
    let dread = put(&mut g, 2, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Maestros Confluence");
    let mut offered_gold = false;
    // Mode 2: two cards back, then goad seat 2's creatures.
    let mut answer = pick_each(vec![
        Target::Object(bolt_card),
        Target::Object(div),
        Target::Player(2),
    ]);
    cast_mode(&mut g, c, 2, |g: &Game| {
        offered_gold |= g.legal_actions().contains(&Action::Target(Target::Object(gold)));
        answer(g)
    });
    assert!(!offered_gold, "multicolored");
    assert_eq!((zone(&g, bolt_card), zone(&g, div)), (Zone::Hand, Zone::Hand));
    assert!(g.is_goaded(dread));
    // Mode 6: -3/-3 three times.
    let mut g = game_with(2, 2);
    let dread = put(&mut g, 1, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Maestros Confluence");
    cast_mode(&mut g, c, 6, pick(vec![Target::Object(dread)]));
    assert_eq!(zone(&g, dread), Zone::Graveyard);
}

// ---- the lane ----

// Still parked, by the piece each needs (one line each in their own lanes' files):
// - another lane: Chief Warg's Company (already scripted by w5_post1); Alpha Deathclaw, Shipbreaker
//   Kraken, Stormbreath Dragon (fixed monstrosity N) and Guardian Augmenter (commander scope) sit
//   with core-scope.
// - [needs:choice]: Predict (name a card), Turtles Forever (outside the game), Neheb and Jaya (any
//   number). Riveteers Confluence: "a land card from your hand or graveyard" has no piece yet.
// - layers: Amoeboid Changeling ("loses all creature types"), Polymorphist's Jest, Minimus
//   Containment, The Flesh Is Weak, Koh, Grell Philosopher, Majestic Myriarch, Concerted Effort.
// - linked exile / Sagas / control for as long as: All Good Things..., Roads Go Ever, Ever On, The
//   Horus Heresy, The Akroan War, The Super Hero Civil War, Colfenor's Urn, The Darkness Crystal,
//   Prowling Geistcatcher, The Spot, Vulcan Mind-Meld, Time Reaper, Mairsil.
// - Rescue Skiff: returning an Aura card to the battlefield needs its host choice (CR 303.4f).
// - the rest of the round-2 list: each needs its own new piece (devour, disguise, cloak, embalm,
//   firebending mana, borrowed abilities, combat-rule changes); see the list's park reasons.
#[test]
fn every_lane_w5_oth2_card_is_supported() {
    for name in bolt_cards::scripts::W5_OTH2_SCRIPTED {
        supported(name);
    }
}

#[test]
fn only_lane_w5_oth2_cards_use_the_oth2_pieces() {
    let cmd = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W5_OTH2_SCRIPTED;
    for d in cmd.defs.iter() {
        let faces: Vec<&CardDef> = std::iter::once(d).chain(d.back.as_deref()).collect();
        let uses = faces.iter().any(|f| {
            f.lp_pb.w5c_oth2 != Default::default() || {
                let s = format!(
                    "{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
                    f.spell, f.kicked_spell, f.modes, f.triggers, f.activated, f.statics, f.enters_counters
                );
                s.contains("LaneW5cOth2")
                    || s.matches("w5c_oth2: ").count() != s.matches("w5c_oth2: Any").count()
            }
        });
        if uses {
            assert!(
                mine.contains(&d.name.as_str()),
                "{} uses lane oth2's pieces",
                d.name
            );
        }
    }
}
