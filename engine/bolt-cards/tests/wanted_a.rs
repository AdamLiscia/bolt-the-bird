//! Wanted batch 12-14, lane A. Scripts in src/scripts/wanted_a.rs. Helpers copied from
//! tests/unban_1214.rs and tests/pg_grow_r1_pb.rs.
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
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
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

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => *g
            .legal_actions()
            .first()
            .unwrap_or_else(|| panic!("nothing legal at {:?} {:?} {:?}", g.pending, g.step, g.decision)),
    };
    act(g, a);
}

fn attach(g: &mut Game, gear: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[gear.0 as usize].attached_to = Some((to, zcc));
}

/// Seat 0 attacks seat `q` with `attacker` (no blocks), through combat damage, answering every
/// choice with the first legal one.
fn attack(g: &mut Game, attacker: ObjId, q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    if g.multi_combat {
        act(g, Action::AttackPlayer(attacker, q));
    } else {
        act(g, Action::Attack(attacker));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(g);
    }
}

/// The top `n` cards of `p`'s library (top first).
fn top_cards(g: &Game, p: usize, n: usize) -> Vec<ObjId> {
    g.players[p].library.iter().rev().take(n).copied().collect()
}

#[test]
fn every_lane_a_card_is_supported() {
    for &name in bolt_cards::scripts::WANTED_A_SCRIPTED {
        supported(name);
    }
}

#[test]
fn seal_of_primordium_sacrifices_to_destroy_an_artifact_or_enchantment_the_player_picks() {
    let mut g = game2();
    let seal = put(&mut g, 0, "Seal of Primordium");
    let ring = put(&mut g, 1, "Sol Ring");
    let study = put(&mut g, 1, "Rhystic Study");
    let bears = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(seal, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&ring) && offered.contains(&study), "{offered:?}");
    assert!(
        !offered.contains(&bears),
        "a creature isn't an artifact or enchantment"
    );
    act(&mut g, Action::Target(Target::Object(study)));
    settle(&mut g);
    assert_eq!(g.obj(study).zone, Zone::Graveyard);
    assert_eq!(
        g.obj(ring).zone,
        Zone::Battlefield,
        "the player's pick, not the engine's"
    );
    assert_eq!(g.obj(seal).zone, Zone::Graveyard, "sacrificed as the cost");
}

#[test]
fn carrion_call_makes_two_infect_insects() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Carrion Call");
    cast_with(&mut g, c, first);
    let insects = tokens(&g, 0, "Phyrexian Insect");
    assert_eq!(insects.len(), 2);
    for x in insects {
        assert!(g.def_of(x).infect, "with infect");
        assert_eq!((g.power(x), g.toughness(x)), (1, 1));
    }
}

#[test]
fn krosan_verge_taps_for_colorless_and_fetches_a_forest_and_a_plains_tapped() {
    let mut g = game2();
    let verge = put(&mut g, 0, "Krosan Verge");
    g.add_card(0, cid("Forest"), Zone::Library);
    let forests = named(&g, 0, "Forest").len();
    let plains = named(&g, 0, "Plains").len();
    act(&mut g, Action::Activate(verge, 0));
    let mut picked: Vec<String> = vec![];
    run(&mut g, |g: &Game| {
        if let Some(Decision::Search { .. }) = g.decision {
            let l = g.legal_actions();
            if let Some(&Action::Pick(c)) = l.iter().find(|a| matches!(a, Action::Pick(_))) {
                picked.push(g.def_of(c).name.clone());
                return Action::Pick(c);
            }
        }
        first(g)
    });
    assert_eq!(
        picked,
        vec!["Forest".to_string(), "Plains".to_string()],
        "the player picks each"
    );
    assert_eq!(g.obj(verge).zone, Zone::Graveyard, "sacrificed");
    let new_forests = named(&g, 0, "Forest");
    let new_plains = named(&g, 0, "Plains");
    assert_eq!(new_forests.len(), forests + 1);
    assert_eq!(new_plains.len(), plains + 1);
    assert!(
        new_forests.iter().any(|&f| g.obj(f).tapped),
        "the Forest enters tapped"
    );
    assert!(
        new_plains.iter().any(|&f| g.obj(f).tapped),
        "the Plains enters tapped"
    );
}

