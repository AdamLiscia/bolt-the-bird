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

// ---- batch 3 ----

#[test]
fn ethereal_absolution_anthems_and_exiles_for_spirits() {
    let mut g = multi(4);
    let e = put(&mut g, 0, "Ethereal Absolution");
    let b = put(&mut g, 0, "Grizzly Bears");
    let o = put(&mut g, 2, "Grizzly Bears");
    assert_eq!((g.power(b), g.power(o)), (3, 1));
    let creature = graveyard(&mut g, 2, "Grizzly Bears");
    let land = graveyard(&mut g, 2, "Forest");
    let mine = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(e, 0));
    assert!(!object_targets(&g).contains(&mine), "an opponent's graveyard");
    act(&mut g, Action::Target(obj(creature)));
    settle(&mut g);
    assert_eq!(zone(&g, creature), Zone::Exile);
    let spirits = tokens(&g, 0, "Spirit");
    assert_eq!(spirits.len(), 1);
    assert_eq!(g.power(spirits[0]), 2, "1/1 plus the anthem");
    activate(&mut g, e, 0, pick(vec![obj(land)]));
    assert_eq!(zone(&g, land), Zone::Exile);
    assert_eq!(tokens(&g, 0, "Spirit").len(), 1, "not a creature card");
}

#[test]
fn plan_the_heist_surveils_only_with_an_empty_hand() {
    let mut g = game2();
    g.players[0].hand.clear();
    let c = hand(&mut g, 0, "Plan the Heist");
    let mut surveiled = false;
    cast_with(&mut g, c, |g: &Game| {
        surveiled |= g.decision.is_some();
        first(g)
    });
    assert!(surveiled);
    assert_eq!(hand_len(&g, 0), 3);
    let mut g = game2();
    hand(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Plan the Heist");
    let h = hand_len(&g, 0);
    let mut asked = false;
    cast_with(&mut g, c, |g: &Game| {
        asked |= g.decision.is_some();
        first(g)
    });
    assert!(!asked, "no surveil with a card in hand");
    assert_eq!(hand_len(&g, 0), h - 1 + 3);
}

#[test]
fn slumbering_keepguard_scries_and_pumps_per_enchantment() {
    let mut g = game2();
    let k = put(&mut g, 0, "Slumbering Keepguard");
    put(&mut g, 0, "Spidersilk Armor");
    let e = hand(&mut g, 0, "Spidersilk Armor");
    let mut asked = false;
    cast_with(&mut g, e, |g: &Game| {
        asked |= g.decision.is_some();
        first(g)
    });
    assert!(asked, "scry 1");
    activate(&mut g, k, 0, first);
    assert_eq!(g.power(k), 3, "1 + two enchantments");
}

#[test]
fn ebonblade_reaper_halves_you_then_a_far_opponent() {
    let mut g = multi(4);
    let r = put(&mut g, 0, "Ebonblade Reaper");
    g.players[0].life = 39;
    g.players[2].life = 31;
    attack_with(&mut g, &[r], 2, first);
    assert_eq!(g.players[0].life, 19, "half of 39, rounded up, is 20");
    finish_combat(&mut g);
    assert_eq!(g.players[2].life, 31 - 1 - 15, "1 damage, then half of 30");
    assert_eq!((g.players[1].life, g.players[3].life), (40, 40));
    assert!(g.def_of(r).morph.is_some());
}

#[test]
fn irencrag_pyromancer_burns_on_your_second_draw() {
    let mut g = game2();
    put(&mut g, 0, "Irencrag Pyromancer");
    let c = hand(&mut g, 0, "Divination");
    cast_with(&mut g, c, pick(vec![Target::Player(1)]));
    assert_eq!(g.players[1].life, 37);
}

#[test]
fn glissa_returns_an_artifact_when_an_opponents_creature_dies() {
    let mut g = game2();
    put(&mut g, 0, "Glissa, the Traitor");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let o = put(&mut g, 1, "Grizzly Bears");
    murder(&mut g, o, yes_or_first);
    assert_eq!(zone(&g, ring), Zone::Hand);
    // Your own creature dying doesn't trigger.
    let ring2 = graveyard(&mut g, 0, "Sol Ring");
    let b = put(&mut g, 0, "Grizzly Bears");
    murder(&mut g, b, yes_or_first);
    assert_eq!(zone(&g, ring2), Zone::Graveyard);
}

#[test]
fn memorial_to_unity_finds_a_creature() {
    let mut g = game2();
    let m = put(&mut g, 0, "Memorial to Unity");
    assert!(g.def_of(m).enters_tapped);
    let top = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let lib = &mut g.players[0].library;
    let i = lib.iter().position(|&x| x == top).unwrap();
    lib.remove(i);
    lib.push(top);
    activate(&mut g, m, 0, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(top)) {
            Action::Pick(top)
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(zone(&g, m), Zone::Graveyard);
    assert_eq!(zone(&g, top), Zone::Hand);
}

#[test]
fn bloodfire_dwarf_pings_creatures_without_flying() {
    let mut g = game2();
    let d = put(&mut g, 0, "Bloodfire Dwarf");
    let elf = put(&mut g, 1, "Llanowar Elves");
    let bird = put(&mut g, 1, "Birds of Paradise");
    activate(&mut g, d, 0, first);
    assert_eq!(zone(&g, d), Zone::Graveyard);
    assert_eq!(
        (zone(&g, elf), zone(&g, bird)),
        (Zone::Graveyard, Zone::Battlefield)
    );
}

#[test]
fn rolling_earthquake_hits_every_creature_and_player() {
    let mut g = multi(4);
    let bird = put(&mut g, 1, "Birds of Paradise");
    let b = put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Rolling Earthquake");
    act(&mut g, Action::CastX(c, 2));
    settle(&mut g);
    assert_eq!((zone(&g, bird), zone(&g, b)), (Zone::Graveyard, Zone::Graveyard));
    assert_eq!(life(&g), vec![38, 38, 38, 38]);
}

#[test]
fn sizzle_hits_each_opponent() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Sizzle");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), vec![40, 37, 37, 37]);
}

#[test]
fn seal_of_fire_sacrifices_for_two() {
    let mut g = multi(4);
    let s = put(&mut g, 0, "Seal of Fire");
    activate(&mut g, s, 0, pick(vec![Target::Player(2)]));
    assert_eq!(zone(&g, s), Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
}

#[test]
fn whirlpool_drake_shuffles_and_redraws_on_entering_and_dying() {
    let mut g = game2();
    let ring = hand(&mut g, 0, "Sol Ring");
    hand(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Whirlpool Drake");
    let h = hand_len(&g, 0) - 1;
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), h);
    assert_ne!(zone(&g, ring), Zone::Hand, "shuffled away (a library of Plains)");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let h = hand_len(&g, 0);
    murder(&mut g, c, first);
    assert_ne!(zone(&g, bears), Zone::Hand, "shuffled away on death");
    assert_eq!(hand_len(&g, 0), h, "the same number came back");
}

#[test]
fn sun_crowned_hunters_burns_a_far_opponent_when_dealt_damage() {
    let mut g = multi(4);
    let h = put(&mut g, 0, "Sun-Crowned Hunters");
    let shock = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(shock));
    act(&mut g, Action::Target(obj(h)));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Player(2))) {
            Action::Target(Target::Player(2))
        } else {
            l[0]
        }
    });
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
}

