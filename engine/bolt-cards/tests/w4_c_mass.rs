//! Cards push 4, core lane mass: effects on everything that passes a list of tests. Engine half:
//! bolt-core/src/game/w4c_mass.rs; scripts: src/scripts/w4_c_mass.rs.
#![allow(dead_code, clippy::needless_range_loop, clippy::nonminimal_bool)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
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

/// Passes to the declare attackers step, then attacks each `(creature, seat)`, stopping there.
fn declare(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance_to_attacks(g);
    for &(c, q) in attacks {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

fn advance_to_attacks(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

#[test]
fn every_lane_w4_c_mass_card_is_supported() {
    // Parked, one line per card:
    // Hakbal of the Surging Soul: [needs:other] each Merfolk you control explores one after another, in an order you choose (Explore takes one target), and "you may put a land card from your hand onto the battlefield. If you don't, draw a card"
    // Final Showdown: [needs:choice] choose a creature you control without targeting as it resolves, for spree's second mode
    // The Mending of Dominaria: [needs:choice] mill two cards, then you may return any creature card from your graveyard to your hand
    // Divine Reckoning: scripted by p3
    for name in bolt_cards::scripts::W4_C_MASS_SCRIPTED {
        supported(name);
    }
}

/// Four seats with six of each basic land, attacks aimed at a player.
fn table4() -> Game {
    let mut g = game_with(4, 6);
    g.multi_combat = true;
    g
}

/// `put` for a planeswalker, with 3 loyalty.
fn walker(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].loyalty = 3;
    id
}

fn t(id: ObjId) -> Vec<Target> {
    vec![Target::Object(id)]
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// `owner`'s card on the battlefield under `p`'s control.
fn stolen(g: &mut Game, owner: usize, p: usize, name: &str) -> ObjId {
    let id = put(g, owner, name);
    g.objects[id.0 as usize].controller = p;
    id
}

/// Answers the first target offered of `want`, else the first legal action.
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

/// `action`, then everything resolves, answered with `f`.
fn go(g: &mut Game, action: Action, f: impl FnMut(&Game) -> Action) {
    assert!(can(g, action), "{action:?} isn't legal: {:?}", g.legal_actions());
    act(g, action);
    run(g, f);
}

/// Seat 0 casts `name` with no choices and it resolves.
fn cast(g: &mut Game, name: &str) -> ObjId {
    let c = hand(g, 0, name);
    go(g, Action::Cast(c), first);
    c
}

/// Seat 0 casts `name` with X = `x`.
fn cast_x(g: &mut Game, name: &str, x: u8) -> ObjId {
    let c = hand(g, 0, name);
    go(g, Action::CastX(c, x), first);
    c
}

/// Seat 0 activates ability `n` of `id` with X = `x`.
fn activate_x(g: &mut Game, id: ObjId, n: usize, x: u8) {
    let victim = None;
    go(g, Action::ActivateX { id, n, victim, x }, first);
}

fn zones(g: &Game, ids: &[ObjId]) -> Vec<Zone> {
    ids.iter().map(|&x| g.obj(x).zone).collect()
}

#[track_caller]
fn all_in(g: &Game, ids: &[ObjId], zone: Zone) {
    for &x in ids {
        assert_eq!(
            g.obj(x).zone,
            zone,
            "{} of seat {}",
            g.def_of(x).name,
            g.obj(x).owner
        );
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn shield(g: &mut Game, id: ObjId) {
    g.objects[id.0 as usize].shield_counters = 1;
}

fn regeneration(g: &mut Game, id: ObjId) {
    let turn = g.turn;
    g.objects[id.0 as usize].regen_shields = (turn, 1);
}

fn plus(g: &mut Game, id: ObjId, n: i32) {
    g.objects[id.0 as usize].counters += n;
}

// ---- the lane's rules, on the cards that show them ----

#[test]
fn only_this_lanes_cards_use_its_effects_and_flags() {
    // Every other card's definition is untouched: none can reach the new code.
    let mut names: Vec<&str> = bolt_cards::scripts::W4_C_MASS_SCRIPTED.to_vec();
    // Lane ready5's cards built on this lane.
    names.extend([
        "Chaos Maw",
        "Mu Yanling",
        "Retract",
        "Temporary Lockdown",
        "Echoing Truth",
        "Rough // Tumble",
        "Glistening Deluge",       // w5_mn
        "Aethersquall Ancient",    // w5_pd
        "Godo, Bandit Warlord",    // w5_pd
        "Vault 75: Middle School", // w5_pd
        "Sever the Bloodline",     // w5_pe
        "Oros, the Avenger",       // w5_pc
        "Crater Hellion",          // w5_pc
        "Engineered Explosives",   // w5_meta6
        "Gemstone Mine",           // w5_meta6
        "Mass Calcify",            // w5_np
        "Crippling Fear",
        "Knights' Charge",
        "Thundermaw Hellkite",
        "Angel of Glory's Rise",
        // Push 5 card lanes that borrow this lane's pieces.
        "Inundate",
        "Ruinous Rampage",
        "Brilliant Restoration",
        "Brotherhood's End",
        "Kederekt Leviathan",
        "Boil",
        "Displacement Wave",
        "Filter Out",
        "Meltdown",
        "Copperhorn Scout",
        "Festergloom",
        "Slash the Ranks",
        "Vicious Rivalry",
        "Solar Blaze",
        "Triumphant Reckoning",
        "Bloodline Culling",
        "Deluge",
        "Elvish Dreadlord",
        "Lita, Mechanical Engineer",
        "Spirit Water Revival", // w5_cost2: no maximum hand size
    ]);
    for d in set("CMD").unwrap().defs.iter() {
        let text = format!("{d:?}");
        let uses = text.contains("LaneW4cMass")
            || text.contains("w4c_mass_fresh_kind_counters: true")
            || text.contains("w4c_mass_remove_x_kind_counters: true");
        assert_eq!(uses, names.contains(&d.name.as_str()), "{}", d.name);
    }
}

#[test]
fn earlier_mass_cards_play_as_before() {
    let mut g = table4();
    let bears = put(&mut g, 2, "Grizzly Bears");
    let taken = stolen(&mut g, 1, 3, "Serra Angel");
    let toski = put(&mut g, 0, "Toski, Bearer of Secrets");
    let mut twin = g.clone();
    for (g, name) in [(&mut g, "Damnation"), (&mut twin, "Day of Judgment")] {
        cast(g, name);
        all_in(g, &[bears, taken], Zone::Graveyard);
        all_in(g, &[toski], Zone::Battlefield);
        assert!(g.players[1].graveyard.contains(&taken), "its owner's graveyard");
        assert!(
            g.w4cmass.asked.is_none() && g.w4cmass.tucked.is_empty() && g.w4cmass.attack_watch.is_empty()
        );
    }
}

#[test]
fn creatures_destroyed_together_all_see_each_other_die() {
    // Two Blood Artists and a Bears, in every battlefield order: each Artist sees all three.
    let names = ["Blood Artist", "Blood Artist", "Grizzly Bears"];
    for order in [[0, 1, 2], [2, 1, 0], [1, 2, 0]] {
        let mut g = table4();
        for k in order {
            put(&mut g, k + 1, names[k]);
        }
        let c = hand(&mut g, 0, "Iridian Maelstrom");
        go(&mut g, Action::Cast(c), pick(vec![Target::Player(0)]));
        assert_eq!(life(&g), [34, 43, 43, 40], "{order:?}");
    }
    // "Whenever a nontoken creature you control dies": itself too, and nobody else's.
    for reaper_first in [true, false] {
        let mut g = table4();
        if reaper_first {
            put(&mut g, 2, "Midnight Reaper");
        }
        put(&mut g, 2, "Grizzly Bears");
        put(&mut g, 2, "Serra Angel");
        put(&mut g, 1, "Grizzly Bears");
        if !reaper_first {
            put(&mut g, 2, "Midnight Reaper");
        }
        let n = hand_len(&g, 2);
        cast(&mut g, "Iridian Maelstrom");
        assert_eq!((hand_len(&g, 2) - n, g.players[2].life), (3, 37));
    }
}

#[test]
fn a_one_or_more_trigger_sees_the_whole_batch_once() {
    for first_in in [true, false] {
        let mut g = table4();
        if first_in {
            put(&mut g, 3, "Morbid Opportunist");
        }
        put(&mut g, 1, "Grizzly Bears");
        put(&mut g, 2, "Grizzly Bears");
        if !first_in {
            put(&mut g, 3, "Morbid Opportunist");
        }
        let n = hand_len(&g, 3);
        cast(&mut g, "Iridian Maelstrom");
        assert_eq!(hand_len(&g, 3) - n, 1, "once, for all of them");
    }
}

#[test]
fn a_trigger_suppressor_doubler_or_exiler_leaving_too_still_applies() {
    // Hushbringer: creatures dying don't cause abilities to trigger, even as it dies with them.
    let mut g = table4();
    put(&mut g, 1, "Hushbringer");
    put(&mut g, 2, "Blood Artist");
    put(&mut g, 3, "Grizzly Bears");
    cast(&mut g, "Iridian Maelstrom");
    assert_eq!(life(&g), [40; 4]);
    // Teysa Karlov: every trigger a creature dying causes happens twice, as she dies with them.
    let mut g = table4();
    put(&mut g, 1, "Teysa Karlov");
    put(&mut g, 1, "Blood Artist");
    put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Iridian Maelstrom");
    go(&mut g, Action::Cast(c), pick(vec![Target::Player(0)]));
    assert_eq!(life(&g), [34, 46, 40, 40]);
    // Dauthi Voidwalker exiles its controller's opponents' cards that die with it, not its owner's.
    let mut g = table4();
    let walker = put(&mut g, 2, "Dauthi Voidwalker");
    let theirs = put(&mut g, 3, "Grizzly Bears");
    let own = put(&mut g, 2, "Grizzly Bears");
    cast(&mut g, "Iridian Maelstrom");
    all_in(&g, &[walker, own], Zone::Graveyard);
    all_in(&g, &[theirs], Zone::Exile);
}

#[test]
fn destroying_everything_respects_what_saves_a_permanent() {
    let mut g = table4();
    let toski = put(&mut g, 1, "Toski, Bearer of Secrets");
    let shielded = put(&mut g, 2, "Grizzly Bears");
    shield(&mut g, shielded);
    let regrows = put(&mut g, 3, "Grizzly Bears");
    regeneration(&mut g, regrows);
    let plain = put(&mut g, 3, "Grizzly Bears");
    let artist = put(&mut g, 0, "Blood Artist");
    let c = hand(&mut g, 0, "Iridian Maelstrom");
    go(&mut g, Action::Cast(c), pick(vec![Target::Player(1)]));
    all_in(&g, &[toski, shielded, regrows], Zone::Battlefield);
    all_in(&g, &[plain, artist], Zone::Graveyard);
    assert_eq!(g.obj(shielded).shield_counters, 0, "the counter went instead");
    assert!(g.obj(regrows).tapped, "regenerated: tapped");
    assert_eq!(life(&g), [42, 38, 40, 40], "only the two really destroyed died");
}

#[test]
fn a_phased_out_creature_is_not_affected() {
    let mut g = table4();
    let away = put(&mut g, 0, "Grizzly Bears");
    let here = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Clever Concealment");
    let mut done = false;
    go(&mut g, Action::Cast(c), |g| {
        let l = g.legal_actions();
        let it = Action::Target(Target::Object(away));
        if !done && l.contains(&it) {
            done = true;
            return it;
        }
        [Action::No, Action::PassPriority]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert!(g.phased_out_now(away) && !g.phased_out_now(here));
    cast(&mut g, "Whelming Wave");
    all_in(&g, &[here], Zone::Hand);
    assert!(g.phased_out_now(away), "treated as though it doesn't exist");
}

#[test]
fn cards_that_enter_together_see_each_other_enter() {
    // Soul Warden and Essence Warden each see three others enter, in every graveyard order.
    for reversed in [false, true] {
        let mut names = ["Soul Warden", "Grizzly Bears", "Essence Warden", "Serra Angel"];
        if reversed {
            names.reverse();
        }
        let mut g = table4();
        let cards: Vec<ObjId> = names.iter().map(|n| graveyard(&mut g, 0, n)).collect();
        cast(&mut g, "Return to the Light Realms");
        all_in(&g, &cards, Zone::Battlefield);
        assert_eq!(life(&g), [46, 40, 40, 40]);
    }
    // Welcoming Vampire: one or more small creatures, once.
    let mut g = table4();
    for n in ["Grizzly Bears", "Welcoming Vampire", "Llanowar Elves"] {
        graveyard(&mut g, 0, n);
    }
    let c = hand(&mut g, 0, "Return to the Light Realms");
    let n = hand_len(&g, 0);
    go(&mut g, Action::Cast(c), first);
    assert_eq!(hand_len(&g, 0), n, "the spell for one card");
}

// ---- the lane's list ----

#[test]
fn fell_the_mighty_compares_current_power_and_returns_cards_to_their_owners_graveyards() {
    let mut g = table4();
    let serra = put(&mut g, 1, "Serra Angel");
    let own = put(&mut g, 0, "Colossal Dreadmaw");
    let taken = stolen(&mut g, 1, 2, "Colossal Dreadmaw");
    let small = put(&mut g, 2, "Grizzly Bears");
    let grown = put(&mut g, 3, "Grizzly Bears");
    plus(&mut g, grown, 3);
    let equal = put(&mut g, 3, "Serra Angel");
    let colossus = put(&mut g, 3, "Darksteel Colossus");
    let c = hand(&mut g, 0, "Fell the Mighty");
    go(&mut g, Action::Cast(c), pick(t(serra)));
    all_in(&g, &[own, taken, grown], Zone::Graveyard);
    all_in(&g, &[serra, small, equal, colossus], Zone::Battlefield);
    assert!(g.players[1].graveyard.contains(&taken));
}

#[test]
fn fell_the_mighty_does_nothing_if_its_target_is_gone() {
    let mut g = table4();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let big = put(&mut g, 2, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Fell the Mighty");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(bears)));
    let m = hand(&mut g, 0, "Murder");
    go(&mut g, Action::Cast(m), pick(t(bears)));
    all_in(&g, &[bears, c], Zone::Graveyard);
    all_in(&g, &[big], Zone::Battlefield);
}

#[test]
fn mandate_of_abaddon_destroys_everything_smaller_than_your_creature() {
    let mut g = table4();
    let serra = put(&mut g, 0, "Serra Angel");
    let own = put(&mut g, 0, "Grizzly Bears");
    let small = put(&mut g, 2, "Grizzly Bears");
    let equal = put(&mut g, 2, "Serra Angel");
    let shrunk = put(&mut g, 3, "Serra Angel");
    plus(&mut g, shrunk, -1);
    let c = hand(&mut g, 0, "Mandate of Abaddon");
    act(&mut g, Action::Cast(c));
    let mut offered = object_targets(&g);
    offered.sort();
    let mut mine = vec![serra, own];
    mine.sort();
    assert_eq!(offered, mine, "a creature you control");
    act(&mut g, Action::Target(Target::Object(serra)));
    settle(&mut g);
    all_in(&g, &[own, small, shrunk], Zone::Graveyard);
    all_in(&g, &[serra, equal], Zone::Battlefield);
}

#[test]
fn whelming_wave_returns_all_but_sea_creatures_to_their_owners() {
    let mut g = table4();
    let kraken = put(&mut g, 1, "Kraken Hatchling");
    let leviathan = put(&mut g, 3, "Stormtide Leviathan");
    let taken = stolen(&mut g, 3, 2, "Grizzly Bears");
    let own = put(&mut g, 0, "Serra Angel");
    let ring = put(&mut g, 1, "Sol Ring");
    cast(&mut g, "Whelming Wave");
    all_in(&g, &[kraken, leviathan, ring], Zone::Battlefield);
    all_in(&g, &[taken, own], Zone::Hand);
    assert!(g.players[3].hand.contains(&taken) && g.players[0].hand.contains(&own));
}

#[test]
fn wake_the_past_returns_your_artifacts_together_with_haste() {
    let mut g = table4();
    let solemn = graveyard(&mut g, 0, "Solemn Simulacrum");
    let twice = graveyard(&mut g, 0, "Panharmonicon");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 2, "Sol Ring");
    let lands = g.permanents(0).filter(|&x| g.types_of(x).land).count();
    let c = hand(&mut g, 0, "Wake the Past");
    // Fetch a basic each time Solemn asks.
    go(&mut g, Action::Cast(c), |g| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Pick(_)))
            .unwrap_or_else(|| yes_or_first(g))
    });
    all_in(&g, &[solemn, twice], Zone::Battlefield);
    all_in(&g, &[bears, theirs], Zone::Graveyard);
    let now = g.permanents(0).filter(|&x| g.types_of(x).land).count();
    assert_eq!(
        now,
        lands + 2,
        "Panharmonicon entered with it, so it triggers twice"
    );
    assert!(g.keywords(solemn).has(Keywords::HASTE) && g.keywords(twice).has(Keywords::HASTE));
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(solemn).has(Keywords::HASTE), "until end of turn");
}

#[test]
fn dauntless_dismantler_destroys_artifacts_with_mana_value_x() {
    let mut g = table4();
    let d = put(&mut g, 0, "Dauntless Dismantler");
    let stone = put(&mut g, 1, "Mind Stone");
    let far = stolen(&mut g, 1, 2, "Mind Stone");
    let ring = put(&mut g, 3, "Sol Ring");
    let walker = put(&mut g, 3, "Walking Ballista");
    plus(&mut g, walker, 2);
    let bears = put(&mut g, 3, "Grizzly Bears");
    let mut zero = g.clone();
    activate_x(&mut g, d, 0, 2);
    all_in(&g, &[d, stone, far], Zone::Graveyard);
    all_in(&g, &[ring, walker, bears], Zone::Battlefield);
    // X is 0 on the battlefield: a Ballista with counters still has mana value 0.
    activate_x(&mut zero, d, 0, 0);
    all_in(&zero, &[d, walker], Zone::Graveyard);
    all_in(&zero, &[stone, far, ring, bears], Zone::Battlefield);
}

#[test]
fn dauntless_dismantler_taps_opponents_entering_artifacts() {
    let mut g = table4();
    put(&mut g, 0, "Dauntless Dismantler");
    let own = hand(&mut g, 0, "Mind Stone");
    go(&mut g, Action::Cast(own), first);
    assert!(!g.obj(own).tapped);
    turn_of(&mut g, 5, 2);
    let theirs = hand(&mut g, 2, "Mind Stone");
    go(&mut g, Action::Cast(theirs), first);
    assert!(g.obj(theirs).tapped);
}

#[test]
fn summon_leviathan_bounces_then_draws_for_every_sea_creature_that_attacks() {
    let mut g = table4();
    let kraken = put(&mut g, 0, "Kraken Hatchling");
    let looter = put(&mut g, 2, "Merfolk Looter");
    let taken = stolen(&mut g, 3, 2, "Grizzly Bears");
    let own = put(&mut g, 0, "Serra Angel");
    let levi = cast(&mut g, "Summon: Leviathan");
    all_in(&g, &[levi, kraken, looter], Zone::Battlefield);
    all_in(&g, &[taken, own], Zone::Hand);
    assert_eq!(pt(&g, levi), (6, 6));
    turn_of(&mut g, 7, 0); // chapter II
    let bears = put(&mut g, 0, "Grizzly Bears");
    let n = hand_len(&g, 0);
    declare(&mut g, &[(levi, 2), (kraken, 1), (bears, 3)]);
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 2, "a Leviathan and a Kraken, not the Bears");
    // "Until end of turn": an opponent's Merfolk attacking next turn draws nothing.
    turn_of(&mut g, 9, 2);
    let n = hand_len(&g, 0);
    declare(&mut g, &[(looter, 0)]);
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn desynchronization_leaves_lands_and_historic_permanents() {
    let mut g = table4();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let anthem = stolen(&mut g, 3, 2, "Glorious Anthem");
    let ring = put(&mut g, 1, "Sol Ring");
    let konrad = put(&mut g, 2, "Syr Konrad, the Grim");
    let saga = put(&mut g, 3, "Summon: Leviathan");
    let garruk = walker(&mut g, 3, "Garruk Wildspeaker"); // legendary
    let lands = g.permanents(1).filter(|&x| g.types_of(x).land).count();
    cast(&mut g, "Desynchronization");
    all_in(&g, &[bears, anthem], Zone::Hand);
    assert!(g.players[3].hand.contains(&anthem));
    all_in(&g, &[ring, konrad, saga, garruk], Zone::Battlefield);
    assert_eq!(
        g.permanents(1).filter(|&x| g.types_of(x).land).count(),
        lands,
        "lands stay"
    );
}

#[test]
fn silklash_spider_hits_every_flier() {
    let mut g = table4();
    let spider = put(&mut g, 0, "Silklash Spider");
    let own = put(&mut g, 0, "Suntail Hawk");
    let serra = put(&mut g, 2, "Serra Angel");
    let dragon = put(&mut g, 3, "Shivan Dragon");
    let bears = put(&mut g, 1, "Grizzly Bears");
    activate_x(&mut g, spider, 0, 4);
    all_in(&g, &[own, serra], Zone::Graveyard);
    all_in(&g, &[dragon, bears, spider], Zone::Battlefield);
    assert_eq!((g.obj(dragon).damage, g.obj(spider).damage), (4, 0));
}

#[test]
fn grimoire_of_the_dead_takes_every_graveyards_creatures_as_black_zombies() {
    let mut g = table4();
    let book = put(&mut g, 0, "Grimoire of the Dead");
    let n = hand_len(&g, 0);
    // The first ability: discard a card, a study counter.
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, 0) | Action::ActivateWith(x, 0, _) if *x == book))
        .expect("the first ability");
    go(&mut g, a, first);
    assert_eq!((hand_len(&g, 0), g.players[0].graveyard.len()), (n - 1, 1));
    assert_eq!(g.obj(book).kind_counters, 1);
    g.objects[book.0 as usize].kind_counters = 2;
    g.objects[book.0 as usize].tapped = false;
    assert!(!can(&g, Action::Activate(book, 1)), "it takes three");
    g.objects[book.0 as usize].kind_counters = 4;
    let own = graveyard(&mut g, 0, "Serra Angel");
    let near = graveyard(&mut g, 1, "Soul Warden");
    let far = graveyard(&mut g, 2, "Grizzly Bears");
    let last = graveyard(&mut g, 3, "Spirited Companion"); // draws a card
    let ring = graveyard(&mut g, 2, "Sol Ring");
    let n = hand_len(&g, 0);
    go(&mut g, Action::Activate(book, 1), first);
    all_in(&g, &[own, near, far, last], Zone::Battlefield);
    all_in(&g, &[book, ring], Zone::Graveyard);
    for x in [own, near, far, last] {
        assert_eq!(g.obj(x).controller, 0);
        assert!(g.has_subtype(x, "Zombie") && g.colors_of(x)[2]);
    }
    assert!(g.has_subtype(own, "Angel") && g.colors_of(own)[0], "in addition");
    assert_eq!(g.players[0].life, 43, "Soul Warden saw the other three enter");
    assert_eq!(hand_len(&g, 0), n + 1, "the triggers are yours");
    // For good, but only while it's the same permanent.
    turn_of(&mut g, 7, 0);
    assert!(g.has_subtype(far, "Zombie"));
    cast(&mut g, "Whelming Wave");
    assert!(g.players[2].hand.contains(&far));
    assert!(!g.has_subtype(far, "Zombie") && !g.colors_of(far)[2]);
    // It comes back with no study counters.
    assert_eq!(g.obj(book).kind_counters, 1);
    cast(&mut g, "Wake the Past");
    all_in(&g, &[book], Zone::Battlefield);
    assert_eq!(g.obj(book).kind_counters, 0);
}