#[test]
fn mycosynth_fiend_counts_every_opponents_poison() {
    let mut g = multi(4);
    let fiend = put(&mut g, 0, "Mycosynth Fiend");
    assert_eq!(g.power(fiend), 2);
    g.players[1].poison = 2;
    g.players[3].poison = 1;
    g.players[0].poison = 5; // your own don't count
    assert_eq!((g.power(fiend), g.toughness(fiend)), (5, 5));
}

#[test]
fn staff_of_compleation_pays_life_for_each_ability_and_untaps_for_five() {
    let mut g = game2();
    let staff = put(&mut g, 0, "Staff of Compleation");
    let mine = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Sol Ring");
    let life0 = life(&g)[0];
    act(&mut g, Action::Activate(staff, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&mine), "a permanent you own");
    assert!(!offered.contains(&theirs), "not one an opponent owns");
    act(&mut g, Action::Target(Target::Object(mine)));
    settle(&mut g);
    assert_eq!(g.obj(mine).zone, Zone::Graveyard);
    assert_eq!(life(&g)[0], life0 - 1, "pay 1 life");
    assert!(g.obj(staff).tapped);
    act(&mut g, Action::Activate(staff, 3)); // {5}: untap
    settle(&mut g);
    assert!(!g.obj(staff).tapped, "untapped for {{5}}");
    let hand0 = g.players[0].hand.len();
    act(&mut g, Action::Activate(staff, 2)); // pay 4 life: draw
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), hand0 + 1);
    assert_eq!(life(&g)[0], life0 - 5, "pay 4 more life");
}

#[test]
fn staff_of_compleation_proliferates_for_three_life() {
    let mut g = game2();
    let staff = put(&mut g, 0, "Staff of Compleation");
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].counters = 1;
    let life0 = life(&g)[0];
    act(&mut g, Action::Activate(staff, 1));
    let mut done = false;
    run(&mut g, |g: &Game| {
        if matches!(g.decision, Some(Decision::Proliferate { .. })) {
            if !done {
                done = true;
                return Action::Pick(bears);
            }
            return Action::Yes;
        }
        first(g)
    });
    assert_eq!(g.obj(bears).counters, 2);
    assert_eq!(life(&g)[0], life0 - 3);
}

#[test]
fn sword_of_forge_and_frontier_exiles_two_to_play_and_grants_a_land_drop() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let elf = put(&mut g, 0, "Llanowar Elves");
        let sword = put(&mut g, 0, "Sword of Forge and Frontier");
        attach(&mut g, sword, elf);
        assert_eq!((g.power(elf), g.toughness(elf)), (3, 3));
        assert_eq!(
            g.protection(elf),
            [false, false, false, true, true],
            "red and green"
        );
        let top = top_cards(&g, 0, 2);
        let defender = seats - 1;
        attack(&mut g, elf, defender);
        assert_eq!(life(&g)[defender], 37, "{seats} seats: 3 combat damage");
        for c in top {
            assert_eq!(g.obj(c).zone, Zone::Exile, "{seats} seats");
            assert_eq!(g.obj(c).playable, Some((0, g.turn)), "playable this turn");
        }
        assert_eq!(g.extra_lands_this_turn[0], 1, "an additional land this turn");
    }
}

#[test]
fn vat_emergence_reanimates_from_any_graveyard_then_proliferates() {
    let mut g = multi(4);
    let theirs = graveyard(&mut g, 2, "Serra Angel");
    let _mine = graveyard(&mut g, 0, "Grizzly Bears");
    let pumped = put(&mut g, 0, "Llanowar Elves");
    g.objects[pumped.0 as usize].counters = 1;
    let v = hand(&mut g, 0, "Vat Emergence");
    act(&mut g, Action::Cast(v));
    let offered = object_targets(&g);
    assert!(offered.contains(&theirs), "any graveyard");
    act(&mut g, Action::Target(Target::Object(theirs)));
    let mut asked = false;
    run(&mut g, |g: &Game| {
        if matches!(g.decision, Some(Decision::Proliferate { .. })) {
            assert_eq!(g.pending, Pending::Decide(0), "the caster proliferates");
            if !asked {
                asked = true;
                return Action::Pick(pumped);
            }
            return Action::Yes;
        }
        first(g)
    });
    assert!(asked, "proliferate is the player's choice");
    assert_eq!(g.obj(theirs).zone, Zone::Battlefield);
    assert_eq!(g.obj(theirs).controller, 0, "under your control");
    assert_eq!(g.obj(pumped).counters, 2);
}