#[test]
fn sun_crowned_hunters_can_burn_a_planeswalker_instead() {
    let mut g = multi(4);
    let h = put(&mut g, 0, "Sun-Crowned Hunters");
    let w = put(&mut g, 2, "Chandra, Torch of Defiance");
    g.objects[w.0 as usize].loyalty = 5;
    let shock = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(shock));
    act(&mut g, Action::Target(obj(h)));
    let mut targeted = false;
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(obj(w))) {
            targeted = true;
            Action::Target(obj(w))
        } else if l.contains(&Action::Mode(1)) {
            Action::Mode(1)
        } else {
            l[0]
        }
    });
    assert!(targeted, "the planeswalker mode targets the far walker");
    assert_eq!(life(&g), vec![40, 40, 40, 40], "no player hit");
    assert_eq!(g.obj(w).loyalty, 2, "the planeswalker took 3");
}

#[test]
fn ulvenwald_bear_counters_only_after_a_death() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Ulvenwald Bear");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!(g.obj(b).counters, 0);
    let o = put(&mut g, 1, "Llanowar Elves");
    murder(&mut g, o, first);
    let c = hand(&mut g, 0, "Ulvenwald Bear");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!(g.obj(b).counters, 2);
}

#[test]
fn chandra_s_pyrohelix_divides_two_damage() {
    let mut g = game2();
    let a = put(&mut g, 1, "Llanowar Elves");
    let c = hand(&mut g, 0, "Chandra's Pyrohelix");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(a)));
    act(&mut g, Action::Target(Target::Player(1)));
    settle(&mut g);
    assert_eq!(zone(&g, a), Zone::Graveyard);
    assert_eq!(g.players[1].life, 39);
}

#[test]
fn combat_thresher_draws_and_has_a_prototype() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Combat Thresher");
    let h = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), h);
    assert!(g.keywords(c).has(Keywords::DOUBLE_STRIKE));
    assert!(g.def_of(c).mana_ext.prototype.is_some());
}

// ---- batch 4 ----

#[test]
fn scorned_villager_transforms_both_ways() {
    let mut g = game2();
    let v = put(&mut g, 0, "Scorned Villager // Moonscarred Werewolf");
    assert!(g.def_of(v).mana.is_some());
    // No spells on turn 3: it transforms at the next upkeep.
    turn_of(&mut g, 4, 1);
    assert_eq!(g.def_of(v).name, "Moonscarred Werewolf");
    assert!(g.keywords(v).has(Keywords::VIGILANCE));
    assert_eq!(g.def_of(v).mana_amount, 2);
}

#[test]
fn persuasive_interrogators_poisons_a_far_opponent_per_clue() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Persuasive Interrogators");
    cast_with(&mut g, c, first);
    let clue = tokens(&g, 0, "Clue");
    assert_eq!(clue.len(), 1);
    activate(&mut g, clue[0], 0, pick(vec![Target::Player(2)]));
    let poison: Vec<i32> = (0..4).map(|p| g.players[p].poison).collect();
    assert_eq!(poison, vec![0, 0, 2, 0]);
}

#[test]
fn epic_confrontation_pumps_then_fights() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let o = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Epic Confrontation");
    act(&mut g, Action::Cast(c));
    assert!(!object_targets(&g).contains(&o), "yours first");
    act(&mut g, Action::Target(obj(b)));
    assert!(!object_targets(&g).contains(&b), "then one you don't control");
    act(&mut g, Action::Target(obj(o)));
    settle(&mut g);
    assert_eq!((zone(&g, b), zone(&g, o)), (Zone::Battlefield, Zone::Graveyard));
}

#[test]
fn izzet_cluestone_taps_and_cracks() {
    let mut g = game2();
    let c = put(&mut g, 0, "Izzet Cluestone");
    assert!(g.def_of(c).mana.is_some());
    let h = hand_len(&g, 0);
    activate(&mut g, c, 0, first);
    assert_eq!((zone(&g, c), hand_len(&g, 0)), (Zone::Graveyard, h + 1));
}

#[test]
fn tajuru_preserver_and_lawmage_s_binding() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tajuru Preserver");
    assert!(g.def_of(t).opponents_cant_make_you_sacrifice);
    let o = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Lawmage's Binding");
    cast_with(&mut g, c, pick(vec![obj(o)]));
    assert_eq!(g.obj(c).attached_to.map(|a| a.0), Some(o));
    assert!(g.def_of(c).zones.enchanted_cant_attack_or_block && g.def_of(c).enchanted_stops_activations);
}

#[test]
fn forerunner_of_the_heralds_tutors_and_grows() {
    let mut g = game2();
    let m = g.add_card(0, cid("Merrow Harbinger"), Zone::Library);
    let c = hand(&mut g, 0, "Forerunner of the Heralds");
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(m)) {
            Action::Pick(m)
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.players[0].library.last(), Some(&m));
    let other = hand(&mut g, 0, "Merrow Harbinger");
    cast_with(&mut g, other, no_or_first);
    assert_eq!(g.obj(c).counters, 1);
}

#[test]
fn witchstalker_frenzy_deals_five() {
    let mut g = game2();
    let o = put(&mut g, 1, "Colossus of Akros");
    let c = hand(&mut g, 0, "Witchstalker Frenzy");
    cast_with(&mut g, c, pick(vec![obj(o)]));
    assert_eq!(g.obj(o).damage, 5);
    assert!(g.def_of(c).reduction.is_some());
}

#[test]
fn knight_of_glory_is_exalted_and_protected_from_black() {
    let mut g = game2();
    let k = put(&mut g, 0, "Knight of Glory");
    let m = hand(&mut g, 1, "Murder");
    let _ = m;
    attack_with(&mut g, &[k], 1, first);
    assert_eq!(g.power(k), 3, "exalted");
    assert!(g.def_of(k).statics.iter().any(|s| s.protection[2]));
}

#[test]
fn spined_megalodon_scries_on_attack() {
    let mut g = game2();
    let m = put(&mut g, 0, "Spined Megalodon");
    let mut asked = false;
    attack_with(&mut g, &[m], 1, |g: &Game| {
        asked |= g.decision.is_some();
        first(g)
    });
    assert!(asked);
    assert!(g.keywords(m).has(Keywords::HEXPROOF));
}

