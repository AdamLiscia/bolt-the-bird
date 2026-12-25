//! Cards push 5, lane AA: the cards scripted in src/scripts/w5_aa.rs. Helpers from handoff/push4/test_helpers.rs (as tests/w5_y.rs).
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

/// The card number of a grown token in the CMD pool, which lists every one in `GROWN_TOKENS` order.
fn grown(key: &str) -> usize {
    let set = set("CMD").unwrap();
    let keys = bolt_cards::scripts::GROWN_TOKENS;
    assert_eq!(set.grown_tokens.len(), keys.len(), "a row for each");
    let k = keys.iter().position(|&x| x == key);
    set.grown_tokens[k.unwrap_or_else(|| panic!("{key}"))]
}

/// A grown token for `p`, there since before this turn.
fn token(g: &mut Game, p: usize, key: &str) -> ObjId {
    let id = g.add_card(p, grown(key), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// Kills `victim` with player 0's Murder, then resolves the whole stack.
fn murder(g: &mut Game, victim: ObjId, f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(obj(victim)));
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

fn activate(g: &mut Game, x: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(x, n));
    run(g, f);
}

/// Casts a modal spell in mode `m`.
fn modal(g: &mut Game, card: ObjId, m: u8, f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastModal(card, m));
    run(g, f);
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn pass_until(g: &mut Game, f: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !f(g) {
        guard += 1;
        assert!(guard < 400, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

// ---- batch 1 ----

#[test]
fn withstand_death_makes_a_creature_indestructible() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Withstand Death");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert!(g.keywords(b).has(Keywords::INDESTRUCTIBLE));
    murder(&mut g, b, first);
    assert_eq!(zone(&g, b), Zone::Battlefield);
}

#[test]
fn kozilek_s_predator_makes_two_spawn() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Kozilek's Predator");
    cast_with(&mut g, c, first);
    let spawn = tokens(&g, 0, "Eldrazi Spawn");
    assert_eq!(spawn.len(), 2);
    assert_eq!((g.power(spawn[0]), g.toughness(spawn[0])), (0, 1));
}

#[test]
fn kazuul_warlord_counters_each_ally_when_an_ally_enters() {
    let mut g = game2();
    let w = put(&mut g, 0, "Kazuul Warlord");
    let b = put(&mut g, 0, "Grizzly Bears");
    let ally = hand(&mut g, 0, "Kazuul Warlord");
    // Yes: a counter on each Ally (both Warlords), none on the Bears.
    cast_with(&mut g, ally, yes_or_first);
    assert_eq!(g.power(w), 5, "two triggers, one counter each");
    assert_eq!(g.power(ally), 5);
    assert_eq!(g.power(b), 2);
    // No: nothing.
    let mut g = game2();
    let c = hand(&mut g, 0, "Kazuul Warlord");
    cast_with(&mut g, c, no_or_first);
    assert_eq!(g.power(c), 3);
}

#[test]
fn spidersilk_armor_gives_your_creatures_toughness_and_reach() {
    let mut g = game2();
    put(&mut g, 0, "Spidersilk Armor");
    let b = put(&mut g, 0, "Grizzly Bears");
    let o = put(&mut g, 1, "Grizzly Bears");
    assert_eq!((g.power(b), g.toughness(b)), (2, 3));
    assert!(g.keywords(b).has(Keywords::REACH));
    assert_eq!(g.toughness(o), 2);
    assert!(!g.keywords(o).has(Keywords::REACH));
}

#[test]
fn lunar_frenzy_pumps_x_with_first_strike_and_trample() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let o = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Lunar Frenzy");
    act(&mut g, Action::CastX(c, 3));
    assert!(!object_targets(&g).contains(&o), "a creature you control");
    act(&mut g, Action::Target(obj(b)));
    settle(&mut g);
    assert_eq!(g.power(b), 5);
    assert!(g.keywords(b).has(Keywords::FIRST_STRIKE) && g.keywords(b).has(Keywords::TRAMPLE));
}

#[test]
fn treva_s_ruins_returns_a_land_or_is_sacrificed() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Treva's Ruins");
    act(&mut g, Action::PlayLand(c));
    let plains: Vec<ObjId> = named(&g, 0, "Plains");
    run(&mut g, pick(vec![obj(plains[0])]));
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert_eq!(zone(&g, plains[0]), Zone::Hand);
    assert!(g.def_of(c).mana.is_some());
}