#[test]
fn perilous_vault_exiles_all_nonland_permanents() {
    let mut g = table4();
    let vault = put(&mut g, 0, "Perilous Vault");
    let toski = put(&mut g, 1, "Toski, Bearer of Secrets");
    let anthem = stolen(&mut g, 1, 2, "Glorious Anthem");
    let jace = walker(&mut g, 3, "Jace Beleren");
    let artist = put(&mut g, 0, "Blood Artist");
    let lands: usize = (0..4).map(|p| g.permanents(p).count()).sum::<usize>() - 5;
    go(&mut g, Action::Activate(vault, 0), first);
    all_in(&g, &[vault, toski, anthem, jace, artist], Zone::Exile);
    assert_eq!((0..4).map(|p| g.permanents(p).count()).sum::<usize>(), lands);
    assert_eq!(life(&g), [40; 4], "exiled, not dead");
}

#[test]
fn eyeblight_massacre_shrinks_the_non_elves_there_now() {
    let mut g = table4();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let serra = put(&mut g, 2, "Serra Angel");
    let elf = put(&mut g, 3, "Llanowar Elves");
    cast(&mut g, "Eyeblight Massacre");
    all_in(&g, &[bears], Zone::Graveyard);
    let late = put(&mut g, 1, "Grizzly Bears");
    assert_eq!(
        (pt(&g, serra), pt(&g, elf), pt(&g, late)),
        ((2, 2), (1, 1), (2, 2))
    );
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, serra), (4, 4));
}