#[test]
fn thornplate_intimidator_drains_a_far_opponent_who_refuses() {
    let mut g = multi(4);
    // Seat 2 has a card to discard and a nonland permanent, and is asked to choose.
    g.players[2].hand.clear();
    let bears = hand(&mut g, 2, "Grizzly Bears");
    let elves = put(&mut g, 2, "Llanowar Elves");
    let c = hand(&mut g, 0, "Thornplate Intimidator");
    let mut asked = Vec::new();
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Player(2))) {
            return Action::Target(Target::Player(2));
        }
        if let Pending::Decide(p) = g.pending {
            if g.decision.is_some() {
                asked.push(p);
                assert!(l.contains(&Action::Pick(bears)) && l.contains(&Action::Pick(elves)));
                return Action::Pick(bears);
            }
        }
        l[0]
    });
    assert_eq!(asked, vec![2], "seat 2 chooses");
    assert_eq!(zone(&g, bears), Zone::Graveyard, "discarded instead");
    assert_eq!(life(&g), vec![40, 40, 40, 40]);
    // Next time seat 2 refuses and loses 3.
    let c = hand(&mut g, 0, "Thornplate Intimidator");
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Player(2))) {
            Action::Target(Target::Player(2))
        } else if g.decision.is_some() && l.contains(&Action::No) {
            Action::No
        } else {
            l[0]
        }
    });
    assert_eq!(zone(&g, elves), Zone::Battlefield);
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
    assert!(g.def_of(c).offspring.is_some());
}

#[test]
fn peregrination_finds_two_basics_and_scries() {
    let mut g = game2();
    let h = hand_len(&g, 0);
    let lands = g.permanents(0).count();
    let c = hand(&mut g, 0, "Peregrination");
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(g.permanents(0).count(), lands + 1);
    assert_eq!(hand_len(&g, 0), h + 1);
}

#[test]
fn night_clubber_shrinks_opponents_and_blitzes() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 2, "Llanowar Elves");
    let bears = put(&mut g, 3, "Grizzly Bears");
    let c = hand(&mut g, 0, "Night Clubber");
    cast_with(&mut g, c, first);
    assert_eq!(
        (zone(&g, mine), zone(&g, theirs)),
        (Zone::Battlefield, Zone::Graveyard)
    );
    assert_eq!(g.power(bears), 1);
    assert_eq!(g.def_of(c).blitz, Some(1));
    let l = g.legal_actions();
    let _ = l;
}

#[test]
fn deathcap_marionette_may_mill_two() {
    let mut g = game2();
    let lib = g.players[0].library.len();
    let c = hand(&mut g, 0, "Deathcap Marionette");
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(g.players[0].library.len(), lib - 2);
    let c = hand(&mut g, 0, "Deathcap Marionette");
    cast_with(&mut g, c, no_or_first);
    assert_eq!(g.players[0].library.len(), lib - 2);
}

#[test]
fn makeshift_munitions_sacrifices_for_a_ping() {
    let mut g = multi(4);
    let m = put(&mut g, 0, "Makeshift Munitions");
    let ring = put(&mut g, 0, "Sol Ring");
    let l = g.legal_actions();
    assert!(l.contains(&Action::ActivateWith(m, 0, ring)), "{l:?}");
    act(&mut g, Action::ActivateWith(m, 0, ring));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
}

#[test]
fn reckless_wurm_has_madness() {
    let g = game2();
    let d = &g.defs[cid("Reckless Wurm")];
    assert!(d.mana_ext.madness.is_some());
    supported("Reckless Wurm");
}

#[test]
fn lumberknot_grows_when_any_creature_dies() {
    let mut g = game2();
    let l = put(&mut g, 0, "Lumberknot");
    let o = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    murder(&mut g, o, first);
    murder(&mut g, b, first);
    assert_eq!(g.obj(l).counters, 2);
}

#[test]
fn epitaph_golem_tucks_a_card() {
    let mut g = game2();
    let e = put(&mut g, 0, "Epitaph Golem");
    let x = graveyard(&mut g, 0, "Grizzly Bears");
    activate(&mut g, e, 0, pick(vec![obj(x)]));
    assert_eq!(g.players[0].library.first(), Some(&x));
}

#[test]
fn goliath_paladin_takes_the_initiative() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Goliath Paladin");
    cast_with(&mut g, c, first);
    assert_eq!(g.initiative.map(|i| i.0), Some(0));
}

#[test]
fn ominous_parcel_fetches_or_shoots() {
    let mut g = game2();
    let p = put(&mut g, 0, "Ominous Parcel");
    let h = hand_len(&g, 0);
    activate(&mut g, p, 0, yes_or_first);
    assert_eq!((zone(&g, p), hand_len(&g, 0)), (Zone::Graveyard, h + 1));
    let p = put(&mut g, 0, "Ominous Parcel");
    let o = put(&mut g, 1, "Colossus of Akros");
    activate(&mut g, p, 1, pick(vec![obj(o)]));
    assert_eq!(g.obj(o).damage, 4);
}

#[test]
fn dangerous_wager_discards_the_hand_and_draws_two() {
    let mut g = game2();
    let a = hand(&mut g, 0, "Grizzly Bears");
    hand(&mut g, 0, "Grizzly Bears");
    hand(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Dangerous Wager");
    cast_with(&mut g, c, first);
    assert_eq!(zone(&g, a), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), 2);
}

#[test]
fn mourner_s_surprise_returns_up_to_one_and_makes_a_mercenary() {
    let mut g = game2();
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Mourner's Surprise");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!(zone(&g, b), Zone::Hand);
    assert_eq!(tokens(&g, 0, "Mercenary").len(), 1);
    // No target: still a Mercenary.
    let c = hand(&mut g, 0, "Mourner's Surprise");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Mercenary").len(), 2);
}

#[test]
fn they_went_this_way_ramps_and_investigates() {
    let mut g = game2();
    let lands = g.permanents(0).count();
    let c = hand(&mut g, 0, "They Went This Way");
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
    assert_eq!(g.permanents(0).count(), lands + 2);
}

#[test]
fn squire_s_devotion_pumps_and_makes_a_vampire() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Squire's Devotion");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!(g.power(b), 3);
    assert!(g.keywords(b).has(Keywords::LIFELINK));
    let v = tokens(&g, 0, "Vampire");
    assert_eq!(v.len(), 1);
    assert!(g.keywords(v[0]).has(Keywords::LIFELINK));
}

// ---- batch 5 ----

fn libs(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].library.len()).collect()
}

#[test]
fn paranoid_delusions_mills_a_far_player_and_ciphers() {
    let mut g = multi(4);
    let before = libs(&g);
    let c = hand(&mut g, 0, "Paranoid Delusions");
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    assert_eq!(libs(&g), vec![before[0], before[1], before[2] - 3, before[3]]);
}