#[test]
fn asha_s_favor_and_fear_grant_keywords() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Asha's Favor");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    let k = g.keywords(b);
    assert!(k.has(Keywords::FLYING) && k.has(Keywords::FIRST_STRIKE) && k.has(Keywords::VIGILANCE));
    let c = hand(&mut g, 0, "Fear");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert!(g.keywords(b).has(Keywords::FEAR));
}

#[test]
fn grisly_transformation_draws_and_grants_intimidate() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Grisly Transformation");
    let h = hand_len(&g, 0);
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!(hand_len(&g, 0), h);
    assert!(g.keywords(b).has(Keywords::INTIMIDATE));
}

#[test]
fn mind_control_steals_a_creature() {
    let mut g = multi(4);
    let b = put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Mind Control");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!(g.obj(b).controller, 0);
}

#[test]
fn leaf_gilder_taps_for_green() {
    let g = game2();
    let d = &g.defs[cid("Leaf Gilder")];
    assert!(d.mana.is_some());
    supported("Leaf Gilder");
}

// ---- batch 2 ----

#[test]
fn crowned_ceratok_gives_trample_to_creatures_with_counters() {
    let mut g = game2();
    put(&mut g, 0, "Crowned Ceratok");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let o = put(&mut g, 1, "Grizzly Bears");
    g.objects[a.0 as usize].counters = 1;
    g.objects[o.0 as usize].counters = 1;
    assert!(g.keywords(a).has(Keywords::TRAMPLE));
    assert!(!g.keywords(b).has(Keywords::TRAMPLE));
    assert!(!g.keywords(o).has(Keywords::TRAMPLE));
}

#[test]
fn dual_shot_pings_two_different_creatures() {
    let mut g = game2();
    let a = put(&mut g, 1, "Llanowar Elves");
    let b = put(&mut g, 1, "Llanowar Elves");
    let c = hand(&mut g, 0, "Dual Shot");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(a)));
    assert!(!object_targets(&g).contains(&a), "two different creatures");
    act(&mut g, Action::Target(obj(b)));
    settle(&mut g);
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Graveyard, Zone::Graveyard));
}

#[test]
fn falcon_battalion_counters_and_scries() {
    let mut g = game2();
    let f = put(&mut g, 0, "Falcon, Joaquin Torres");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[f, a, b], 1, first);
    assert_eq!(g.obj(f).counters, 1);
    // Two attackers: no battalion.
    let mut g = game2();
    let f = put(&mut g, 0, "Falcon, Joaquin Torres");
    let a = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[f, a], 1, first);
    assert_eq!(g.obj(f).counters, 0);
}

#[test]
fn urban_daggertooth_proliferates_when_dealt_damage() {
    let mut g = game2();
    let d = put(&mut g, 0, "Urban Daggertooth");
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[b.0 as usize].counters = 1;
    let shock = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(shock));
    act(&mut g, Action::Target(obj(d)));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if matches!(g.decision, Some(Decision::Proliferate { ref picked, .. }) if picked.is_empty()) {
            return Action::Pick(b);
        }
        if l.contains(&Action::Yes) {
            Action::Yes
        } else {
            l[0]
        }
    });
    assert_eq!(zone(&g, d), Zone::Battlefield);
    assert_eq!(g.obj(b).counters, 2);
}