#[test]
fn let_the_galaxy_burn_counts_x_for_cascade_and_spares_new_creatures() {
    let mut g = table4();
    let dreadmaw = top(&mut g, 0, "Colossal Dreadmaw"); // mana value 6: less than 1 + 6
    let bears = put(&mut g, 2, "Grizzly Bears");
    let serra = put(&mut g, 3, "Serra Angel");
    let c = hand(&mut g, 0, "Let the Galaxy Burn");
    act(&mut g, Action::CastX(c, 1));
    advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(0)));
    assert!(can(&g, Action::Cast(dreadmaw)), "{:?}", g.legal_actions());
    act(&mut g, Action::Cast(dreadmaw));
    settle(&mut g);
    all_in(&g, &[dreadmaw, serra], Zone::Battlefield);
    all_in(&g, &[bears, c], Zone::Graveyard);
    assert_eq!((g.obj(dreadmaw).damage, g.obj(serra).damage), (0, 3));
    // With X = 0 its mana value is 6, so the same card isn't less.
    let mut g = table4();
    let dreadmaw = top(&mut g, 0, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Let the Galaxy Burn");
    act(&mut g, Action::CastX(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(dreadmaw).zone, Zone::Library);
}

#[test]
fn hourglass_of_the_lost_returns_cards_with_the_mana_value_removed() {
    let mut g = table4();
    let glass = put(&mut g, 0, "Hourglass of the Lost");
    g.objects[glass.0 as usize].kind_counters = 3;
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let warden = graveyard(&mut g, 0, "Soul Warden");
    let stone = graveyard(&mut g, 0, "Mind Stone");
    let serra = graveyard(&mut g, 0, "Serra Angel");
    let murder = graveyard(&mut g, 0, "Counterspell");
    let theirs = graveyard(&mut g, 2, "Grizzly Bears");
    let xs: Vec<u8> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::ActivateX { id, x, .. } if id == glass => Some(x),
            _ => None,
        })
        .collect();
    assert_eq!(xs, [0, 1, 2, 3], "up to the counters it has");
    activate_x(&mut g, glass, 1, 2);
    all_in(&g, &[bears, stone], Zone::Battlefield);
    all_in(&g, &[warden, serra, murder, theirs], Zone::Graveyard);
    all_in(&g, &[glass], Zone::Exile);
    assert_eq!(g.obj(glass).kind_counters, 1, "two removed");
}

#[test]
fn hourglass_of_the_lost_taps_for_white_and_works_only_as_a_sorcery() {
    let mut g = table4();
    let glass = put(&mut g, 0, "Hourglass of the Lost");
    let off = |g: &Game| {
        !g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::ActivateX { id, .. } if *id == glass))
    };
    assert!(!off(&g));
    act(&mut g, Action::Activate(glass, 0));
    assert!(g.items.is_empty(), "a mana ability doesn't use the stack");
    assert_eq!(g.pending, Pending::Priority(0));
    assert_eq!(g.obj(glass).kind_counters, 1);
    assert!(g.obj(glass).tapped);
    assert_eq!(g.players[0].pool.len(), 1, "one white mana");
    assert!(g.players[0].pool[0].colors[0]);
    g.objects[glass.0 as usize].tapped = false;
    advance(&mut g, |g| {
        g.step == Step::Upkeep && g.active == 1 && g.pending == Pending::Priority(0)
    });
    assert!(off(&g), "only as a sorcery");
}

#[test]
fn hourglass_of_the_lost_asks_where_an_aura_goes() {
    let mut g = table4();
    let glass = put(&mut g, 0, "Hourglass of the Lost");
    g.objects[glass.0 as usize].kind_counters = 2;
    let pacifism = graveyard(&mut g, 0, "Pacifism");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let near = put(&mut g, 1, "Serra Angel");
    let far = put(&mut g, 2, "Serra Angel");
    act(
        &mut g,
        Action::ActivateX {
            id: glass,
            n: 1,
            victim: None,
            x: 2,
        },
    );
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(g.pending, Pending::Decide(0));
    assert!(can(&g, Action::Pick(near)) && can(&g, Action::Pick(far)));
    assert!(!can(&g, Action::Pick(bears)), "not one entering with it");
    act(&mut g, Action::Pick(far));
    settle(&mut g);
    all_in(&g, &[pacifism, bears], Zone::Battlefield);
    assert_eq!(g.obj(pacifism).attached_to.map(|a| a.0), Some(far));
}