#[test]
fn tiamat_s_fanatics_myriad_attacks_every_other_opponent() {
    let mut g = multi(4);
    let f = put(&mut g, 0, "Tiamat's Fanatics");
    assert_eq!(g.def_of(f).mana_ext.myriad, 1);
    attack_with(&mut g, &[f], 2, yes_or_first);
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.triggered.is_empty()
    });
    assert_eq!(
        life(&g),
        vec![40, 36, 36, 36],
        "the original at seat 2, a copy at each other opponent"
    );
    assert!(
        tokens(&g, 0, "Tiamat's Fanatics").is_empty(),
        "the copies are exiled at end of combat"
    );
}

#[test]
fn mischievous_poltergeist_regenerates_for_life() {
    let mut g = game2();
    let p = put(&mut g, 0, "Mischievous Poltergeist");
    activate(&mut g, p, 0, first);
    assert_eq!(g.players[0].life, 39);
    let w = hand(&mut g, 1, "Wrath of God");
    let _ = w;
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    act(&mut g, Action::Target(obj(p)));
    settle(&mut g);
    assert_eq!(zone(&g, p), Zone::Battlefield, "regenerated");
}

#[test]
fn farideh_s_fireball_hits_its_target_and_rolls() {
    let mut g = multi(4);
    let o = put(&mut g, 2, "Colossus of Akros");
    let c = hand(&mut g, 0, "Farideh's Fireball");
    cast_with(&mut g, c, pick(vec![obj(o)]));
    assert_eq!(g.obj(o).damage, 5);
    let l = life(&g);
    assert!(l == vec![38, 38, 38, 38] || l == vec![40, 38, 38, 38], "{l:?}");
}

#[test]
fn sarpadian_simulacrum_and_power_matrix() {
    let mut g = game2();
    let s = put(&mut g, 0, "Sarpadian Simulacrum");
    let o = put(&mut g, 1, "Colossus of Akros");
    activate(&mut g, s, 0, pick(vec![obj(o)]));
    assert_eq!((zone(&g, s), g.obj(o).damage), (Zone::Graveyard, 4));
    let m = put(&mut g, 0, "Power Matrix");
    let b = put(&mut g, 0, "Grizzly Bears");
    activate(&mut g, m, 0, pick(vec![obj(b)]));
    assert_eq!(g.power(b), 3);
    let k = g.keywords(b);
    assert!(k.has(Keywords::FLYING) && k.has(Keywords::FIRST_STRIKE) && k.has(Keywords::TRAMPLE));
}

#[test]
fn devouring_swarm_eats_a_creature() {
    let mut g = game2();
    let s = put(&mut g, 0, "Devouring Swarm");
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(s, 0, b));
    settle(&mut g);
    assert_eq!((zone(&g, b), g.power(s)), (Zone::Graveyard, 3));
}

#[test]
fn gaea_s_embrace_pumps_and_regenerates() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Gaea's Embrace");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!(g.power(b), 5);
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
    activate(&mut g, c, 0, first);
    murder(&mut g, b, first);
    assert_eq!(zone(&g, b), Zone::Battlefield, "regenerated");
}

#[test]
fn fangren_marauder_gains_when_an_artifact_dies() {
    let mut g = game2();
    put(&mut g, 0, "Fangren Marauder");
    put(&mut g, 0, "Basilica Skullbomb");
    let bomb = named(&g, 0, "Basilica Skullbomb")[0];
    activate(&mut g, bomb, 0, yes_or_first);
    assert_eq!(g.players[0].life, 45);
}

#[test]
fn basilica_skullbomb_pumps_at_sorcery_speed() {
    let mut g = game2();
    let bomb = put(&mut g, 0, "Basilica Skullbomb");
    let b = put(&mut g, 0, "Grizzly Bears");
    let h = hand_len(&g, 0);
    activate(&mut g, bomb, 1, pick(vec![obj(b)]));
    assert_eq!(g.power(b), 4);
    assert!(g.keywords(b).has(Keywords::FLYING));
    assert_eq!(hand_len(&g, 0), h + 1);
    assert!(g.def_of(bomb).activated[1].sorcery);
}

#[test]
fn aftershock_destroys_and_hurts_you() {
    let mut g = game2();
    let land = put(&mut g, 1, "Forest");
    let c = hand(&mut g, 0, "Aftershock");
    cast_with(&mut g, c, pick(vec![obj(land)]));
    assert_eq!(zone(&g, land), Zone::Graveyard);
    assert_eq!(g.players[0].life, 37);
}

#[test]
fn cragplate_baloth_kicked_gets_four_counters() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Cragplate Baloth");
    act(&mut g, Action::CastKicked(c));
    settle(&mut g);
    assert_eq!(g.obj(c).counters, 4);
    assert!(g.def_of(c).uncounterable);
    let k = g.keywords(c);
    assert!(k.has(Keywords::HEXPROOF) && k.has(Keywords::HASTE));
}

#[test]
fn volcanic_geyser_deals_x() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Volcanic Geyser");
    act(&mut g, Action::CastX(c, 4));
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 40, 36, 40]);
}

#[test]
fn the_dross_pits_cycles_itself() {
    let mut g = game2();
    let p = put(&mut g, 0, "The Dross Pits");
    assert!(g.def_of(p).enters_tapped);
    let h = hand_len(&g, 0);
    activate(&mut g, p, 0, first);
    assert_eq!((zone(&g, p), hand_len(&g, 0)), (Zone::Graveyard, h + 1));
}

#[test]
fn bloodwater_entity_tops_a_spell_and_has_prowess() {
    let mut g = game2();
    let bolt = graveyard(&mut g, 0, "Shock");
    let c = hand(&mut g, 0, "Bloodwater Entity");
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(obj(bolt))) {
            Action::Target(obj(bolt))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.players[0].library.last(), Some(&bolt));
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, pick(vec![Target::Player(1)]));
    assert_eq!(g.power(c), 3);
}

#[test]
fn tempted_by_the_oriq_takes_one_from_each_opponent() {
    let mut g = multi(4);
    let a = put(&mut g, 2, "Grizzly Bears");
    let big = put(&mut g, 3, "Colossus of Akros");
    let b = put(&mut g, 3, "Llanowar Elves");
    let c = hand(&mut g, 0, "Tempted by the Oriq");
    act(&mut g, Action::Cast(c));
    let mut offered = vec![];
    run(&mut g, |g: &Game| {
        let t = object_targets(g);
        offered.extend(t.iter().copied());
        for x in [a, b] {
            if t.contains(&x) {
                return Action::Target(obj(x));
            }
        }
        g.legal_actions()[g.legal_actions().len() - 1]
    });
    assert!(!offered.contains(&big), "mana value 3 or less");
    assert_eq!(
        (g.obj(a).controller, g.obj(b).controller, g.obj(big).controller),
        (0, 0, 3)
    );
}