#[test]
fn golgari_raiders_enters_with_a_counter_per_creature_card() {
    let mut g = game2();
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Llanowar Elves");
    graveyard(&mut g, 0, "Shock");
    graveyard(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Golgari Raiders");
    cast_with(&mut g, c, first);
    assert_eq!((g.power(c), g.toughness(c)), (2, 2));
    assert!(g.keywords(c).has(Keywords::HASTE));
}

#[test]
fn lionheart_glimmer_pumps_your_team_when_you_attack() {
    let mut g = game2();
    let l = put(&mut g, 0, "Lionheart Glimmer");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let o = put(&mut g, 1, "Grizzly Bears");
    attack_with(&mut g, &[a], 1, first);
    assert_eq!((g.power(a), g.power(b), g.power(l), g.power(o)), (3, 3, 3, 2));
    assert!(g.def_of(l).ward.is_some());
}

#[test]
fn plunge_into_winter_taps_up_to_one_then_scries_and_draws() {
    let mut g = game2();
    let o = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Plunge into Winter");
    let h = hand_len(&g, 0);
    cast_with(&mut g, c, pick(vec![obj(o)]));
    assert!(g.obj(o).tapped);
    assert_eq!(hand_len(&g, 0), h);
    // No target is fine.
    let c = hand(&mut g, 0, "Plunge into Winter");
    act(&mut g, Action::Cast(c));
    let l = g.legal_actions();
    assert!(
        l.iter().any(|a| !matches!(a, Action::Target(_))),
        "up to one: {l:?}"
    );
}

fn mode(m: u8) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(m)) {
            Action::Mode(m)
        } else {
            l[0]
        }
    }
}

#[test]
fn callous_bloodmage_modes() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Callous Bloodmage");
    cast_with(&mut g, c, mode(0));
    assert_eq!(tokens(&g, 0, "Pest").len(), 1);
    let c = hand(&mut g, 0, "Callous Bloodmage");
    let h = hand_len(&g, 0);
    cast_with(&mut g, c, mode(1));
    assert_eq!(hand_len(&g, 0), h);
    assert_eq!(g.players[0].life, 39);
    // Exile a non-adjacent player's graveyard (4 seats).
    let mut g = multi(4);
    let x = graveyard(&mut g, 2, "Grizzly Bears");
    let y = graveyard(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Callous Bloodmage");
    let mut m = mode(2);
    cast_with(&mut g, c, move |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Player(2))) {
            Action::Target(Target::Player(2))
        } else {
            m(g)
        }
    });
    assert_eq!((zone(&g, x), zone(&g, y)), (Zone::Exile, Zone::Graveyard));
}

#[test]
fn desperate_bloodseeker_mills_a_non_adjacent_player() {
    let mut g = multi(4);
    let lib: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    let c = hand(&mut g, 0, "Desperate Bloodseeker");
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    let now: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    assert_eq!(now, vec![lib[0], lib[1], lib[2] - 2, lib[3]]);
    assert!(g.keywords(c).has(Keywords::LIFELINK));
}

#[test]
fn dwarven_reinforcements_makes_two_berserkers_and_foretells() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Dwarven Reinforcements");
    cast_with(&mut g, c, first);
    let t = tokens(&g, 0, "Dwarf Berserker");
    assert_eq!(t.len(), 2);
    assert_eq!((g.power(t[0]), g.toughness(t[0])), (2, 1));
    assert!(g.def_of(c).mana_ext.foretell.is_some());
}

// ---- every lane card ----

#[test]
fn every_lane_w5_aa_card_is_supported() {
    // Already supported, keyword lines or vanilla (no script): Kessig Recluse, Rustwing Falcon, Sedge Scorpion, Sokka, Wolf Cove's Protector, Sunblade Angel.
    // Parked, one line per card:
    // Thief of Hope: [needs:other] soulshift (dies: may return target Spirit card with mana value 2 or less from your graveyard to your hand).
    // Demonic Taskmaster: [needs:other] mandatory "sacrifice a creature other than this creature" at upkeep (no sacrifice-another-creature effect).
    // Drannith Healer: [needs:keyword-trigger] "whenever you cycle another card".
    // Lakeside Shack: [needs:other] enters tapped unless a player has 13 or less life (core-w5-small has it, not in cards-w5).
    // Shackles of Treachery: [needs:other] the borrowed creature gains "whenever this creature deals damage, destroy target Equipment attached to it".
    for name in bolt_cards::scripts::W5_AA_SCRIPTED {
        supported(name);
    }
    for name in [
        "Kessig Recluse",
        "Rustwing Falcon",
        "Sedge Scorpion",
        "Sokka, Wolf Cove's Protector",
        "Sunblade Angel",
    ] {
        supported(name);
    }
}