#[test]
fn calamity_of_the_titans_exiles_below_the_revealed_mana_value() {
    let mut g = table4();
    put(&mut g, 0, "Sol Ring");
    let c = hand(&mut g, 0, "Calamity of the Titans");
    let shown = hand(&mut g, 0, "Solemn Simulacrum"); // mana value 4
    let bears = stolen(&mut g, 1, 2, "Grizzly Bears");
    let jace = walker(&mut g, 2, "Jace Beleren");
    let own = put(&mut g, 0, "Grizzly Bears");
    let equal = put(&mut g, 3, "Solemn Simulacrum");
    let serra = put(&mut g, 3, "Serra Angel");
    let anthem = put(&mut g, 3, "Glorious Anthem");
    go(&mut g, Action::CastWith(c, shown), first);
    all_in(&g, &[bears, jace, own], Zone::Exile);
    all_in(&g, &[equal, serra, anthem], Zone::Battlefield);
    all_in(&g, &[shown], Zone::Hand);
}

#[test]
fn monstrosity_of_the_lake_freezes_opponents_creatures_if_you_pay() {
    let mut g = table4();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let near = put(&mut g, 1, "Grizzly Bears");
    let far = stolen(&mut g, 0, 2, "Serra Angel");
    let tapped = put(&mut g, 3, "Grizzly Bears");
    g.objects[tapped.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Monstrosity of the Lake");
    let mut no = g.clone();
    go(&mut g, Action::Cast(c), yes_or_first);
    for x in [near, far, tapped] {
        assert!(g.obj(x).tapped);
        assert_eq!(g.obj(x).stun, 1);
    }
    assert!(!g.obj(mine).tapped && g.obj(mine).stun == 0);
    go(&mut no, Action::Cast(c), no_or_first);
    assert!(!no.obj(near).tapped && no.obj(near).stun == 0);
}

#[test]
fn monstrosity_of_the_lake_islandcycles() {
    let mut g = table4();
    let island = top(&mut g, 0, "Island");
    let c = hand(&mut g, 0, "Monstrosity of the Lake");
    go(&mut g, Action::Activate(c, 0), |g| {
        let it = Action::Pick(island);
        if g.legal_actions().contains(&it) {
            it
        } else {
            first(g)
        }
    });
    all_in(&g, &[c], Zone::Graveyard);
    all_in(&g, &[island], Zone::Hand);
}

#[test]
fn too_greedily_too_deep_hits_every_other_creature() {
    let mut g = table4();
    let serra = graveyard(&mut g, 2, "Serra Angel");
    let own = put(&mut g, 0, "Grizzly Bears");
    let bears = put(&mut g, 3, "Grizzly Bears");
    let big = put(&mut g, 1, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Too Greedily, Too Deep");
    go(&mut g, Action::Cast(c), pick(t(serra)));
    assert_eq!(
        (g.obj(serra).zone, g.obj(serra).controller),
        (Zone::Battlefield, 0)
    );
    all_in(&g, &[own, bears], Zone::Graveyard);
    assert_eq!((g.obj(big).damage, g.obj(serra).damage), (4, 0));
}

#[test]
fn praetors_counsel_returns_your_graveyard_and_lifts_the_hand_limit() {
    let mut g = table4();
    let mut cards = vec![
        graveyard(&mut g, 0, "Grizzly Bears"),
        graveyard(&mut g, 0, "Forest"),
    ];
    for _ in 0..8 {
        cards.push(graveyard(&mut g, 0, "Murder"));
    }
    let theirs = graveyard(&mut g, 1, "Murder");
    let c = cast(&mut g, "Praetor's Counsel");
    all_in(&g, &cards, Zone::Hand);
    all_in(&g, &[theirs], Zone::Graveyard);
    all_in(&g, &[c], Zone::Exile);
    let n = hand_len(&g, 0);
    assert!(n >= 10);
    turn_of(&mut g, 4, 1);
    assert_eq!(hand_len(&g, 0), n, "no maximum hand size");
}

// ---- added to the list ----

#[test]
fn banishment_takes_every_opponents_copies_until_it_leaves() {
    let mut g = table4();
    let target = put(&mut g, 1, "Grizzly Bears");
    let far = put(&mut g, 2, "Grizzly Bears");
    let taken = stolen(&mut g, 0, 3, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 2, "Serra Angel");
    let c = hand(&mut g, 0, "Banishment");
    go(&mut g, Action::Cast(c), pick(t(target)));
    all_in(&g, &[target, far, taken], Zone::Exile);
    all_in(&g, &[mine, other, c], Zone::Battlefield);
    let d = hand(&mut g, 0, "Disenchant");
    go(&mut g, Action::Cast(d), pick(t(c)));
    all_in(&g, &[target, far, taken], Zone::Battlefield);
    for (x, p) in [(target, 1), (far, 2), (taken, 0)] {
        assert_eq!(g.obj(x).controller, p, "under its owner's control");
    }
}

#[test]
fn magmaquake_hits_ground_creatures_and_planeswalkers() {
    let mut g = table4();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let serra = put(&mut g, 2, "Serra Angel");
    let garruk = walker(&mut g, 3, "Garruk Wildspeaker");
    cast_x(&mut g, "Magmaquake", 2);
    all_in(&g, &[bears], Zone::Graveyard);
    all_in(&g, &[serra, garruk], Zone::Battlefield);
    assert_eq!((g.obj(serra).damage, g.obj(garruk).loyalty), (0, 1));
    assert_eq!(life(&g), [40; 4]);
}

#[test]
fn extinction_event_asks_its_controller_for_odd_or_even_as_it_resolves() {
    for (mode, odd) in [(0, false), (1, true)] {
        let mut g = table4();
        let two = put(&mut g, 1, "Grizzly Bears");
        let one = stolen(&mut g, 3, 2, "Llanowar Elves");
        let zero = put(&mut g, 3, "Memnite");
        let ballista = put(&mut g, 2, "Walking Ballista"); // X is 0
        plus(&mut g, ballista, 3);
        let ring = put(&mut g, 0, "Sol Ring");
        // A creature with its back face up keeps the front's mana value, 2.
        let howler = put(&mut g, 1, "Duskwatch Recruiter // Krallenhorde Howler");
        g.objects[howler.0 as usize].transformed = true;
        let c = hand(&mut g, 0, "Extinction Event");
        act(&mut g, Action::Cast(c));
        advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
        assert_eq!(g.pending, Pending::Decide(0));
        assert_eq!(g.legal_actions(), [Action::Mode(0), Action::Mode(1)]);
        act(&mut g, Action::Mode(mode));
        settle(&mut g);
        let evens = [two, zero, ballista, howler];
        let (gone, stay): (&[ObjId], &[ObjId]) = if odd { (&[one], &evens) } else { (&evens, &[one]) };
        all_in(&g, gone, Zone::Exile);
        all_in(&g, stay, Zone::Battlefield);
        all_in(&g, &[ring], Zone::Battlefield);
    }
}

#[test]
fn delete_hits_nonartifact_creatures_and_each_player() {
    let mut g = table4();
    let bears = put(&mut g, 2, "Grizzly Bears");
    let solemn = put(&mut g, 3, "Solemn Simulacrum");
    let garruk = walker(&mut g, 3, "Garruk Wildspeaker");
    cast_x(&mut g, "Delete", 2);
    all_in(&g, &[bears], Zone::Graveyard);
    all_in(&g, &[solemn, garruk], Zone::Battlefield);
    assert_eq!(life(&g), [38; 4]);
}

// ---- others ----

#[test]
fn raise_the_palisade_asks_for_a_type_and_returns_the_rest() {
    let mut g = table4();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let taken = stolen(&mut g, 3, 2, "Llanowar Elves");
    let serra = put(&mut g, 0, "Serra Angel");
    let c = hand(&mut g, 0, "Raise the Palisade");
    act(&mut g, Action::Cast(c));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    let Some(Decision::ChooseCreatureType { options, .. }) = g.decision.clone() else {
        panic!("{:?}", g.decision);
    };
    assert_eq!(options, ["Angel", "Bear", "Druid", "Elf", ""]);
    assert_eq!(g.legal_actions().len(), options.len());
    let mut none = g.clone();
    act(&mut g, Action::Mode(3));
    settle(&mut g);
    all_in(&g, &[taken], Zone::Battlefield);
    all_in(&g, &[bears, serra], Zone::Hand);
    act(&mut none, Action::Mode(4));
    settle(&mut none);
    all_in(&none, &[taken, bears, serra], Zone::Hand);
    assert!(none.players[3].hand.contains(&taken));
}

#[test]
fn insurrection_takes_every_creature_for_the_turn() {
    let mut g = table4();
    let near = put(&mut g, 1, "Grizzly Bears");
    let far = stolen(&mut g, 3, 2, "Serra Angel");
    let own = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 1, "Sol Ring");
    for x in [near, far, own] {
        g.objects[x.0 as usize].tapped = true;
    }
    cast(&mut g, "Insurrection");
    for x in [near, far, own] {
        assert_eq!(g.obj(x).controller, 0);
        assert!(!g.obj(x).tapped && g.keywords(x).has(Keywords::HASTE));
    }
    assert_eq!(g.obj(ring).controller, 1);
    declare(&mut g, &[(near, 1), (far, 3)]);
    turn_of(&mut g, 4, 1);
    assert_eq!((g.obj(near).controller, g.obj(far).controller), (1, 2));
}

#[test]
fn mob_rule_takes_the_big_or_the_small() {
    for mode in [0, 1] {
        let mut g = table4();
        let small = put(&mut g, 1, "Grizzly Bears");
        let big = put(&mut g, 2, "Serra Angel");
        g.objects[big.0 as usize].tapped = true;
        g.objects[small.0 as usize].tapped = true;
        let c = hand(&mut g, 0, "Mob Rule");
        go(&mut g, Action::CastModal(c, mode), first);
        let (mine, not, p) = if mode == 0 {
            (big, small, 1)
        } else {
            (small, big, 2)
        };
        assert_eq!((g.obj(mine).controller, g.obj(not).controller), (0, p));
        assert!(!g.obj(mine).tapped && g.obj(not).tapped);
        assert!(g.keywords(mine).has(Keywords::HASTE) && !g.keywords(not).has(Keywords::HASTE));
    }
}

#[test]
fn zombie_apocalypse_returns_your_zombies_tapped_and_destroys_humans() {
    let mut g = table4();
    let ghoul = graveyard(&mut g, 0, "Hungry Ghoul");
    let feeder = graveyard(&mut g, 0, "Carrion Feeder");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 2, "Carrion Feeder");
    let human = stolen(&mut g, 1, 3, "Avacyn's Pilgrim");
    let own = put(&mut g, 0, "Avacyn's Pilgrim");
    let serra = put(&mut g, 2, "Serra Angel");
    cast(&mut g, "Zombie Apocalypse");
    all_in(&g, &[ghoul, feeder, serra], Zone::Battlefield);
    assert!(g.obj(ghoul).tapped && g.obj(feeder).tapped);
    all_in(&g, &[bears, theirs, human, own], Zone::Graveyard);
}