#[test]
fn divine_offering_destroys_and_gains_its_mana_value() {
    let mut g = game2();
    let a = put(&mut g, 1, "Basilica Skullbomb");
    let c = hand(&mut g, 0, "Divine Offering");
    cast_with(&mut g, c, pick(vec![obj(a)]));
    assert_eq!(zone(&g, a), Zone::Graveyard);
    assert_eq!(g.players[0].life, 41);
}

#[test]
fn dwarven_miner_destroys_only_nonbasic_lands() {
    let mut g = game2();
    let m = put(&mut g, 0, "Dwarven Miner");
    let pits = put(&mut g, 1, "The Dross Pits");
    let forest = named(&g, 1, "Forest")[0];
    act(&mut g, Action::Activate(m, 0));
    let t = object_targets(&g);
    assert!(t.contains(&pits) && !t.contains(&forest));
    act(&mut g, Action::Target(obj(pits)));
    settle(&mut g);
    assert_eq!(zone(&g, pits), Zone::Graveyard);
}

#[test]
fn night_of_souls_betrayal_shrinks_everything() {
    let mut g = game2();
    put(&mut g, 0, "Night of Souls' Betrayal");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let e = put(&mut g, 1, "Llanowar Elves");
    settle(&mut g);
    assert_eq!((g.power(a), g.power(b)), (1, 1));
    let _ = e;
}

#[test]
fn ruins_recluse_grows() {
    let mut g = game2();
    let r = put(&mut g, 0, "Ruins Recluse");
    activate(&mut g, r, 0, first);
    assert_eq!(g.obj(r).counters, 1);
}

#[test]
fn gnaw_to_the_bone_counts_creature_cards() {
    let mut g = game2();
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Llanowar Elves");
    graveyard(&mut g, 0, "Shock");
    let c = hand(&mut g, 0, "Gnaw to the Bone");
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].life, 44);
    assert!(g.def_of(c).flashback.is_some());
}

#[test]
fn map_the_wastes_ramps_and_bolsters() {
    let mut g = game2();
    let b = put(&mut g, 0, "Llanowar Elves");
    let big = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Map the Wastes");
    cast_with(&mut g, c, yes_or_first);
    assert_eq!((g.obj(b).counters, g.obj(big).counters), (1, 0));
}

// ---- batch 6 ----

#[test]
fn hookblade_attaches_and_flies_on_your_turn() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Hookblade");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!(g.power(b), 3);
    assert!(g.keywords(b).has(Keywords::FLYING));
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(b).has(Keywords::FLYING), "only during your turn");
    assert_eq!(g.power(b), 3);
}

#[test]
fn student_of_warfare_levels_up() {
    let mut g = game_with(2, 8);
    let s = put(&mut g, 0, "Student of Warfare");
    assert_eq!(g.power(s), 1);
    assert!(!g.keywords(s).has(Keywords::FIRST_STRIKE) && !g.keywords(s).has(Keywords::DOUBLE_STRIKE));
    activate(&mut g, s, 0, first);
    activate(&mut g, s, 0, first);
    assert_eq!((g.power(s), g.toughness(s)), (3, 3));
    assert!(g.keywords(s).has(Keywords::FIRST_STRIKE) && !g.keywords(s).has(Keywords::DOUBLE_STRIKE));
    for _ in 0..5 {
        activate(&mut g, s, 0, first);
    }
    assert_eq!((g.power(s), g.toughness(s)), (4, 4));
    assert!(g.keywords(s).has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn alpha_status_counts_creatures_sharing_a_type() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Llanowar Elves");
    let c = hand(&mut g, 0, "Alpha Status");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!(g.power(b), 2 + 4, "two other Bears");
}

#[test]
fn prodigal_sorcerer_pings() {
    let mut g = multi(4);
    let p = put(&mut g, 0, "Prodigal Sorcerer");
    activate(&mut g, p, 0, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
}

#[test]
fn eland_umbra_toughens_and_protects() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Eland Umbra");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!(g.toughness(b), 6);
    murder(&mut g, b, first);
    assert_eq!((zone(&g, b), zone(&g, c)), (Zone::Battlefield, Zone::Graveyard));
}

#[test]
fn hexgold_halberd_makes_and_equips_a_rebel() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Hexgold Halberd");
    cast_with(&mut g, c, first);
    let r = tokens(&g, 0, "Rebel");
    assert_eq!(r.len(), 1);
    assert!(g.keywords(r[0]).has(Keywords::FIRST_STRIKE) && g.keywords(r[0]).has(Keywords::TRAMPLE));
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(r[0]).has(Keywords::FIRST_STRIKE));
}

#[test]
fn cacophodon_untaps_a_permanent_when_hurt() {
    let mut g = game2();
    let c = put(&mut g, 0, "Cacophodon");
    let ring = put(&mut g, 0, "Sol Ring");
    g.objects[ring.0 as usize].tapped = true;
    let shock = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(shock));
    act(&mut g, Action::Target(obj(c)));
    run(&mut g, pick(vec![obj(ring)]));
    assert!(!g.obj(ring).tapped);
}

#[test]
fn disowned_ancestor_outlasts() {
    let mut g = game2();
    let a = put(&mut g, 0, "Disowned Ancestor");
    activate(&mut g, a, 0, first);
    assert_eq!(g.obj(a).counters, 1);
    assert!(g.obj(a).tapped);
}

#[test]
fn placid_rottentail_renews_from_the_graveyard() {
    let mut g = game2();
    let r = graveyard(&mut g, 0, "Placid Rottentail");
    let b = put(&mut g, 0, "Grizzly Bears");
    activate(&mut g, r, 0, pick(vec![obj(b)]));
    assert_eq!((zone(&g, r), g.obj(b).counters), (Zone::Exile, 2));
}

#[test]
fn blighted_fen_makes_a_far_opponent_sacrifice() {
    let mut g = multi(4);
    let f = put(&mut g, 0, "Blighted Fen");
    let b = put(&mut g, 2, "Grizzly Bears");
    let near = put(&mut g, 1, "Grizzly Bears");
    activate(&mut g, f, 0, pick(vec![Target::Player(2)]));
    assert_eq!(
        (zone(&g, b), zone(&g, near), zone(&g, f)),
        (Zone::Graveyard, Zone::Battlefield, Zone::Graveyard)
    );
}

#[test]
fn implement_of_improvement_gains_and_draws() {
    let mut g = game2();
    let i = put(&mut g, 0, "Implement of Improvement");
    let h = hand_len(&g, 0);
    activate(&mut g, i, 0, first);
    assert_eq!((g.players[0].life, hand_len(&g, 0)), (42, h + 1));
}

#[test]
fn bolt_hound_pumps_the_others() {
    let mut g = game2();
    let h = put(&mut g, 0, "Bolt Hound");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[h], 1, first);
    assert_eq!((g.power(h), g.power(b)), (2, 3));
}