/// Kills player 0's `victim` with Murder, answering the dies trigger with `f`.
fn murder(g: &mut Game, victim: ObjId, mut f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(Target::Object(victim)));
    run(g, |g: &Game| f(g));
}

#[test]
fn atsushi_dies_and_the_player_chooses_treasures_or_cards() {
    // Treasures.
    let mut g = game2();
    let a = put(&mut g, 0, "Atsushi, the Blazing Sky");
    let mut modes_seen = vec![];
    murder(&mut g, a, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(1)) {
            modes_seen = l.clone();
            return Action::Mode(1);
        }
        first(g)
    });
    assert!(
        modes_seen.contains(&Action::Mode(0)),
        "both modes offered: {modes_seen:?}"
    );
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 3);
    // Cards.
    let mut g = game2();
    let a = put(&mut g, 0, "Atsushi, the Blazing Sky");
    let top = top_cards(&g, 0, 2);
    murder(&mut g, a, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(0)) {
            return Action::Mode(0);
        }
        first(g)
    });
    assert_eq!(tokens(&g, 0, "Treasure").len(), 0);
    for c in top {
        assert_eq!(g.obj(c).zone, Zone::Exile);
        assert!(
            g.obj(c).playable.is_some(),
            "playable until the end of your next turn"
        );
    }
}

#[test]
fn dragonmaster_outcast_needs_six_lands_at_upkeep() {
    // Five lands: nothing.
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Dragonmaster Outcast");
    turn_of(&mut g, 5, 0);
    assert!(tokens(&g, 0, "Dragon").is_empty(), "five lands");
    // Six lands: a 5/5 red flying Dragon.
    put(&mut g, 0, "Mountain");
    turn_of(&mut g, 7, 0);
    let dragons = tokens(&g, 0, "Dragon");
    assert_eq!(dragons.len(), 1, "six lands");
    let d = dragons[0];
    assert_eq!((g.power(d), g.toughness(d)), (5, 5));
    assert!(g.keywords(d).has(Keywords::FLYING));
    assert!(g.def_of(d).colors[3], "red");
    // Not on an opponent's upkeep.
    turn_of(&mut g, 8, 1);
    assert_eq!(tokens(&g, 0, "Dragon").len(), 1);
}

#[test]
fn keiga_dies_and_its_controller_takes_the_creature_they_target() {
    let mut g = multi(4);
    let keiga = put(&mut g, 0, "Keiga, the Tide Star");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 2, "Serra Angel");
    let mut offered = vec![];
    murder(&mut g, keiga, |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) && object_targets(g).contains(&angel) {
            offered = object_targets(g);
            return Action::Target(Target::Object(angel));
        }
        first(g)
    });
    assert!(
        offered.contains(&bears) && offered.contains(&angel),
        "{offered:?}"
    );
    assert_eq!(g.obj(keiga).zone, Zone::Graveyard);
    assert_eq!(g.obj(angel).controller, 0, "the player's pick");
    assert_eq!(g.obj(bears).controller, 1);
}

#[test]
fn rapacious_dragon_makes_two_treasures() {
    let mut g = game2();
    let r = hand(&mut g, 0, "Rapacious Dragon");
    cast_with(&mut g, r, first);
    assert_eq!(g.obj(r).zone, Zone::Battlefield);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
}