#[test]
fn wave_of_reckoning_has_each_creature_hit_itself() {
    let mut g = table4();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let wall = put(&mut g, 2, "Kraken Hatchling");
    let lifelinker = put(&mut g, 3, "Vampire Nighthawk"); // 2/3, deathtouch and lifelink
    cast(&mut g, "Wave of Reckoning");
    all_in(&g, &[bears, lifelinker], Zone::Graveyard);
    all_in(&g, &[wall], Zone::Battlefield);
    assert_eq!(life(&g), [40, 40, 40, 42], "the creatures deal it, not the spell");
}

#[test]
fn wash_out_asks_for_a_color() {
    let mut g = table4();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let serra = stolen(&mut g, 3, 2, "Serra Angel");
    let anthem = put(&mut g, 2, "Glorious Anthem");
    let ring = put(&mut g, 0, "Sol Ring");
    let c = hand(&mut g, 0, "Wash Out");
    act(&mut g, Action::Cast(c));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(g.pending, Pending::Decide(0));
    assert_eq!(g.legal_actions(), (0..5).map(Action::Mode).collect::<Vec<_>>());
    act(&mut g, Action::Mode(0));
    settle(&mut g);
    all_in(&g, &[serra, anthem], Zone::Hand);
    assert!(g.players[3].hand.contains(&serra));
    all_in(&g, &[bears, ring], Zone::Battlefield);
    all_in(&g, &[c], Zone::Graveyard);
}

#[test]
fn terminus_lets_each_owner_order_their_own_creatures() {
    for last in [false, true] {
        let mut g = table4();
        let a = put(&mut g, 2, "Grizzly Bears");
        let b = stolen(&mut g, 2, 1, "Serra Angel");
        let alone = put(&mut g, 3, "Grizzly Bears");
        let (x, y) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Llanowar Elves"));
        let c = hand(&mut g, 0, "Terminus");
        act(&mut g, Action::Cast(c));
        let mut picked = Vec::new();
        run(&mut g, |g| {
            let Pending::Decide(p) = g.pending else {
                return first(g);
            };
            assert!(matches!(g.decision, Some(Decision::BottomOrder { .. })));
            let l = g.legal_actions();
            let a = if last { *l.last().unwrap() } else { l[0] };
            let Action::Pick(card) = a else { panic!("{a:?}") };
            picked.push((p, card));
            a
        });
        let seats: Vec<usize> = picked.iter().map(|e| e.0).collect();
        assert_eq!(seats, [0, 2], "in turn order; one card needs no order");
        all_in(&g, &[a, b, alone, x, y], Zone::Library);
        // The one picked first goes to the bottom first, so the other ends up below it.
        for ((p, card), both) in picked.into_iter().zip([[x, y], [a, b]]) {
            let other = if card == both[0] { both[1] } else { both[0] };
            assert_eq!(g.players[p].library[..2], [other, card], "seat {p}'s order");
        }
        assert_eq!(g.players[3].library[0], alone);
    }
}

#[test]
fn terminus_and_redress_fate_have_miracle() {
    for (name, n) in [("Terminus", 1), ("Redress Fate", 4)] {
        let mut g = game_with(2, 6);
        let bears = put(&mut g, 1, "Grizzly Bears");
        let ring = graveyard(&mut g, 0, "Sol Ring");
        let c = top(&mut g, 0, name);
        g.start_turn(5, 0);
        advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
        assert_eq!(g.decision, Some(Decision::LpNsMiracleReveal { card: c }));
        act(&mut g, Action::Yes);
        advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(0)));
        act(&mut g, Action::CastAlternative(c));
        let tapped = g.permanents(0).filter(|&x| g.obj(x).tapped).count();
        assert_eq!(tapped, n, "{name}");
        settle(&mut g);
        let (b, r) = if n == 1 {
            (Zone::Library, Zone::Graveyard)
        } else {
            (Zone::Battlefield, Zone::Battlefield)
        };
        assert_eq!(zones(&g, &[bears, ring]), [b, r], "{name}");
    }
}

#[test]
fn day_of_black_sun_strips_then_destroys() {
    let mut g = table4();
    let artist = put(&mut g, 1, "Blood Artist");
    let toski = put(&mut g, 2, "Toski, Bearer of Secrets");
    let bears = stolen(&mut g, 3, 2, "Grizzly Bears");
    let serra = put(&mut g, 3, "Serra Angel");
    let shielded = put(&mut g, 3, "Grizzly Bears");
    shield(&mut g, shielded);
    cast_x(&mut g, "Day of Black Sun", 4);
    all_in(&g, &[artist, toski, bears], Zone::Graveyard);
    all_in(&g, &[serra, shielded], Zone::Battlefield);
    assert_eq!(life(&g), [40; 4], "Blood Artist had no abilities as it died");
    assert!(g.keywords(serra).has(Keywords::FLYING), "mana value 5");
}

#[test]
fn beyond_the_quiet_exiles_creatures_and_spacecraft() {
    let mut g = table4();
    let toski = put(&mut g, 1, "Toski, Bearer of Secrets");
    let ship = stolen(&mut g, 1, 2, "Borg Scout Sphere");
    let ring = put(&mut g, 3, "Sol Ring");
    cast(&mut g, "Beyond the Quiet");
    all_in(&g, &[toski, ship], Zone::Exile);
    all_in(&g, &[ring], Zone::Battlefield);
}

#[test]
fn broadcast_takeover_borrows_opponents_artifacts() {
    let mut g = table4();
    let near = put(&mut g, 1, "Sol Ring");
    let far = stolen(&mut g, 0, 3, "Solemn Simulacrum");
    g.objects[far.0 as usize].tapped = true;
    let bears = put(&mut g, 2, "Grizzly Bears");
    cast(&mut g, "Broadcast Takeover");
    assert_eq!(
        [near, far, bears].map(|x| g.obj(x).controller),
        [0, 0, 2],
        "artifacts only"
    );
    assert!(!g.obj(far).tapped && g.keywords(far).has(Keywords::HASTE));
    turn_of(&mut g, 4, 1);
    assert_eq!([near, far].map(|x| g.obj(x).controller), [1, 3]);
}

#[test]
fn mutinous_massacre_destroys_one_half_and_takes_the_other() {
    let mut g = table4();
    let two = put(&mut g, 1, "Grizzly Bears");
    let one = put(&mut g, 2, "Llanowar Elves");
    let five = stolen(&mut g, 1, 3, "Serra Angel");
    let c = hand(&mut g, 0, "Mutinous Massacre");
    act(&mut g, Action::Cast(c));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(g.legal_actions(), [Action::Mode(0), Action::Mode(1)]);
    act(&mut g, Action::Mode(0)); // even
    settle(&mut g);
    all_in(&g, &[two], Zone::Graveyard);
    assert_eq!([one, five].map(|x| g.obj(x).controller), [0, 0]);
    turn_of(&mut g, 4, 1);
    assert_eq!([one, five].map(|x| g.obj(x).controller), [2, 3]);
}

/// Seat 0 casts `name` over a stolen and a far permanent of each kind; `gone` go to `to`.
#[track_caller]
fn sweeps(name: &str, gone: &[&str], stay: &[&str], to: Zone) {
    let mut g = table4();
    let mut place = |names: &[&str]| -> Vec<ObjId> {
        names
            .iter()
            .enumerate()
            .flat_map(|(i, n)| [put(&mut g, i % 4, n), stolen(&mut g, 1, 2, n)])
            .collect()
    };
    let (gone, stay) = (place(gone), place(stay));
    cast(&mut g, name);
    all_in(&g, &gone, to);
    all_in(&g, &stay, Zone::Battlefield);
    for &x in &gone {
        let o = g.obj(x).owner;
        let pile = if to == Zone::Graveyard {
            &g.players[o].graveyard
        } else {
            &g.exile
        };
        assert!(pile.contains(&x), "{name}: its owner's");
    }
}

#[test]
fn citywide_bust_destroys_toughness_4_or_greater() {
    sweeps(
        "Citywide Bust",
        &["Serra Angel", "Kraken Hatchling"],
        &["Grizzly Bears", "Vampire Nighthawk", "Sol Ring"],
        Zone::Graveyard,
    );
}