#[test]
fn ghoultree_costs_less_per_creature_card() {
    let g = game2();
    assert!(g.defs[cid("Ghoultree")].reduction.is_some());
    supported("Ghoultree");
}

#[test]
fn intrepid_rabbit_pumps_one_of_yours() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Intrepid Rabbit");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!(g.power(b), 3);
    assert!(g.def_of(c).offspring.is_some());
}

#[test]
fn flight_spellbomb_grants_flying_and_may_draw() {
    let mut g = game2();
    let s = put(&mut g, 0, "Flight Spellbomb");
    let b = put(&mut g, 0, "Grizzly Bears");
    let h = hand_len(&g, 0);
    activate(&mut g, s, 0, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(obj(b))) {
            Action::Target(obj(b))
        } else {
            yes_or_first(g)
        }
    });
    assert!(g.keywords(b).has(Keywords::FLYING));
    assert_eq!(hand_len(&g, 0), h + 1);
    let s = put(&mut g, 0, "Flight Spellbomb");
    activate(&mut g, s, 0, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(obj(b))) {
            Action::Target(obj(b))
        } else {
            no_or_first(g)
        }
    });
    assert_eq!(hand_len(&g, 0), h + 1, "declined");
}

#[test]
fn westgate_regent_grows_by_the_damage() {
    let mut g = multi(4);
    let w = put(&mut g, 0, "Westgate Regent");
    attack_with(&mut g, &[w], 2, first);
    finish_combat(&mut g);
    assert_eq!(life(&g), vec![40, 40, 36, 40]);
    assert_eq!(g.obj(w).counters, 4);
    assert!(g.def_of(w).ward_discard);
}

#[test]
fn memory_drain_counters_and_scries() {
    let mut g = game2();
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Memory Drain");
    act(&mut g, Action::Cast(bears));
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(bears)));
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
}

#[test]
fn eriette_s_tempting_apple_borrows_then_drains_a_far_opponent() {
    let mut g = multi(4);
    let o = put(&mut g, 2, "Grizzly Bears");
    g.objects[o.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Eriette's Tempting Apple");
    cast_with(&mut g, c, pick(vec![obj(o)]));
    assert_eq!(g.obj(o).controller, 0);
    assert!(!g.obj(o).tapped && g.keywords(o).has(Keywords::HASTE));
    activate(&mut g, c, 1, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
}

#[test]
fn biting_rain_shrinks_everyone() {
    let mut g = game2();
    let a = put(&mut g, 0, "Colossus of Akros");
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Biting Rain");
    cast_with(&mut g, c, first);
    assert_eq!(zone(&g, b), Zone::Graveyard);
    assert_eq!(g.power(a), g.def_of(a).power - 2);
    assert!(g.def_of(c).mana_ext.madness.is_some());
}

#[test]
fn firebolt_and_dream_twist_have_flashback() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Firebolt");
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    assert!(g.def_of(c).flashback.is_some());
    let before = libs(&g);
    let c = hand(&mut g, 0, "Dream Twist");
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    assert_eq!(libs(&g), vec![before[0], before[1], before[2] - 3, before[3]]);
    assert!(g.def_of(c).flashback.is_some());
}

#[test]
fn infernal_rebirth_returns_two_creature_cards() {
    let mut g = game2();
    let a = graveyard(&mut g, 0, "Grizzly Bears");
    let b = graveyard(&mut g, 0, "Llanowar Elves");
    let c = hand(&mut g, 0, "Infernal Rebirth");
    cast_with(&mut g, c, pick(vec![obj(a), obj(b)]));
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Hand, Zone::Hand));
}

#[test]
fn guided_strike_and_battlefield_promotion() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Guided Strike");
    let h = hand_len(&g, 0);
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!((g.power(b), hand_len(&g, 0)), (3, h));
    assert!(g.keywords(b).has(Keywords::FIRST_STRIKE));
    let c = hand(&mut g, 0, "Battlefield Promotion");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!((g.obj(b).counters, g.players[0].life), (1, 42));
}

#[test]
fn okiba_gang_shinobi_makes_a_far_player_discard_two() {
    let mut g = multi(4);
    let s = put(&mut g, 0, "Okiba-Gang Shinobi");
    let h = hand_len(&g, 2);
    attack_with(&mut g, &[s], 2, first);
    finish_combat(&mut g);
    assert_eq!(hand_len(&g, 2), h.saturating_sub(2));
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
}

#[test]
fn gloomfang_mauler_backs_up_another_creature() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Gloomfang Mauler");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!(g.obj(b).counters, 2);
    assert!(g.keywords(b).has(Keywords::MENACE));
}

#[test]
fn hermetic_study_grants_a_ping() {
    let mut g = multi(4);
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Hermetic Study");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    activate(&mut g, c, 0, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
    assert!(g.obj(b).tapped);
}

#[test]
fn rabbit_response_scries_only_with_a_rabbit() {
    let mut g = game_with(2, 8);
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Rabbit Response");
    let mut asked = false;
    cast_with(&mut g, c, |g: &Game| {
        asked |= g.decision.is_some();
        first(g)
    });
    assert!(!asked);
    assert_eq!(g.power(b), 4);
    put(&mut g, 0, "Intrepid Rabbit");
    let c = hand(&mut g, 0, "Rabbit Response");
    let mut asked = false;
    cast_with(&mut g, c, |g: &Game| {
        asked |= g.decision.is_some();
        first(g)
    });
    assert!(asked, "scry 2");
}

#[test]
fn goblin_morningstar_makes_a_goblin_and_sometimes_equips_it() {
    let mut g = game_with(2, 8);
    let (mut attached, mut loose) = (0, 0);
    for _ in 0..8 {
        let c = hand(&mut g, 0, "Goblin Morningstar");
        let before = tokens(&g, 0, "Goblin").len();
        cast_with(&mut g, c, first);
        let gob = tokens(&g, 0, "Goblin");
        assert_eq!(gob.len(), before + 1);
        let new = *gob
            .iter()
            .find(|&&x| g.power(x) >= 1 && g.obj(x).attached_to.is_none())
            .unwrap_or(&gob[gob.len() - 1]);
        let _ = new;
        match g.obj(c).attached_to.map(|a| a.0) {
            Some(x) => {
                attached += 1;
                assert!(gob.contains(&x));
                assert_eq!(g.power(x), 2);
                assert!(g.keywords(x).has(Keywords::TRAMPLE));
            }
            None => loose += 1,
        }
    }
    assert!(
        attached > 0 && loose > 0,
        "both rows: {attached} attached, {loose} not"
    );
}

// ---- every lane card ----