#[test]
fn skarrgan_hellkite_riots_and_pings_only_with_a_counter() {
    let mut g = game2();
    let h = hand(&mut g, 0, "Skarrgan Hellkite");
    cast_with(&mut g, h, first);
    assert!(
        g.obj(h).counters == 1 || g.keywords(h).has(Keywords::HASTE),
        "riot: a +1/+1 counter or haste"
    );
    let mut g = multi(4);
    let h = put(&mut g, 0, "Skarrgan Hellkite");
    assert!(
        !g.legal_actions().contains(&Action::Activate(h, 0)),
        "no +1/+1 counter: can't activate"
    );
    g.objects[h.0 as usize].counters = 1;
    assert!(g.legal_actions().contains(&Action::Activate(h, 0)));
    let e1 = put(&mut g, 1, "Llanowar Elves");
    let e2 = put(&mut g, 3, "Llanowar Elves");
    act(&mut g, Action::Activate(h, 0));
    let mut n = 0;
    run(&mut g, |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            let l = g.legal_actions();
            for t in [e1, e2] {
                let a = Action::Target(Target::Object(t));
                if l.contains(&a) && n < 2 {
                    n += 1;
                    return a;
                }
            }
        }
        first(g)
    });
    assert_eq!(g.obj(e1).zone, Zone::Graveyard, "1 damage each");
    assert_eq!(g.obj(e2).zone, Zone::Graveyard, "1 damage each");
}

#[test]
fn storms_wrath_hits_every_creature_and_planeswalker() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let shivan = put(&mut g, 2, "Shivan Dragon");
    let bolas = put(&mut g, 3, "Nicol Bolas, Planeswalker");
    g.objects[bolas.0 as usize].loyalty = 6;
    let w = hand(&mut g, 0, "Storm's Wrath");
    cast_with(&mut g, w, first);
    assert_eq!(g.obj(mine).zone, Zone::Graveyard, "yours too");
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    assert_eq!(g.obj(shivan).zone, Zone::Battlefield, "5/5 survives");
    assert_eq!(g.obj(bolas).loyalty, 2, "4 damage to the planeswalker");
    assert_eq!(life(&g), vec![40; 4], "no player is dealt damage");
}

#[test]
fn taurean_mauler_is_every_type_and_may_grow_when_any_opponent_casts() {
    for (answer_yes, want) in [(true, 1), (false, 0)] {
        let mut g = multi(4);
        let m = put(&mut g, 0, "Taurean Mauler");
        assert!(
            g.has_subtype(m, "Dragon") && g.has_subtype(m, "Goblin"),
            "changeling"
        );
        turn_of(&mut g, 4, 2);
        let b = hand(&mut g, 2, "Grizzly Bears");
        act(&mut g, Action::Cast(b));
        let mut asked = vec![];
        run(&mut g, |g: &Game| {
            if let Pending::Decide(p) = g.pending {
                asked.push(p);
            }
            if answer_yes {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(asked, vec![0], "the Mauler's controller chooses");
        assert_eq!(g.obj(m).counters, want);
    }
}

#[test]
fn thunderbreak_regent_burns_the_opponent_who_targets_a_dragon() {
    let mut g = multi(4);
    let regent = put(&mut g, 0, "Thunderbreak Regent");
    turn_of(&mut g, 4, 2);
    let bolt = hand(&mut g, 2, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Object(regent)]));
    assert_eq!(
        life(&g),
        vec![40, 40, 37, 40],
        "3 damage to the targeting player only"
    );
    assert_eq!(g.obj(regent).zone, Zone::Battlefield, "4/4 survives the Bolt");
    // Targeted by its own controller: nothing.
    let mut g = game2();
    let regent = put(&mut g, 0, "Thunderbreak Regent");
    let gg = hand(&mut g, 0, "Giant Growth");
    cast_with(&mut g, gg, pick(vec![Target::Object(regent)]));
    assert_eq!(life(&g), vec![40, 40]);
}

#[test]
fn zenith_festival_exiles_x_to_play_until_your_next_turn_ends() {
    let mut g = game2();
    let z = hand(&mut g, 0, "Zenith Festival");
    let top = top_cards(&g, 0, 3);
    act(&mut g, Action::CastX(z, 3));
    settle(&mut g);
    for c in &top {
        assert_eq!(g.obj(*c).zone, Zone::Exile);
        assert!(g.obj(*c).playable.is_some());
    }
    assert_eq!(g.obj(z).zone, Zone::Graveyard);
    assert!(g.def_of(z).harmonize, "harmonize from the graveyard");
}