#[test]
fn whirlwind_destroys_fliers() {
    sweeps(
        "Whirlwind",
        &["Serra Angel", "Suntail Hawk"],
        &["Grizzly Bears", "Silklash Spider"],
        Zone::Graveyard,
    );
}

#[test]
fn extinguish_all_hope_spares_enchantment_creatures() {
    sweeps(
        "Extinguish All Hope",
        &["Grizzly Bears", "Solemn Simulacrum"],
        &["Spirited Companion", "Glorious Anthem"],
        Zone::Graveyard,
    );
}

#[test]
fn ravnica_at_war_exiles_multicolored_permanents() {
    sweeps(
        "Ravnica at War",
        &["Kiora's Follower", "Fusion Elemental"],
        &["Grizzly Bears", "Sol Ring", "Glorious Anthem"],
        Zone::Exile,
    );
}

#[test]
fn whipflare_burns_nonartifact_creatures() {
    sweeps(
        "Whipflare",
        &["Grizzly Bears", "Llanowar Elves"],
        &["Solemn Simulacrum", "Serra Angel"],
        Zone::Graveyard,
    );
}

#[test]
fn iridian_maelstrom_spares_five_colored_creatures() {
    sweeps(
        "Iridian Maelstrom",
        &["Grizzly Bears", "Solemn Simulacrum", "Kiora's Follower"],
        &["Fusion Elemental", "Sol Ring"],
        Zone::Graveyard,
    );
}

#[test]
fn ruination_destroys_nonbasic_lands() {
    sweeps(
        "Ruination",
        &["Yavimaya Coast", "Command Tower"],
        &["Island", "Sol Ring"],
        Zone::Graveyard,
    );
}

#[test]
fn famine_deals_3_to_each_creature_and_player() {
    let mut g = table4();
    let bears = put(&mut g, 2, "Grizzly Bears");
    let serra = put(&mut g, 3, "Serra Angel");
    cast(&mut g, "Famine");
    all_in(&g, &[bears], Zone::Graveyard);
    assert_eq!(g.obj(serra).damage, 3);
    assert_eq!(life(&g), [37; 4]);
}