#[test]
fn every_lane_w5_aa_card_is_supported() {
    // Already supported, keyword lines or vanilla (no script): Kessig Recluse, Rustwing Falcon, Sedge Scorpion, Sokka, Wolf Cove's Protector, Sunblade Angel.
    // Parked, one line per card:
    // Abolish: [needs:cost] alternative cost "discard a Plains card".
    // Akroan Crusader: [needs:token=1/1 red Soldier creature token with haste] (heroic exists).
    // Altaïr Ibn-La'Ahad: [needs:counters][needs:copy] memory counters on exiled cards; tapped-and-attacking token copies of each.
    // Ambitious Assault: [needs:branch] draw if you control a modified creature.
    // Ancient Lumberknot: [needs:other] creatures you control with toughness greater than power assign combat damage equal to toughness (only an Aura-host version exists).
    // Angel of Deliverance: [needs:other] delirium (core-w5-small has it, not in cards-w5) on a deals-damage trigger.
    // Anje, Maid of Dishonor: [needs:keyword-trigger][needs:cost] "Anje and/or one or more other Vampires enter" once each turn; "sacrifice another creature or a Blood token" cost.
    // Arbiter of the Ideal: [needs:counters][needs:other] inspired; manifestation counter; the permanent becomes an enchantment.
    // Ashnod, Flesh Mechanist: [needs:token=3/3 colorless Zombie artifact creature token] (the attack trigger's tapped Powerstone is fine).
    // Astral Slide: [needs:keyword-trigger] "whenever a player cycles a card".
    // Aven Sunstriker: [needs:other] megamorph (morph with a +1/+1 counter when turned face up).
    // Awaken the Erstwhile: [needs:count] each player discards their hand, then creates that many 2/2 black Zombies.
    // Ballot Broker: [needs:other][needs:multiplayer] vote an additional time while voting.
    // Barge In: [needs:other] each attacking non-Human creature gains trample until end of turn.
    // Battering Sliver: [needs:other] "All Sliver creatures" scope (LpJSubtypeCreatures) misses changelings.
    // Battlefield Thaumaturge: [needs:cost] instants and sorceries cost {1} less per creature they target; heroic hexproof.
    // Blood Petal Celebrant: [needs:other] first strike as long as it's attacking.
    // Brago's Representative: [needs:other][needs:multiplayer] an additional vote while voting.
    // Break Down the Door: [needs:other] manifest dread mode.
    // Brood of Cockroaches: [needs:other] at the next end step after it dies, lose 1 life and return it to hand.
    // Brotherhood Spy: [needs:branch] begin-combat pump and unblockable only if you control a legendary Assassin.
    // Burnout: [needs:branch] counter target instant spell only if it's blue.
    // Candletrap: [needs:other] prevent all combat damage dealt by enchanted creature; coven activation condition.
    // Chance-Met Elves: [needs:keyword-trigger] "whenever you scry" once each turn (YouScryOrSurveil also fires on surveil).
    // Coffin Queen: [needs:other] may choose not to untap; exile the creature when Coffin Queen untaps or you lose control of it.
    // Collected Company: [needs:other] look at six, put up to two creature cards with mana value 3 or less onto the battlefield.
    // Concealing Curtains // Revealing Eye: [needs:branch] "when this transforms into Revealing Eye": you may choose a nonland card; if you do, they discard it, then draw.
    // Cruel Reality: [needs:other] enchanted player's upkeep: sacrifice a creature or planeswalker, else lose 5 life.
    // Curious Forager: [needs:cost] "you may forage. When you do, return target permanent card" (forage as an optional trigger cost with a reflexive target).
    // Dack's Duplicate: [needs:copy] enter as a copy with haste and dethrone.
    // Dakra Mystic: [needs:branch][needs:multiplayer] each player reveals the top card; you may mill them all, else each player draws.
    // Definitely Not a Turtle: [needs:other] look-at-top pick for "a land or legendary Turtle card".
    // Delver of Secrets // Insectile Aberration: [needs:other] reveal the top card at upkeep; transform if it's an instant or sorcery.
    // Demonic Taskmaster: [needs:other] mandatory "sacrifice a creature other than this creature" at upkeep (no sacrifice-another-creature effect).
    // Depopulate: [needs:branch][needs:multiplayer] each player who controls a multicolored creature draws a card.
    // Diamond Knight: [needs:keyword-trigger] "whenever you cast a spell of the chosen color".
    // Dingus Staff: [needs:other] damage to the dying creature's controller (last known).
    // Distract the Guards: [needs:token=1/1 white Human Rogue creature token] (freerunning exists).
    // Disturbing Mirth: [needs:other] manifest dread (only Zimone's first-else-turn-face-up effect exists); "when you sacrifice this enchantment".
    // Divest: [needs:other] you choose an artifact or creature card from their hand (ChooseDiscard picks any nonland card).
    // Diviner's Wand: [needs:other] equipment granting a draw-trigger pump and "{4}: Draw a card"; attach when a Wizard enters.
    // Drain Life: [needs:cost] spend only black mana on X; life gain capped by the target's life, loyalty or toughness.
    // Drannith Healer: [needs:keyword-trigger] "whenever you cycle another card".
    // Dregscape Sliver: [needs:zone-cast] Sliver creature cards in your graveyard have unearth {2}.
    // Drider: [needs:token=2/1 black Spider creature token with reach and menace]
    // Druid's Call: [needs:other] when enchanted creature is dealt damage, its controller creates that many Squirrels.
    // Duergar Mine-Captain: [needs:cost] {Q} (untap symbol).
    // Edgewall Inn: [needs:other] target "card that has an Adventure" filter.
    // Escape Detection: [needs:cost] freerunning alternative cost "return a blue creature you control to its owner's hand".
    // Ever After: [needs:other] returned creatures become black Zombies; the spell goes to the bottom of the library.
    // Ezio, Brash Novice: [needs:counters] "two or more counters" (any kind) for first strike and the Assassin type.
    // Falkenrath Forebear: [needs:cost][needs:zone-cast] "{B}, Sacrifice two Blood tokens: Return this card from your graveyard to the battlefield".
    // Fiendslayer Paladin: [needs:other] can't be the target of black or red spells your opponents control.
    // Frost Augur: [needs:other] snow mana cost {S} and "if it's a snow card".
    // Ghen, Arcanum Weaver: [needs:cost] "sacrifice an enchantment" activation cost.
    // Gibbering Fiend: [needs:other] delirium upkeep trigger (core-w5-small has delirium, not in cards-w5).
    // Glittering Frost: [needs:other] enchanted land is snow (and extra mana on tap).
    // Glowcap Lantern: [needs:other] explore on attack (explore core bug) and look at the top card any time.
    // Grafted Growth: [needs:other] "target creature or Vehicle you control" (one filter can't take noncreature Vehicles too).
    // Grolnok, the Omnivore: [needs:counters][needs:zone-cast] croak counters; play lands and cast spells from exile.
    // Guardian of the Gateless: [needs:other] can block any number of creatures; +1/+1 for each creature it's blocking.
    // Hazardroot Herbalist: [needs:branch] deathtouch only if that creature is a token.
    // Heartflame Duelist // Heartflame Slash: [needs:other] instant and sorcery spells you control have lifelink.
    // Hidetsugu, Devouring Chaos: [needs:branch] "when you exile a nonland card this way" damage equal to its mana value (reflexive on the exiled card).
    // Icebreaker Kraken: [needs:cost][needs:other] affinity for snow lands; "return three snow lands you control" cost; artifacts and creatures don't untap during that player's next untap step.
    // Into the Fire: [needs:choice] put any number of cards from your hand on the bottom, then draw that many plus one.
    // Kemba, Kha Enduring: [needs:other] attach up to one target Equipment you control to the entering Cat.
    // Lakeside Shack: [needs:other] enters tapped unless a player has 13 or less life (core-w5-small has it, not in cards-w5).
    // Lord of the Pit: [needs:other] mandatory "sacrifice a creature other than this creature", else 7 damage to you.
    // Magmatic Channeler: [needs:choice] exile the top two, choose one to play; +3/+1 with four or more instants and sorceries in your graveyard.
    // Mana Severance: [needs:choice] search for any number of land cards and exile them.
    // Manic Scribe: [needs:other] delirium upkeep trigger (core-w5-small).
    // Mark of Asylum: [needs:other] prevent all noncombat damage to creatures you control.
    // Metamorphic Alteration: [needs:copy] enchanted creature is a copy of a chosen creature.
    // Mind Slash: [needs:other] you choose any card from their hand, lands included (ChooseDiscard offers nonland cards only).
    // Miriam, Herd Whisperer: [needs:other] Mounts and Vehicles you control have hexproof during your turn; "a Mount or Vehicle you control attacks" trigger.
    // Morgul-Knife Wound: [needs:other] granted "At the beginning of your upkeep, exile this creature unless you pay 2 life" on the enchanted creature.
    // Neglected Manor: [needs:other] enters tapped unless a player has 13 or less life (core-w5-small has it, not in cards-w5).
    // No Escape: [needs:other] "creature or planeswalker spell" target filter (spell_artifact_creature_or_planeswalker includes artifacts).
    // No Witnesses: [needs:branch][needs:multiplayer] each player who controls the most creatures investigates.
    // Norika Yamazaki, the Poet: [needs:zone-cast][needs:keyword-trigger] a Samurai or Warrior attacks alone; may cast target enchantment card from your graveyard this turn.
    // Oathkeeper, Takeno's Daisho: [needs:other] return the dying equipped Samurai card; exile equipped creature when this goes to a graveyard.
    // Origin of the Hidden Ones: [needs:token=1/1 black Assassin creature token with menace][needs:multiplayer] chapter III's tapped-and-attacking tokens (the engine picks whom they attack).
    // Overwhelming Splendor: [needs:other] Curse: enchanted player's creatures lose all abilities and are 1/1; can't activate non-mana abilities.
    // Patchwork Beastie: [needs:other] delirium (core-w5-small).
    // Plague Nurse: [needs:other] other creatures with toxic gain toxic 1 (toxic adds up) until end of turn, once each turn.
    // Pox: [needs:count] a third of life, hand, creatures and lands, rounded up.
    // Provisions Merchant: [needs:branch][needs:cost] "you may sacrifice a Food. If you do, attacking creatures get +1/+1 and gain trample" (no may-sacrifice-a-Food act).
    // Pyrotechnic Performer: [needs:keyword-trigger] "this creature or another creature you control is turned face up" (When::TurnedFaceUp is this creature only).
    // Quest for the Gravelord: [needs:token=5/5 black Zombie Giant creature token] (quest counters exist).
    // Rakish Crew: [needs:keyword-trigger] "whenever an outlaw you control dies" (five subtypes, one trigger).
    // Rem Karolus, Stalwart Slayer: [needs:other] prevent spell damage to you and your other permanents; spell damage to opponents and their permanents +1.
    // Revenge of the Hunted: [needs:other] miracle; all creatures able to block it do so.
    // Ride Down: [needs:other] creatures blocked by the destroyed blocker gain trample.
    // Rite of Belzenlok: [needs:token=0/1 black Cleric creature token][needs:token=6/6 black Demon creature token with flying, trample, and "At the beginning of your upkeep, sacrifice another creature. If you can't, this token deals 6 damage to you."]
    // Scion of Darkness: [needs:multiplayer] target creature card from the damaged player's graveyard.
    // Shackles of Treachery: [needs:other] the borrowed creature gains "whenever this creature deals damage, destroy target Equipment attached to it".
    // Silverfur Partisan: [needs:keyword-trigger] "a Wolf or Werewolf you control becomes the target of an instant or sorcery spell".
    // Snaremaster Sprite: [needs:branch] "you may pay {2}. When you do, tap target creature" (reflexive: target chosen after paying).
    // Spectral Sliver: [needs:other] "All Sliver creatures" scope misses changelings.
    // Sporoloth Ancient: [needs:counters] spore counters removed as a granted ability cost on each creature you control.
    // Stonework Packbeast: [needs:other] "{2}: Add one mana of any color" (paid mana ability) and the extra creature types.
    // Subterranean Schooner: [needs:other] target creature that crewed it this turn explores (explore core bug).
    // Syr Carah, the Bold: [needs:keyword-trigger] "Syr Carah or an instant or sorcery spell you control deals damage to a player".
    // Tawnos, the Toymaker: [needs:copy] copy a Beast or Bird creature spell, the copy is also an artifact.
    // That's Rough Buddy: [needs:branch] two counters instead if a creature left the battlefield under your control this turn.
    // The Monumental Facade: [needs:counters] oil counters.
    // Thermal Flux: [needs:other] a permanent becomes snow / isn't snow until end of turn.
    // Thief of Hope: [needs:other] soulshift (dies: may return target Spirit card with mana value 2 or less from your graveyard to your hand).
    // Thran Spider: [needs:other] tapped Powerstone for the target opponent (TokensTapped is yours only).
    // Throne of Empires: [needs:branch] five tokens instead if you control Crown of Empires and Scepter of Empires.
    // Tidal Warrior: [needs:other] target land becomes an Island until end of turn.
    // Topple the Statue: [needs:branch] destroy it if it's an artifact (no slot-is-artifact condition).
    // Under the Skin: [needs:choice] manifest dread plus "you may return a permanent card from your graveyard" chosen on resolution (no target).
    // Uphill Battle: [needs:other] only creatures played (cast) by opponents enter tapped.
    // Wanda's Vision: [needs:zone-cast] exile until a nonland card, may cast it free (second-spell trigger).
    // Wildest Dreams: [needs:count] X targets.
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