#[test]
fn pest_control_destroys_mana_value_1_or_less_and_cycles() {
    let mut g = table4();
    let ring = put(&mut g, 1, "Sol Ring");
    let elf = stolen(&mut g, 3, 2, "Llanowar Elves");
    let growth = put(&mut g, 2, "Soul Warden");
    let ballista = put(&mut g, 3, "Walking Ballista");
    plus(&mut g, ballista, 4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lands = g.permanents(1).filter(|&x| g.types_of(x).land).count();
    let mut cycled = g.clone();
    cast(&mut g, "Pest Control");
    all_in(&g, &[ring, elf, growth, ballista], Zone::Graveyard);
    all_in(&g, &[bears], Zone::Battlefield);
    assert_eq!(
        g.permanents(1).filter(|&x| g.types_of(x).land).count(),
        lands,
        "nonland"
    );
    let c = hand(&mut cycled, 0, "Pest Control");
    let n = hand_len(&cycled, 0);
    go(&mut cycled, Action::Activate(c, 0), first);
    all_in(&cycled, &[c], Zone::Graveyard);
    assert_eq!(hand_len(&cycled, 0), n);
}

#[test]
fn subjugate_the_hobbits_takes_small_creatures_for_good() {
    let mut g = table4();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let elf = stolen(&mut g, 3, 2, "Llanowar Elves");
    let serra = put(&mut g, 3, "Serra Angel");
    let ring = put(&mut g, 3, "Sol Ring");
    cast(&mut g, "Subjugate the Hobbits");
    turn_of(&mut g, 5, 2);
    assert_eq!(
        [bears, elf, serra, ring].map(|x| g.obj(x).controller),
        [0, 0, 3, 3]
    );
}

#[test]
fn subjugate_the_hobbits_leaves_commanders() {
    let mut g = table4();
    let small = put(&mut g, 2, "Grizzly Bears");
    g.commanders[2] = Some(small);
    let bears = put(&mut g, 2, "Grizzly Bears");
    cast(&mut g, "Subjugate the Hobbits");
    assert_eq!([small, bears].map(|x| g.obj(x).controller), [2, 0]);
}

#[test]
fn raging_swordtooth_hits_each_other_creature() {
    let mut g = table4();
    let elf = put(&mut g, 2, "Llanowar Elves");
    let bears = put(&mut g, 3, "Grizzly Bears");
    let own = put(&mut g, 0, "Suntail Hawk");
    let c = cast(&mut g, "Raging Swordtooth");
    all_in(&g, &[elf, own], Zone::Graveyard);
    all_in(&g, &[c, bears], Zone::Battlefield);
    assert_eq!((g.obj(c).damage, g.obj(bears).damage), (0, 1));
    assert!(g.keywords(c).has(Keywords::TRAMPLE));
}

#[test]
fn harbinger_of_the_hunt_burns_the_ground_or_the_air() {
    let mut g = table4();
    let h = put(&mut g, 0, "Harbinger of the Hunt");
    let elf = put(&mut g, 2, "Llanowar Elves");
    let hawk = put(&mut g, 3, "Suntail Hawk");
    go(&mut g, Action::Activate(h, 0), first);
    all_in(&g, &[elf], Zone::Graveyard);
    all_in(&g, &[hawk, h], Zone::Battlefield);
    go(&mut g, Action::Activate(h, 1), first);
    all_in(&g, &[hawk], Zone::Graveyard);
    assert_eq!(g.obj(h).damage, 0, "other creatures with flying");
}

#[test]
fn slinn_voda_bounces_only_when_kicked() {
    let mut g = table4();
    let looter = put(&mut g, 1, "Merfolk Looter");
    let kraken = put(&mut g, 2, "Kraken Hatchling");
    let taken = stolen(&mut g, 3, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Slinn Voda, the Rising Deep");
    let mut plain = g.clone();
    go(&mut g, Action::CastKicked(c), first);
    all_in(&g, &[looter, kraken, c], Zone::Battlefield);
    assert!(g.players[3].hand.contains(&taken));
    go(&mut plain, Action::Cast(c), first);
    all_in(&plain, &[looter, taken, c], Zone::Battlefield);
}

#[test]
fn reiver_demon_destroys_without_regeneration_only_when_cast_from_hand() {
    let mut g = table4();
    let bears = put(&mut g, 1, "Grizzly Bears");
    regeneration(&mut g, bears);
    let taken = stolen(&mut g, 3, 2, "Serra Angel");
    let black = put(&mut g, 2, "Vampire Nighthawk");
    let solemn = put(&mut g, 3, "Solemn Simulacrum");
    let c = cast(&mut g, "Reiver Demon");
    all_in(&g, &[bears, taken], Zone::Graveyard);
    all_in(&g, &[black, solemn, c], Zone::Battlefield);
    let mut g = table4();
    let bears = put(&mut g, 1, "Grizzly Bears");
    graveyard(&mut g, 0, "Reiver Demon");
    cast(&mut g, "Return to the Light Realms");
    all_in(&g, &[bears], Zone::Battlefield);
}

#[test]
fn dread_cacodemon_destroys_theirs_and_taps_yours() {
    let mut g = table4();
    let near = put(&mut g, 1, "Grizzly Bears");
    let far = stolen(&mut g, 0, 3, "Serra Angel");
    let own = stolen(&mut g, 2, 0, "Grizzly Bears");
    let c = cast(&mut g, "Dread Cacodemon");
    all_in(&g, &[near, far], Zone::Graveyard);
    all_in(&g, &[own, c], Zone::Battlefield);
    assert!(g.obj(own).tapped && !g.obj(c).tapped);
}

#[test]
fn child_of_alara_takes_everything_with_it() {
    let mut g = table4();
    let child = put(&mut g, 0, "Child of Alara");
    let bears = put(&mut g, 1, "Grizzly Bears");
    regeneration(&mut g, bears);
    let anthem = stolen(&mut g, 3, 2, "Glorious Anthem");
    let toski = put(&mut g, 3, "Toski, Bearer of Secrets");
    let m = hand(&mut g, 0, "Murder");
    go(&mut g, Action::Cast(m), pick(t(child)));
    all_in(&g, &[child, bears, anthem], Zone::Graveyard);
    all_in(&g, &[toski], Zone::Battlefield);
}

#[test]
fn nightmare_unmaking_counts_the_cards_in_your_hand() {
    for mode in [0, 1] {
        let mut g = table4();
        for c in g.players[0].hand.clone() {
            g.players[0].hand.retain(|&x| x != c);
            g.players[0].library.push(c);
            g.objects[c.0 as usize].zone = Zone::Library;
        }
        for _ in 0..2 {
            hand(&mut g, 0, "Plains");
        }
        let small = put(&mut g, 1, "Llanowar Elves");
        let equal = put(&mut g, 2, "Grizzly Bears");
        let big = stolen(&mut g, 2, 3, "Serra Angel");
        let c = hand(&mut g, 0, "Nightmare Unmaking");
        go(&mut g, Action::CastModal(c, mode), first);
        let want = if mode == 0 {
            [Zone::Battlefield, Zone::Battlefield, Zone::Exile]
        } else {
            [Zone::Exile, Zone::Battlefield, Zone::Battlefield]
        };
        assert_eq!(zones(&g, &[small, equal, big]), want);
    }
}

#[test]
fn redress_fate_returns_artifacts_and_enchantments() {
    let mut g = table4();
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let anthem = graveyard(&mut g, 0, "Glorious Anthem");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Sol Ring");
    cast(&mut g, "Redress Fate");
    all_in(&g, &[ring, anthem], Zone::Battlefield);
    all_in(&g, &[bears, theirs], Zone::Graveyard);
}

#[test]
fn return_to_the_light_realms_returns_nonland_permanent_cards() {
    let mut g = table4();
    let up = [
        graveyard(&mut g, 0, "Sol Ring"),
        graveyard(&mut g, 0, "Grizzly Bears"),
        graveyard(&mut g, 0, "Garruk Wildspeaker"),
    ];
    let stay = [
        graveyard(&mut g, 0, "Murder"),
        graveyard(&mut g, 0, "Forest"),
        graveyard(&mut g, 2, "Grizzly Bears"),
    ];
    cast(&mut g, "Return to the Light Realms");
    all_in(&g, &up, Zone::Battlefield);
    all_in(&g, &stay, Zone::Graveyard);
}

#[test]
fn crystal_chimes_returns_enchantment_cards_to_hand() {
    let mut g = table4();
    let chimes = put(&mut g, 0, "Crystal Chimes");
    let anthem = graveyard(&mut g, 0, "Glorious Anthem");
    let dog = graveyard(&mut g, 0, "Spirited Companion");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 2, "Glorious Anthem");
    go(&mut g, Action::Activate(chimes, 0), first);
    all_in(&g, &[anthem, dog], Zone::Hand);
    all_in(&g, &[bears, theirs, chimes], Zone::Graveyard);
}

#[test]
fn crisis_of_conscience_destroys_tokens_or_the_rest() {
    for mode in [0, 1] {
        let mut g = table4();
        let bears = stolen(&mut g, 3, 2, "Grizzly Bears");
        let anthem = put(&mut g, 1, "Glorious Anthem");
        // Grave Titan brings two Zombie tokens.
        let titan = cast(&mut g, "Grave Titan");
        let n = tokens(&g, 0, "Zombie").len();
        assert_eq!(n, 2);
        g.objects
            .iter_mut()
            .filter(|o| o.owner == 0)
            .for_each(|o| o.tapped = false);
        let c = hand(&mut g, 0, "Crisis of Conscience");
        go(&mut g, Action::CastModal(c, mode), first);
        let cards = [bears, anthem, titan];
        if mode == 0 {
            assert!(tokens(&g, 0, "Zombie").is_empty());
            all_in(&g, &cards, Zone::Battlefield);
        } else {
            assert_eq!(tokens(&g, 0, "Zombie").len(), 2);
            all_in(&g, &cards, Zone::Graveyard);
        }
    }
}

#[test]
fn sudden_demise_burns_the_color_you_choose() {
    let mut g = table4();
    let serra = put(&mut g, 2, "Serra Angel");
    let bears = put(&mut g, 3, "Grizzly Bears");
    let anthem = put(&mut g, 3, "Glorious Anthem");
    let c = hand(&mut g, 0, "Sudden Demise");
    act(&mut g, Action::CastX(c, 5));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(g.pending, Pending::Decide(0));
    assert_eq!(g.legal_actions(), (0..5).map(Action::Mode).collect::<Vec<_>>());
    act(&mut g, Action::Mode(0));
    settle(&mut g);
    all_in(&g, &[serra], Zone::Graveyard);
    all_in(&g, &[bears, anthem], Zone::Battlefield);
    assert_eq!(g.obj(bears).damage, 0);
}

// ---- Auras that come back, objects that left, older effects (review of 91601e64) ----

/// Seat 0 casts `c` and passes until it's asked something.
fn cast_until_asked(g: &mut Game, c: ObjId) {
    act(g, Action::Cast(c));
    advance(g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(g.pending, Pending::Decide(0));
}

/// Passes until `c` is on the battlefield and one of its triggers waits on the stack.
fn until_its_trigger(g: &mut Game, c: ObjId) {
    advance(g, |g| {
        g.obj(c).zone == Zone::Battlefield && !g.items.is_empty() && g.pending == Pending::Priority(0)
    });
}

fn zcc(g: &Game, id: ObjId) -> (ObjId, u32) {
    (id, g.obj(id).zcc)
}

#[test]
fn an_aura_that_enchants_a_player_comes_back_on_the_player_its_controller_chooses() {
    for name in [
        "Redress Fate",
        "Return to the Light Realms",
        "Hourglass of the Lost",
    ] {
        let mut g = table4();
        let curse = graveyard(&mut g, 0, "Curse of Verbosity");
        let stone = graveyard(&mut g, 0, "Mana Vault");
        let bears = put(&mut g, 0, "Grizzly Bears");
        // Seat 1 has protection from everything (The One Ring): it can't be enchanted.
        g.player_protected_until[1] = Some(99);
        if name == "Hourglass of the Lost" {
            let id = put(&mut g, 0, name);
            g.objects[id.0 as usize].kind_counters = 3;
            let (n, victim, x) = (1, None, 3);
            act(&mut g, Action::ActivateX { id, n, victim, x });
            advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
            assert_eq!(g.pending, Pending::Decide(0));
        } else {
            let c = hand(&mut g, 0, name);
            cast_until_asked(&mut g, c);
        }
        assert_eq!(
            g.legal_actions(),
            [0, 2, 3].map(Action::ChoosePlayer),
            "{name}: any player it could enchant"
        );
        act(&mut g, Action::ChoosePlayer(3));
        settle(&mut g);
        all_in(&g, &[curse], Zone::Battlefield);
        if name != "Hourglass of the Lost" {
            all_in(&g, &[stone], Zone::Battlefield);
        }
        let o = g.obj(curse);
        assert_eq!(
            (o.controller, o.enchanted_player, o.attached_to),
            (0, Some(3), None)
        );
        // It works: whenever enchanted player is attacked, you draw a card.
        let n = hand_len(&g, 0);
        declare(&mut g, &[(bears, 3)]);
        settle(&mut g);
        assert_eq!(hand_len(&g, 0), n + 1, "{name}");
    }
}

#[test]
fn each_aura_is_asked_about_on_its_own() {
    let mut g = table4();
    let serra = put(&mut g, 2, "Serra Angel");
    let curse = graveyard(&mut g, 0, "Curse of Verbosity");
    let pacifism = graveyard(&mut g, 0, "Pacifism");
    let second = graveyard(&mut g, 0, "Curse of Verbosity");
    let c = hand(&mut g, 0, "Redress Fate");
    cast_until_asked(&mut g, c);
    act(&mut g, Action::ChoosePlayer(1));
    assert_eq!(
        g.legal_actions(),
        [Action::Pick(serra)],
        "enchant creature: no player"
    );
    act(&mut g, Action::Pick(serra));
    all_in(&g, &[curse, pacifism, second], Zone::Graveyard); // all enter together, once chosen
    act(&mut g, Action::ChoosePlayer(2));
    settle(&mut g);
    all_in(&g, &[curse, pacifism, second], Zone::Battlefield);
    let on = |x: ObjId| (g.obj(x).enchanted_player, g.obj(x).attached_to.map(|a| a.0));
    assert_eq!(
        [curse, pacifism, second].map(on),
        [(Some(1), None), (None, Some(serra)), (Some(2), None)]
    );
}

#[test]
fn animate_dead_comes_back_on_a_creature_card_that_stays_in_a_graveyard() {
    // Return to the Light Realms returns your creature cards too: they can't be enchanted there.
    for (name, both) in [("Redress Fate", true), ("Return to the Light Realms", false)] {
        let mut g = table4();
        let own = graveyard(&mut g, 0, "Grizzly Bears");
        let serra = graveyard(&mut g, 2, "Serra Angel");
        graveyard(&mut g, 2, "Murder");
        let dead = graveyard(&mut g, 0, "Animate Dead");
        put(&mut g, 1, "Grizzly Bears");
        let c = hand(&mut g, 0, name);
        cast_until_asked(&mut g, c);
        let mut want = vec![Action::Pick(serra)];
        if both {
            want.insert(0, Action::Pick(own));
        }
        assert_eq!(g.legal_actions(), want, "{name}");
        act(&mut g, Action::Pick(serra));
        settle(&mut g);
        all_in(&g, &[dead, serra], Zone::Battlefield);
        assert_eq!(g.obj(serra).controller, 0);
        assert_eq!(g.obj(dead).attached_to.map(|a| a.0), Some(serra));
        assert_eq!(pt(&g, serra), (3, 4), "enchanted creature gets -1/-0");
        all_in(&g, &[own], if both { Zone::Graveyard } else { Zone::Battlefield });
    }
    // Two of them on one card: the second has nothing left to enchant.
    let mut g = table4();
    let serra = graveyard(&mut g, 2, "Serra Angel");
    let dead = graveyard(&mut g, 0, "Animate Dead");
    let dance = graveyard(&mut g, 0, "Dance of the Dead");
    cast(&mut g, "Redress Fate");
    all_in(&g, &[dead, serra], Zone::Battlefield);
    all_in(&g, &[dance], Zone::Graveyard);
    // No creature card anywhere: it stays where it is (CR 303.4g), and nobody is asked.
    let mut g = table4();
    let dead = graveyard(&mut g, 0, "Animate Dead");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    cast(&mut g, "Redress Fate");
    all_in(&g, &[dead], Zone::Graveyard);
    all_in(&g, &[ring], Zone::Battlefield);
}

#[test]
fn watchers_see_everything_enter_when_an_aura_comes_too() {
    for reversed in [false, true] {
        let mut names = ["Soul Warden", "Grizzly Bears", "Essence Warden", "Pacifism"];
        if reversed {
            names.reverse();
        }
        let mut g = table4();
        put(&mut g, 2, "Serra Angel");
        let cards: Vec<ObjId> = names.iter().map(|n| graveyard(&mut g, 0, n)).collect();
        cast(&mut g, "Return to the Light Realms");
        all_in(&g, &cards, Zone::Battlefield);
        assert_eq!(life(&g), [44, 40, 40, 40], "each Warden saw two creatures enter");
    }
}

#[test]
fn subjugate_the_hobbits_keeps_a_creature_you_already_borrowed() {
    let mut g = table4();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let rule = hand(&mut g, 0, "Mob Rule");
    go(&mut g, Action::CastModal(rule, 1), first);
    assert_eq!(g.obj(bears).controller, 0);
    cast(&mut g, "Subjugate the Hobbits");
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(bears).controller, 0, "for good (CR 611.2a)");
}

#[test]
fn subjugate_the_hobbits_outlasts_what_others_borrowed_with() {
    let mut g = game_with(4, 12); // Plains pay generic costs too
    g.multi_combat = true;
    let ring = put(&mut g, 2, "Sol Ring");
    let (r, rz) = zcc(&g, ring);
    // Seat 2 has three of seat 1's creatures: until end of turn, while it controls the Ring, and
    // while the Ring is on the battlefield.
    let borrowed: Vec<ObjId> = (0..3).map(|_| stolen(&mut g, 1, 2, "Grizzly Bears")).collect();
    let on = |k: usize| zcc(&g, borrowed[k]);
    let ((a, az), (b, bz), (c, cz)) = (on(0), on(1), on(2));
    g.control_until_eot.push((a, az, 1));
    g.control_while.push((b, bz, r, rz, 2, 1));
    g.lppa.control_while_on_battlefield.push((c, cz, r, rz, 2, 1));
    // Seat 3's Treachery controls a fourth, and seat 0's own a fifth.
    let elf = put(&mut g, 1, "Llanowar Elves");
    let near = put(&mut g, 1, "Llanowar Elves");
    for (seat, on) in [(3, elf), (0, near)] {
        let aura = put(&mut g, seat, "Treachery");
        g.objects[aura.0 as usize].attached_to = Some(zcc(&g, on));
    }
    cast(&mut g, "Sol Ring"); // its state-based checks give the Auras control
    assert_eq!([elf, near].map(|x| g.obj(x).controller), [3, 0]);
    cast(&mut g, "Subjugate the Hobbits");
    let d = hand(&mut g, 0, "Disenchant");
    go(&mut g, Action::Cast(d), pick(t(ring)));
    all_in(&g, &[ring], Zone::Graveyard);
    let yours = named(&g, 0, "Treachery")[0];
    let d = hand(&mut g, 0, "Disenchant");
    go(&mut g, Action::Cast(d), pick(t(yours)));
    all_in(&g, &[yours], Zone::Graveyard);
    turn_of(&mut g, 5, 2);
    for x in borrowed.into_iter().chain([elf, near]) {
        assert_eq!(g.obj(x).controller, 0, "{}", g.def_of(x).name);
    }
}

/// Seat 0 casts Raise the Palisade; the creature types it offers.
fn palisade(g: &mut Game) -> Vec<String> {
    let c = hand(g, 0, "Raise the Palisade");
    cast_until_asked(g, c);
    let options = g.creature_type_options();
    assert_eq!(options.last().map(String::as_str), Some(""));
    options
}

fn choose_type(g: &mut Game, options: &[String], name: &str) {
    let i = options.iter().position(|o| o == name).expect(name);
    act(g, Action::Mode(i as u8));
    settle(g);
}

#[test]
fn a_changeling_has_whatever_type_raise_the_palisade_names() {
    let mut g = table4();
    let changeling = put(&mut g, 1, "Universal Automaton");
    let bears = put(&mut g, 2, "Grizzly Bears");
    put(&mut g, 3, "Maskwood Nexus");
    let every = put(&mut g, 3, "Llanowar Elves");
    let options = palisade(&mut g);
    assert_eq!(options, ["Bear", "Druid", "Elf", "Shapeshifter", ""]);
    choose_type(&mut g, &options, "");
    all_in(&g, &[changeling, every], Zone::Battlefield);
    all_in(&g, &[bears], Zone::Hand);
}

#[test]
fn raise_the_palisade_offers_types_that_effects_give() {
    let mut g = table4();
    put(&mut g, 0, "March of the World Ooze");
    let own = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Serra Angel");
    let elf = put(&mut g, 1, "Llanowar Elves");
    let mage = put(&mut g, 2, "Grizzly Bears");
    let rod = put(&mut g, 2, "Black Mage's Rod");
    g.objects[rod.0 as usize].attached_to = Some(zcc(&g, mage));
    let goblin = put(&mut g, 3, "Grizzly Bears");
    g.objects[goblin.0 as usize].eot_subtype = Some((g.turn, "Goblin"));
    let throne = put(&mut g, 3, "Roaming Throne");
    g.objects[throne.0 as usize].chosen_type = Some("Merfolk".to_string());
    let options = palisade(&mut g);
    assert_eq!(
        options,
        ["Angel", "Bear", "Druid", "Elf", "Goblin", "Golem", "Merfolk", "Ooze", "Wizard", ""],
        "no artifact or enchantment types"
    );
    for (name, stay) in [
        ("Ooze", vec![own, other]),
        ("Wizard", vec![mage]),
        ("Goblin", vec![goblin]),
        ("Merfolk", vec![throne]),
    ] {
        let mut g = g.clone();
        choose_type(&mut g, &options, name);
        for x in [own, other, elf, mage, goblin, throne] {
            assert_eq!(
                g.obj(x).zone == Zone::Battlefield,
                stay.contains(&x),
                "{name}: {}",
                g.def_of(x).name
            );
        }
    }
}

/// A Grizzly Bears card of seat 0's that is a copy of Summon: Leviathan, with this many lore counters.
fn leviathan_copy(g: &mut Game, lore: u8) -> ObjId {
    let id = put(g, 0, "Grizzly Bears");
    let o = &mut g.objects[id.0 as usize];
    o.printed_def = Some(o.def);
    o.def = cid("Summon: Leviathan");
    o.lore = lore;
    id
}

#[test]
fn a_copy_of_summon_leviathan_draws_after_it_is_gone() {
    // Chapter III: the copy is sacrificed, and is a Grizzly Bears card again (CR 603.7e).
    let mut g = table4();
    let kraken = put(&mut g, 0, "Kraken Hatchling");
    let copy = leviathan_copy(&mut g, 2);
    turn_of(&mut g, 7, 0);
    all_in(&g, &[copy], Zone::Graveyard);
    let n = hand_len(&g, 0);
    declare(&mut g, &[(kraken, 2)]);
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1);
    // Chapter II on the stack, and the copy dies in response.
    let mut g = table4();
    let kraken = put(&mut g, 0, "Kraken Hatchling");
    let copy = leviathan_copy(&mut g, 1);
    advance(&mut g, |g| {
        g.turn == 7 && !g.items.is_empty() && g.pending == Pending::Priority(0)
    });
    assert_eq!(g.obj(copy).lore, 2);
    let m = hand(&mut g, 0, "Murder");
    go(&mut g, Action::Cast(m), pick(t(copy)));
    all_in(&g, &[copy], Zone::Graveyard);
    let n = hand_len(&g, 0);
    declare(&mut g, &[(kraken, 2)]);
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn a_prototyped_permanent_has_its_prototype_costs_mana_value() {
    let mut g = table4();
    let small = put(&mut g, 1, "Cradle Clearcutter");
    g.objects[small.0 as usize].prototyped = true; // {2}{G}
    let full = put(&mut g, 2, "Cradle Clearcutter"); // {6}
    let mut odd = g.clone();
    cast(&mut g, "Subjugate the Hobbits");
    assert_eq!([small, full].map(|x| g.obj(x).controller), [0, 2]);
    let c = hand(&mut odd, 0, "Extinction Event");
    cast_until_asked(&mut odd, c);
    act(&mut odd, Action::Mode(1));
    settle(&mut odd);
    all_in(&odd, &[small], Zone::Exile);
    all_in(&odd, &[full], Zone::Battlefield);
}

#[test]
fn banishment_that_left_and_came_back_exiles_only_for_its_new_trigger() {
    let mut g = game_with(4, 12); // Plains pay generic costs too
    g.multi_combat = true;
    let bears = put(&mut g, 1, "Grizzly Bears");
    let far = put(&mut g, 2, "Grizzly Bears");
    let serra = put(&mut g, 3, "Serra Angel");
    let c = hand(&mut g, 0, "Banishment");
    act(&mut g, Action::Cast(c));
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    act(&mut g, Action::Target(Target::Object(bears)));
    until_its_trigger(&mut g, c);
    let f = hand(&mut g, 0, "Flicker of Fate");
    go(
        &mut g,
        Action::Cast(f),
        pick(vec![Target::Object(c), Target::Object(serra)]),
    );
    all_in(&g, &[c, bears, far], Zone::Battlefield); // CR 610.3b
    all_in(&g, &[serra], Zone::Exile);
    let d = hand(&mut g, 0, "Disenchant");
    go(&mut g, Action::Cast(d), pick(t(c)));
    all_in(&g, &[serra], Zone::Battlefield);
}

#[test]
fn a_source_that_left_and_came_back_is_another_creature() {
    // Raging Swordtooth: the first trigger hits the new Swordtooth, the new one's doesn't.
    let mut g = table4();
    let serra = put(&mut g, 2, "Serra Angel");
    let c = hand(&mut g, 0, "Raging Swordtooth");
    act(&mut g, Action::Cast(c));
    until_its_trigger(&mut g, c);
    let f = hand(&mut g, 0, "Cloudshift");
    go(&mut g, Action::Cast(f), pick(t(c)));
    all_in(&g, &[c], Zone::Battlefield);
    assert_eq!((g.obj(c).damage, g.obj(serra).damage), (1, 2));
    // Harbinger of the Hunt: "each other creature with flying".
    let mut g = table4();
    let h = put(&mut g, 0, "Harbinger of the Hunt");
    let serra = put(&mut g, 2, "Serra Angel");
    act(&mut g, Action::Activate(h, 1));
    let f = hand(&mut g, 0, "Cloudshift");
    go(&mut g, Action::Cast(f), pick(t(h)));
    all_in(&g, &[h], Zone::Battlefield);
    assert_eq!((g.obj(h).damage, g.obj(serra).damage), (1, 1));
}
