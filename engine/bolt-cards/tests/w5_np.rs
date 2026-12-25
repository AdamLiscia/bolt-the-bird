//! Cards push 5, lane NP: never-parked cards (src/scripts/w5_np.rs). Helpers from handoff/push4/test_helpers.rs.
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

fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn tap(g: &mut Game, id: ObjId) {
    g.objects[id.0 as usize].tapped = true;
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn lib_len(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

fn equip_to(g: &mut Game, eq: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[eq.0 as usize].attached_to = Some((to, zcc));
}

/// Answers with the first of `want` that's legal (else the first legal action).
fn prefer(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn at(id: ObjId) -> Action {
    Action::Target(obj(id))
}

fn player(p: usize) -> Action {
    Action::Target(Target::Player(p))
}

/// Seat `p` casts Divination (draws two).
fn divination(g: &mut Game) {
    let c = hand(g, 0, "Divination");
    cast_with(g, c, first);
}

// ---- Batch 1 ----

#[test]
fn gods_willing_gives_protection_from_the_chosen_color_and_scries() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Gods Willing");
    top(&mut g, 0, "Serra Angel");
    act(&mut g, Action::Cast(c));
    let mut decisions = 0;
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&at(bears)) {
            return at(bears);
        }
        if l.contains(&Action::Mode(2)) {
            return Action::Mode(2);
        }
        decisions += 1;
        if l.contains(&Action::Yes) {
            Action::Yes
        } else {
            l[0]
        }
    });
    assert!(g.protection(bears)[2], "protection from black");
    assert!(decisions > 0, "scry 1 asks");
}

#[test]
fn crystal_grotto_scries_on_entering_and_filters_mana() {
    let mut g = game_with(2, 0);
    let c = hand(&mut g, 0, "Crystal Grotto");
    act(&mut g, Action::PlayLand(c));
    let mut asked = false;
    run(&mut g, |g| {
        asked = true;
        first(g)
    });
    assert!(asked, "scry 1 asks");
    let ring = hand(&mut g, 0, "Sol Ring");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    assert!(g.legal_actions().contains(&Action::Cast(ring)), "colorless");
    assert!(
        !g.legal_actions().contains(&Action::Cast(bolt)),
        "no mana to filter"
    );
    put(&mut g, 0, "Plains");
    assert!(g.legal_actions().contains(&Action::Cast(bolt)), "filtered to red");
}

#[test]
fn efficient_construction_makes_a_thopter_per_artifact_spell() {
    let mut g = game2();
    put(&mut g, 0, "Efficient Construction");
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, first);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    let t = tokens(&g, 0, "Thopter");
    assert_eq!(t.len(), 1);
    assert!(g.keywords(t[0]).has(Keywords::FLYING));
}

#[test]
fn captivating_cave_sacrifices_for_two_counters() {
    let mut g = game2();
    let cave = put(&mut g, 0, "Captivating Cave");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(cave, 0));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!(g.obj(bears).counters, 2);
    assert_eq!(zone(&g, cave), Zone::Graveyard);
}

#[test]
fn selfless_savior_gives_another_creature_indestructible() {
    let mut g = game2();
    let s = put(&mut g, 0, "Selfless Savior");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(s, 0));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered = object_targets(g);
        at(bears)
    });
    assert!(!offered.contains(&s), "another creature");
    assert!(g.keywords(bears).has(Keywords::INDESTRUCTIBLE));
    assert_eq!(zone(&g, s), Zone::Graveyard);
}

#[test]
fn workshop_assistant_returns_an_artifact_card_when_it_dies() {
    let mut g = game2();
    let w = put(&mut g, 0, "Workshop Assistant");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![obj(w), obj(ring)]));
    assert_eq!(zone(&g, w), Zone::Graveyard);
    assert_eq!(zone(&g, ring), Zone::Hand);
}

#[test]
fn mist_cloaked_herald_cant_be_blocked() {
    let mut g = game2();
    let h = put(&mut g, 0, "Mist-Cloaked Herald");
    assert!(g.keywords(h).has(Keywords::UNBLOCKABLE));
}

#[test]
fn ajanis_welcome_and_lifecreed_duo_gain_on_creatures_entering() {
    let mut g = game2();
    put(&mut g, 0, "Ajani's Welcome");
    let duo = hand(&mut g, 0, "Lifecreed Duo");
    cast_with(&mut g, duo, first);
    assert_eq!(life(&g), vec![41, 40], "the Duo itself: only the Welcome");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(life(&g), vec![43, 40]);
    let theirs = hand(&mut g, 1, "Grizzly Bears");
    g.move_card(theirs, Zone::Battlefield);
    settle(&mut g);
    assert_eq!(life(&g), vec![43, 40], "not an opponent's creature");
}

#[test]
fn collectors_vault_loots_and_makes_a_treasure() {
    let mut g = game2();
    let v = put(&mut g, 0, "Collector's Vault");
    hand(&mut g, 0, "Grizzly Bears");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(v, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n);
    assert_eq!(g.players[0].graveyard.len(), 1);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn invigorating_surge_puts_a_counter_then_doubles() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].counters = 2;
    let c = hand(&mut g, 0, "Invigorating Surge");
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    assert_eq!(g.obj(bears).counters, 6);
}

#[test]
fn deliberate_scries_two_and_draws() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Deliberate");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn leyline_of_hope_adds_one_to_life_gain_and_pumps_at_seven_over() {
    let mut g = game2();
    let l = put(&mut g, 0, "Leyline of Hope");
    assert!(g.def_of(l).leyline);
    put(&mut g, 0, "Ajani's Welcome");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(life(&g)[0], 42, "1 + 1");
    assert_eq!((g.power(bears), g.toughness(bears)), (2, 2));
    g.players[0].life = 47;
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 4));
}

#[test]
fn lyla_puts_a_counter_per_card_drawn() {
    let mut g = game2();
    put(&mut g, 0, "Lyla, Holographic Assistant");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Divination");
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    assert_eq!(g.obj(bears).counters, 2, "any target creature");
}

#[test]
fn elderfang_disciple_makes_each_opponent_discard() {
    let mut g = multi(4);
    let before: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    let c = hand(&mut g, 0, "Elderfang Disciple");
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), before[0]);
    for p in 1..4 {
        assert_eq!(hand_len(&g, p), before[p] - 1, "seat {p}");
        assert_eq!(g.players[p].graveyard.len(), 1, "seat {p}");
    }
}

#[test]
fn rogues_gloves_may_draw_on_hitting_a_player() {
    let mut g = multi(4);
    let gl = put(&mut g, 0, "Rogue's Gloves");
    let bears = put(&mut g, 0, "Grizzly Bears");
    equip_to(&mut g, gl, bears);
    let n = hand_len(&g, 0);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(bears, 2));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn rogues_gloves_draw_is_optional() {
    let mut g = game2();
    let gl = put(&mut g, 0, "Rogue's Gloves");
    let bears = put(&mut g, 0, "Grizzly Bears");
    equip_to(&mut g, gl, bears);
    let n = hand_len(&g, 0);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 200);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => no_or_first(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn charmed_sleep_taps_and_keeps_it_tapped() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Charmed Sleep");
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    assert!(g.obj(bears).tapped);
    turn_of(&mut g, 4, 1);
    assert!(g.obj(bears).tapped, "doesn't untap");
}

#[test]
fn flame_lash_deals_four() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Flame Lash");
    cast_with(&mut g, c, pick(vec![obj(angel)]));
    assert_eq!(zone(&g, angel), Zone::Graveyard);
    let c = hand(&mut g, 0, "Flame Lash");
    cast_with(&mut g, c, prefer(vec![player(1)]));
    assert_eq!(life(&g), vec![40, 36]);
}

#[test]
fn rumbling_rockslide_deals_damage_equal_to_your_lands() {
    let mut g = game_with(2, 1);
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let c = hand(&mut g, 0, "Rumbling Rockslide");
    cast_with(&mut g, c, pick(vec![obj(dragon)]));
    assert_eq!(
        zone(&g, dragon),
        Zone::Graveyard,
        "5 damage to a 5/5 Dragon kills it"
    );
}

#[test]
fn honest_rutstein_returns_a_creature_card_and_discounts_creatures() {
    let mut g = game2();
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Honest Rutstein");
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    assert_eq!(zone(&g, bears), Zone::Hand);
    // Only one untapped land left: Grizzly Bears ({1}{G}) costs {G}.
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    let forest = lands
        .iter()
        .copied()
        .find(|&x| g.def_of(x).name == "Forest")
        .unwrap();
    for x in lands {
        g.objects[x.0 as usize].tapped = x != forest;
    }
    assert!(g.legal_actions().contains(&Action::Cast(bears)));
}

#[test]
fn royal_assassin_destroys_only_tapped_creatures() {
    let mut g = game2();
    let r = put(&mut g, 0, "Royal Assassin");
    let tapped = put(&mut g, 1, "Grizzly Bears");
    let untapped = put(&mut g, 1, "Grizzly Bears");
    tap(&mut g, tapped);
    act(&mut g, Action::Activate(r, 0));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered = object_targets(g);
        at(tapped)
    });
    assert!(!offered.contains(&untapped));
    assert_eq!(zone(&g, tapped), Zone::Graveyard);
}

#[test]
fn psychic_corrosion_mills_each_opponent_two_per_draw() {
    let mut g = multi(4);
    put(&mut g, 0, "Psychic Corrosion");
    let before: Vec<usize> = (0..4).map(|p| lib_len(&g, p)).collect();
    divination(&mut g);
    assert_eq!(lib_len(&g, 0), before[0] - 2);
    for p in 1..4 {
        assert_eq!(lib_len(&g, p), before[p] - 4, "seat {p}");
    }
}

#[test]
fn songs_of_the_damned_adds_black_per_creature_card() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Swamp");
    for _ in 0..3 {
        graveyard(&mut g, 0, "Grizzly Bears");
    }
    graveyard(&mut g, 0, "Sol Ring");
    let c = hand(&mut g, 0, "Songs of the Damned");
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    let pool = &g.players[0].pool;
    assert_eq!(pool.len(), 3);
    assert!(pool
        .iter()
        .all(|m| m.colors == [false, false, true, false, false] && !m.colorless));
    let ra = hand(&mut g, 0, "Royal Assassin");
    assert!(
        g.legal_actions().contains(&Action::Cast(ra)),
        "Royal Assassin from the pool"
    );
}

#[test]
fn flow_of_knowledge_draws_per_island_then_discards_two() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Flow of Knowledge");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    // Cast (-1), five Islands (+5), discard two (-2).
    assert_eq!(hand_len(&g, 0), n + 2);
}

#[test]
fn murderous_redcap_deals_its_power_and_persists() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Murderous Redcap");
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, at(c));
    run(&mut g, prefer(vec![player(1)]));
    let back = named(&g, 0, "Murderous Redcap");
    assert_eq!(back.len(), 1, "persist");
    assert_eq!(g.power(back[0]), 1);
    assert_eq!(life(&g), vec![40, 39], "1 damage on its return");
}

#[test]
fn mass_calcify_spares_white_creatures() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Mass Calcify");
    cast_with(&mut g, c, first);
    assert_eq!(zone(&g, angel), Zone::Battlefield);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(zone(&g, mine), Zone::Graveyard);
}

// ---- Batch 2 ----

#[test]
fn supernatural_stamina_returns_the_creature_tapped() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Supernatural Stamina");
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    assert_eq!(g.power(bears), 4);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![obj(bears)]));
    let back = named(&g, 0, "Grizzly Bears");
    assert_eq!(back.len(), 1);
    assert!(g.obj(back[0]).tapped);
}

#[test]
fn thran_power_suit_counts_auras_and_equipment() {
    let mut g = game2();
    let suit = put(&mut g, 0, "Thran Power Suit");
    let bears = put(&mut g, 0, "Grizzly Bears");
    equip_to(&mut g, suit, bears);
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 3));
    let gloves = put(&mut g, 0, "Rogue's Gloves");
    equip_to(&mut g, gloves, bears);
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 4));
    ward_two_counters_unpaid(&mut g, bears);
}

/// Seat 1 Bolts `id` on its turn and declines to pay ward {2}: the Bolt is countered.
fn ward_two_counters_unpaid(g: &mut Game, id: ObjId) {
    turn_of(g, 4, 1);
    let bolt = hand(g, 1, "Lightning Bolt");
    act(g, Action::Cast(bolt));
    run(g, |g| {
        let l = g.legal_actions();
        if l.contains(&at(id)) {
            at(id)
        } else {
            no_or_first(g)
        }
    });
    assert_eq!(zone(g, id), Zone::Battlefield, "ward countered the Bolt");
    assert_eq!(zone(g, bolt), Zone::Graveyard);
}

#[test]
fn brotherhood_regalia_makes_an_unblockable_assassin_and_equips_legends_cheaply() {
    let mut g = game2();
    let r = put(&mut g, 0, "Brotherhood Regalia");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let legend = put(&mut g, 0, "Bello, Bard of the Brambles");
    act(&mut g, Action::Activate(r, 0));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered = object_targets(g);
        at(legend)
    });
    assert!(!offered.contains(&bears), "legendary only");
    assert!(g.has_subtype(legend, "Assassin"));
    assert!(g.keywords(legend).has(Keywords::UNBLOCKABLE));
    assert!(!g.has_subtype(bears, "Assassin"));
    ward_two_counters_unpaid(&mut g, legend);
}

#[test]
fn diamond_pick_axe_makes_treasure_on_attack() {
    let mut g = game2();
    let axe = put(&mut g, 0, "Diamond Pick-Axe");
    let bears = put(&mut g, 0, "Grizzly Bears");
    equip_to(&mut g, axe, bears);
    assert_eq!(g.power(bears), 3);
    assert!(g.keywords(axe).has(Keywords::INDESTRUCTIBLE));
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn gloin_makes_one_treasure_a_turn_and_goads() {
    let mut g = game2();
    let gl = put(&mut g, 0, "Glóin, Dwarf Emissary");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    for name in ["Sol Ring", "Ornithopter"] {
        let c = hand(&mut g, 0, name);
        cast_with(&mut g, c, first);
    }
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1, "once each turn");
    let t = tokens(&g, 0, "Treasure")[0];
    act(&mut g, Action::ActivateWith(gl, 0, t));
    run(&mut g, pick(vec![obj(theirs)]));
    assert!(g.is_goaded(theirs));
    assert_eq!(tokens(&g, 0, "Treasure").len(), 0);
}

#[test]
fn ioreth_untaps_a_permanent_or_two_legends() {
    let mut g = game2();
    let i = put(&mut g, 0, "Ioreth of the Healing House");
    let a = put(&mut g, 0, "Bello, Bard of the Brambles");
    let b = put(&mut g, 0, "Ms. Bumbleflower");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Island");
    for x in [a, b, bears, theirs] {
        tap(&mut g, x);
    }
    act(&mut g, Action::Activate(i, 0));
    run(&mut g, pick(vec![obj(theirs)]));
    assert!(!g.obj(theirs).tapped, "another target permanent, anyone's");
    g.objects[i.0 as usize].tapped = false;
    act(&mut g, Action::Activate(i, 1));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered = object_targets(g);
        first(g)
    });
    assert!(!offered.contains(&bears) && !offered.contains(&i));
    assert!(!g.obj(a).tapped && !g.obj(b).tapped);
    assert!(g.obj(bears).tapped);
}

#[test]
fn ganax_makes_treasure_for_itself_and_other_dragons() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Ganax, Astral Hunter");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    let d = hand(&mut g, 0, "Shivan Dragon");
    cast_with(&mut g, d, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
}

#[test]
fn leaf_crowned_visionary_pumps_elves_and_may_pay_to_draw() {
    let mut g = game2();
    let v = put(&mut g, 0, "Leaf-Crowned Visionary");
    let elf = put(&mut g, 0, "Llanowar Elves");
    assert_eq!(g.power(elf), 2);
    assert_eq!(g.power(v), 1, "other Elves");
    let n = hand_len(&g, 0);
    let c = hand(&mut g, 0, "Llanowar Elves");
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(hand_len(&g, 0), n + 1);
    let c = hand(&mut g, 0, "Llanowar Elves");
    cast_with(&mut g, c, no_or_first);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn molten_gatekeeper_pings_each_opponent_and_unearths() {
    let mut g = multi(4);
    put(&mut g, 0, "Molten Gatekeeper");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(life(&g), vec![40, 39, 39, 39]);
    let gk = graveyard(&mut g, 0, "Molten Gatekeeper");
    act(&mut g, Action::Activate(gk, 0));
    settle(&mut g);
    assert_eq!(zone(&g, gk), Zone::Battlefield);
    assert!(g.keywords(gk).has(Keywords::HASTE));
    turn_of(&mut g, 4, 1);
    assert_eq!(zone(&g, gk), Zone::Exile, "exiled at the next end step");
}

#[test]
fn dusk_legion_duelist_draws_once_a_turn() {
    let mut g = game2();
    let d = put(&mut g, 0, "Dusk Legion Duelist");
    let n = hand_len(&g, 0);
    let c = hand(&mut g, 0, "Invigorating Surge");
    cast_with(&mut g, c, pick(vec![obj(d)]));
    assert_eq!(g.obj(d).counters, 2);
    assert_eq!(hand_len(&g, 0), n + 1, "two counter events, one draw");
}

#[test]
fn renata_counts_devotion_and_gives_others_a_counter() {
    let mut g = game2();
    let r = put(&mut g, 0, "Renata, Called to the Hunt");
    assert_eq!(g.power(r), 2);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(g.obj(bears).counters, 1);
    let theirs = hand(&mut g, 1, "Grizzly Bears");
    g.move_card(theirs, Zone::Battlefield);
    assert_eq!(g.obj(theirs).counters, 0);
}

#[test]
fn lizard_blades_gives_double_strike_attached() {
    let mut g = game2();
    let lb = put(&mut g, 0, "Lizard Blades");
    assert!(g.keywords(lb).has(Keywords::DOUBLE_STRIKE));
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(lb, 0));
    run(&mut g, pick(vec![obj(bears)]));
    assert!(g.keywords(bears).has(Keywords::DOUBLE_STRIKE));
    assert!(!g.types_of(lb).creature, "attached: not a creature");
    act(&mut g, Action::Activate(lb, 1));
    settle(&mut g);
    assert!(g.types_of(lb).creature, "unattached: a creature again");
    assert!(!g.keywords(bears).has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn gift_of_the_viper_gives_three_counters_and_untaps() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    tap(&mut g, bears);
    let c = hand(&mut g, 0, "Gift of the Viper");
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    assert_eq!(g.obj(bears).counters, 1);
    assert!(g.keywords(bears).has(Keywords::REACH) && g.keywords(bears).has(Keywords::DEATHTOUCH));
    assert!(!g.obj(bears).tapped);
}

#[test]
fn commune_with_nature_takes_a_creature_from_the_top_five() {
    let mut g = game2();
    let bears = top(&mut g, 0, "Grizzly Bears");
    for _ in 0..3 {
        top(&mut g, 0, "Plains");
    }
    let c = hand(&mut g, 0, "Commune with Nature");
    cast_with(&mut g, c, prefer(vec![Action::Pick(bears)]));
    assert_eq!(zone(&g, bears), Zone::Hand);
}

#[test]
fn elvish_harbinger_may_put_an_elf_on_top() {
    let mut g = game2();
    let elf = g.add_card(0, cid("Llanowar Elves"), Zone::Library);
    let lib = &mut g.players[0].library;
    let at_end = lib.pop().unwrap();
    lib.insert(0, at_end);
    let c = hand(&mut g, 0, "Elvish Harbinger");
    cast_with(&mut g, c, prefer(vec![Action::Yes, Action::Pick(elf)]));
    assert_eq!(*g.players[0].library.last().unwrap(), elf);
    assert!(g.def_of(c).mana.is_some());
}

#[test]
fn geths_grimoire_may_draw_for_each_opponent_discard() {
    let mut g = multi(4);
    put(&mut g, 0, "Geth's Grimoire");
    let n = hand_len(&g, 0);
    let c = hand(&mut g, 0, "Elderfang Disciple");
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(hand_len(&g, 0), n + 3, "seats 1, 2 and 3 discarded");
}

#[test]
fn artificers_assistant_scries_on_historic_spells() {
    let mut g = game2();
    put(&mut g, 0, "Artificer's Assistant");
    let mut asked = 0;
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, |g| {
        asked += 1;
        first(g)
    });
    assert_eq!(asked, 0, "not historic");
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, |g| {
        asked += 1;
        first(g)
    });
    assert!(asked > 0, "scry 1 on an artifact spell");
}

#[test]
fn prized_statue_makes_treasure_entering_and_dying() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Prized Statue");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    let smash = hand(&mut g, 0, "Siege Smash");
    act(&mut g, Action::CastModal(smash, 0));
    run(&mut g, pick(vec![obj(c)]));
    assert_eq!(zone(&g, c), Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
}

#[test]
fn travelers_amulet_fetches_a_basic_to_hand() {
    let mut g = game2();
    let a = put(&mut g, 0, "Traveler's Amulet");
    let forest = top(&mut g, 0, "Forest");
    act(&mut g, Action::Activate(a, 0));
    run(&mut g, prefer(vec![Action::Pick(forest)]));
    assert_eq!(zone(&g, forest), Zone::Hand);
    assert_eq!(zone(&g, a), Zone::Graveyard);
}

#[test]
fn sling_gang_lieutenant_makes_goblins_and_drains_target_player() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Sling-Gang Lieutenant");
    cast_with(&mut g, c, first);
    let gobs = tokens(&g, 0, "Goblin");
    assert_eq!(gobs.len(), 2);
    assert!(g.def_of(gobs[0]).colors[3], "red");
    act(&mut g, Action::ActivateWith(c, 0, gobs[0]));
    run(&mut g, prefer(vec![player(2)]));
    assert_eq!(life(&g), vec![41, 40, 39, 40]);
    assert_eq!(
        tokens(&g, 0, "Goblin").len() + named(&g, 0, "Sling-Gang Lieutenant").len(),
        2
    );
}

#[test]
fn claim_the_precious_and_sams_desperate_rescue() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Claim the Precious");
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(g.ring_tempted[0], 1);
    let mine = graveyard(&mut g, 0, "Serra Angel");
    let c = hand(&mut g, 0, "Sam's Desperate Rescue");
    cast_with(&mut g, c, pick(vec![obj(mine)]));
    assert_eq!(zone(&g, mine), Zone::Hand);
    assert_eq!(g.ring_tempted[0], 2);
    let e = hand(&mut g, 0, "Inherited Envelope");
    cast_with(&mut g, e, first);
    assert_eq!(g.ring_tempted[0], 3);
    assert!(g.def_of(e).mana.is_some());
}

#[test]
fn skulduggery_pumps_yours_and_shrinks_theirs() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let other = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Skulduggery");
    cast_with(&mut g, c, pick(vec![obj(mine), obj(theirs)]));
    assert_eq!(g.power(mine), 3);
    assert_eq!(g.power(theirs), 1);
    assert_eq!(g.power(other), 2);
}

#[test]
fn glass_casket_exiles_a_small_creature_until_it_leaves() {
    let mut g = multi(4);
    let angel = put(&mut g, 2, "Serra Angel");
    let bears = put(&mut g, 2, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Glass Casket");
    act(&mut g, Action::Cast(c));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered = object_targets(g);
        at(bears)
    });
    assert!(!offered.contains(&angel), "mana value 3 or less");
    assert!(!offered.contains(&mine), "an opponent's");
    assert_eq!(zone(&g, bears), Zone::Exile);
    let smash = hand(&mut g, 0, "Siege Smash");
    act(&mut g, Action::CastModal(smash, 0));
    run(&mut g, pick(vec![obj(c)]));
    assert_eq!(named(&g, 2, "Grizzly Bears").len(), 1, "back under seat 2");
}

#[test]
fn siege_smash_pumps_with_trample() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Siege Smash");
    assert!(g.def_of(c).split_second);
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (5, 4));
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
}

#[test]
fn sejiri_shelter_protects_or_is_a_tapped_land() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Sejiri Shelter // Sejiri Glacier");
    assert!(g.def_of(c).modal_back);
    let b = g.def_of(c).back.as_ref().unwrap();
    assert!(b.enters_tapped && b.mana.is_some());
    cast_with(&mut g, c, prefer(vec![at(bears), Action::Mode(0)]));
    assert!(g.protection(bears)[0], "protection from white");
}

#[test]
fn your_temple_is_under_attack_strikes_a_deal_with_target_opponent() {
    let mut g = multi(4);
    let before: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    let c = hand(&mut g, 0, "Your Temple Is Under Attack");
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, prefer(vec![player(2)]));
    assert_eq!(hand_len(&g, 0), before[0] + 2);
    assert_eq!(hand_len(&g, 2), before[2] + 2);
    assert_eq!(hand_len(&g, 1), before[1]);
    assert_eq!(hand_len(&g, 3), before[3]);
}

#[test]
fn your_temple_is_under_attack_prays_for_protection() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Your Temple Is Under Attack");
    act(&mut g, Action::CastModal(c, 0));
    settle(&mut g);
    assert!(g.keywords(bears).has(Keywords::INDESTRUCTIBLE));
    assert!(!g.keywords(theirs).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn luminate_primordial_exiles_one_creature_per_opponent() {
    let mut g = multi(4);
    let bears: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let c = hand(&mut g, 0, "Luminate Primordial");
    let want: Vec<Target> = bears.iter().map(|&b| obj(b)).collect();
    cast_with(&mut g, c, pick(want));
    for (i, &b) in bears.iter().enumerate() {
        assert_eq!(zone(&g, b), Zone::Exile, "seat {}", i + 1);
    }
    assert_eq!(life(&g), vec![40, 42, 42, 42]);
}

#[test]
fn luminate_primordial_takes_one_creature_per_opponent_at_most() {
    let mut g = multi(4);
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Luminate Primordial");
    cast_with(&mut g, c, pick(vec![obj(a), obj(b)]));
    let exiled = [a, b].iter().filter(|&&x| zone(&g, x) == Zone::Exile).count();
    assert_eq!(exiled, 1, "seat 1's two creatures can't fill two slots");
    assert_eq!(life(&g), vec![40, 42, 40, 40]);
}

#[test]
fn golgari_thug_tops_a_creature_card_and_dredges() {
    let mut g = game2();
    let t = put(&mut g, 0, "Golgari Thug");
    let angel = graveyard(&mut g, 0, "Serra Angel");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, at(t));
    run(&mut g, pick(vec![obj(angel)]));
    assert_eq!(*g.players[0].library.last().unwrap(), angel);
    // Dredge 4: the next draw may mill four instead and return the Thug.
    let lib = lib_len(&g, 0);
    let c = hand(&mut g, 0, "Opt");
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(zone(&g, t), Zone::Hand);
    assert_eq!(lib_len(&g, 0), lib - 4);
}

// ---- Batch 3 ----

#[test]
fn kelpie_guide_untaps_yours_and_taps_with_eight_lands() {
    let mut g = game_with(2, 1);
    let k = put(&mut g, 0, "Kelpie Guide");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert!(!g.legal_actions().contains(&Action::Activate(k, 1)), "five lands");
    let bears = put(&mut g, 0, "Grizzly Bears");
    tap(&mut g, bears);
    act(&mut g, Action::Activate(k, 0));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered = object_targets(g);
        at(bears)
    });
    assert!(!offered.contains(&theirs) && !offered.contains(&k));
    assert!(!g.obj(bears).tapped);
    for _ in 0..3 {
        put(&mut g, 0, "Island");
    }
    g.objects[k.0 as usize].tapped = false;
    act(&mut g, Action::Activate(k, 1));
    run(&mut g, pick(vec![obj(theirs)]));
    assert!(g.obj(theirs).tapped);
}

#[test]
fn envoy_of_the_ancestors_gives_modified_creatures_lifelink() {
    let mut g = game2();
    let e = put(&mut g, 0, "Envoy of the Ancestors");
    let plain = put(&mut g, 0, "Grizzly Bears");
    let modified = put(&mut g, 0, "Grizzly Bears");
    g.objects[modified.0 as usize].counters = 1;
    assert!(g.keywords(modified).has(Keywords::LIFELINK));
    assert!(!g.keywords(plain).has(Keywords::LIFELINK));
    act(&mut g, Action::Activate(e, 0));
    settle(&mut g);
    assert_eq!(g.obj(e).counters, 1, "outlast");
    assert!(g.keywords(e).has(Keywords::LIFELINK));
}

#[test]
fn heartless_summoning_discounts_and_shrinks_your_creatures() {
    let mut g = game2();
    put(&mut g, 0, "Heartless Summoning");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert_eq!((g.power(bears), g.toughness(bears)), (1, 1));
    assert_eq!(g.power(theirs), 2);
    let angel = hand(&mut g, 0, "Serra Angel");
    // Three untapped Plains: Serra Angel ({3}{W}{W}) costs {1}{W}{W}.
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    let mut plains = 0;
    for x in lands {
        if g.def_of(x).name == "Plains" && plains < 3 {
            plains += 1;
        } else {
            tap(&mut g, x);
        }
    }
    assert!(g.legal_actions().contains(&Action::Cast(angel)));
}

#[test]
fn mindwhisker_shrinks_opponents_creatures_at_threshold() {
    let mut g = multi(4);
    put(&mut g, 0, "Mindwhisker");
    let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let mine = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(g.power(theirs[1]), 2);
    for _ in 0..7 {
        graveyard(&mut g, 0, "Plains");
    }
    for (i, &t) in theirs.iter().enumerate() {
        assert_eq!((g.power(t), g.toughness(t)), (1, 2), "seat {}", i + 1);
    }
    assert_eq!(g.power(mine), 2);
}

#[test]
fn valgavoths_lair_enters_tapped_with_a_chosen_color() {
    let mut g = game2();
    let l = put(&mut g, 0, "Valgavoth's Lair");
    let d = g.def_of(l);
    assert!(d.enters_tapped && d.choose_color && d.mana_of_chosen_color);
    assert!(g.keywords(l).has(Keywords::HEXPROOF));
}

#[test]
fn engulf_the_shore_bounces_by_toughness_up_to_your_islands() {
    let mut g = game_with(2, 1);
    let elf = put(&mut g, 1, "Llanowar Elves");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Llanowar Elves");
    let c = hand(&mut g, 0, "Engulf the Shore");
    cast_with(&mut g, c, first);
    assert_eq!(zone(&g, elf), Zone::Hand);
    assert_eq!(zone(&g, mine), Zone::Hand);
    assert_eq!(
        zone(&g, bears),
        Zone::Battlefield,
        "one Island: toughness 2 stays"
    );
}

#[test]
fn vraan_drains_once_a_turn() {
    let mut g = multi(4);
    put(&mut g, 0, "Vraan, Executioner Thane");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Llanowar Elves");
    for x in [a, b] {
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![obj(x)]));
    }
    assert_eq!(life(&g), vec![42, 38, 38, 38]);
}

#[test]
fn thorin_makes_treasure_and_pumps_other_dwarves() {
    let mut g = game2();
    let gl = put(&mut g, 0, "Glóin, Dwarf Emissary");
    let c = hand(&mut g, 0, "Thorin, King of Durin's Folk");
    cast_with(&mut g, c, first);
    assert_eq!(
        tokens(&g, 0, "Treasure").len(),
        2,
        "Thorin itself, and Glóin's historic Treasure"
    );
    assert_eq!(
        (g.power(gl), g.toughness(gl)),
        (5, 3),
        "+1/+0 per artifact token: two Treasures"
    );
    assert_eq!(g.power(c), 4, "other Dwarves");
    let d = hand(&mut g, 0, "Glóin, Dwarf Emissary");
    cast_with(&mut g, d, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 3, "another Dwarf");
}

#[test]
fn fangs_of_kalonia_overloaded_doubles_each_of_yours() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[b.0 as usize].counters = 1;
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Fangs of Kalonia");
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    assert_eq!(g.obj(a).counters, 2);
    assert_eq!(g.obj(b).counters, 4);
    assert_eq!(g.obj(theirs).counters, 0);
    let c = hand(&mut g, 0, "Fangs of Kalonia");
    cast_with(&mut g, c, pick(vec![obj(a)]));
    assert_eq!(g.obj(a).counters, 6);
    assert_eq!(g.obj(b).counters, 4);
}

#[test]
fn okiba_reckoner_raid_drains_then_becomes_a_rat() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Okiba Reckoner Raid // Nezumi Road Captain");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), vec![41, 39, 39, 39]);
    turn_of(&mut g, 7, 0);
    assert_eq!(life(&g), vec![42, 38, 38, 38], "chapter II");
    turn_of(&mut g, 11, 0);
    let rat = named(&g, 0, "Nezumi Road Captain");
    assert_eq!(rat.len(), 1, "chapter III: back transformed");
    assert!(g.types_of(rat[0]).creature);
    assert!(g.keywords(rat[0]).has(Keywords::MENACE));
    assert_eq!(life(&g), vec![42, 38, 38, 38]);
}

#[test]
fn funeral_room_drains_on_deaths_and_awakening_hall_returns_creatures() {
    let mut g = multi(4);
    let room = hand(&mut g, 0, "Funeral Room // Awakening Hall");
    cast_with(&mut g, room, first);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![obj(bears)]));
    assert_eq!(life(&g), vec![41, 39, 39, 39]);
    let angel = graveyard(&mut g, 0, "Serra Angel");
    act(&mut g, Action::Activate(room, bolt_core::ROOM_UNLOCK + 1));
    settle(&mut g);
    assert_eq!(zone(&g, angel), Zone::Battlefield);
    assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1);
}

#[test]
fn funeral_room_is_quiet_while_only_the_hall_is_unlocked() {
    let mut g = game2();
    let room = hand(&mut g, 0, "Funeral Room // Awakening Hall");
    act(&mut g, Action::CastOmen(room));
    settle(&mut g);
    assert_eq!(zone(&g, room), Zone::Battlefield);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![obj(bears)]));
    assert_eq!(life(&g), vec![40, 40]);
}

#[test]
fn malevolent_rumble_takes_a_permanent_and_makes_a_spawn() {
    let mut g = game2();
    let bears = top(&mut g, 0, "Grizzly Bears");
    let bolt = top(&mut g, 0, "Lightning Bolt");
    let c = hand(&mut g, 0, "Malevolent Rumble");
    cast_with(&mut g, c, prefer(vec![Action::Pick(bears)]));
    assert_eq!(zone(&g, bears), Zone::Hand);
    assert_eq!(zone(&g, bolt), Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Eldrazi Spawn").len(), 1);
}

#[test]
fn every_lane_w5_np_card_is_supported() {
    for name in bolt_cards::scripts::W5_NP_SCRIPTED {
        supported(name);
    }
    // Parked (one line per card, tagged):
    // Jarad's Orders: [needs:other] one search holding up to two creature cards, the player putting one in hand and the other in the graveyard (two Search effects search twice and allow graveyard-only); Verdant Mastery's LpPdHold placing is battlefield-specific.
    // Jhoira's Familiar: [needs:cost] "Historic spells you cast cost {1} less" (no historic cost reduction).
    // Gideon, Ally of Zendikar: [needs:token=2/2 W Knight Ally][needs:other] +1 becomes a 5/5 indestructible creature with damage prevention; emblem "Creatures you control get +1/+1" isn't an EmblemKind.
    // Innkeeper's Talent: [needs:counters] level 3 doubles every counter kind on permanents and players; level 2 ward {1} for permanents with counters.
    // Tarrian's Soulcleaver: [needs:other] "another artifact or creature is put into a graveyard from the battlefield" (any player's) has no single When; two Whens double-count artifact creatures.
    // Insidious Roots: [needs:keyword-trigger] "one or more creature cards leave your graveyard" (once per event) with Plant growth; line 1 exists (pg_lp_b).
    // The Grey Havens: [needs:other] mana of any color among legendary creature cards in your graveyard.
    // Arid Archway: [needs:branch] surveil only if another Desert was returned.
    // The Reality Chip: [needs:zone-cast] play lands/cast spells from the top while attached.
    // Alexios, Deimos of Kosmos: [needs:multiplayer] each player gains control at their upkeep; can't attack its owner; can't be sacrificed.
    // Silent Hallcreeper: [needs:choice] "choose one that hasn't been chosen" plus becomes-a-copy mode.
    // Dread Presence: [needs:keyword-trigger] "Whenever a Swamp you control enters" (AnotherYouControlEntersWithSubtype doesn't fire for lands; only Forest/Mountain land Whens exist).
    // Wavebreak Hippocamp: [needs:keyword-trigger] "first spell during each opponent's turn".
    // Season of Growth: [needs:keyword-trigger] "cast a spell that targets a creature you control".
    // Night of the Sweets' Revenge: [needs:other] Foods gain "{T}: Add {G}"; sacrifice pump X = Foods you control.
    // Valakut Exploration: [needs:zone-cast] landfall exile-to-play plus end-step damage equal to the cards still exiled.
    // Nicol Bolas, Dragon-God: [needs:other] has all loyalty abilities of other planeswalkers; +1 each opponent exiles a hand card or permanent.
    // Touch the Spirit Realm: [needs:zone-cast] channel from hand (discard: exile, return at next end step).
    // Tippy-Toe, Terrific Partner: [needs:token] replacement: tokens plus an additional Food.
    // Wild Magic Surge: [needs:other] reveal until a permanent card sharing a card type, onto the battlefield.
    // Blacksmith's Skill: [needs:branch] +2/+2 only if it's an artifact creature (W3cB has SlotIsCreature, not artifact creature).
    // Teferi's Time Twist: [needs:counters] returns at next end step "with an additional +1/+1 counter if it enters as a creature".
    // Sylvan Anthem: [needs:other] no "green creatures you control" scope; green creature enters scry.
    // Kaya, Spirits' Justice: [needs:copy] exile trigger makes a token a copy; -2 per-player exile with "target creature you control" too.
    // Gossip's Talent: [needs:other] level 3 "may exile it, then return it" on combat damage; level 2 attack target power 3 or less unblockable.
    // Elrond, Lord of Rivendell: [needs:count] "if this is the second time this ability has resolved this turn" for a trigger, then the Ring tempts you.
    // Fíli and Kíli, Joyous: [needs:other] mana spendable only on Dwarf, Equipment and Saga spells.
    // Power Depot: [needs:other] any-color mana spendable only on artifact spells/abilities (only the colorless {C}{C} version exists).
    // Reyav, Master Smith: [needs:keyword-trigger] "a creature you control that's enchanted or equipped attacks".
    // Splash Portal: [needs:branch] draw only if the blinked creature is a Bird, Frog, Otter or Rat.
    // Isshin, Two Heavens as One: [needs:other] attack triggers again (only Windcrag Siege's mode-gated version exists).
    // Stinkweed Imp: [needs:keyword-trigger] "deals combat damage to a creature, destroy that creature".
    // Hopeful Initiate: [needs:cost] remove two +1/+1 counters from among creatures you control.
    // Party Thrasher: [needs:zone-cast] convoke for spells cast from exile; may-discard exile-two choose-one play.
    // Proft's Eidetic Memory: [needs:branch] intervening "if you've drawn more than one card this turn" on a targeted combat trigger.
    // One Ring to Rule Them All: [needs:count] each player mills cards equal to your Ring-bearer's power.
    // Dour Port-Mage: [needs:keyword-trigger] "leave the battlefield without dying".
    // Hydra's Growth: [needs:counters] double the +1/+1 counters on enchanted creature at upkeep.
    // Druid Class: [needs:other] level 3 animates a land with P/T equal to lands you control.
    // Beamtown Beatstick: [needs:keyword-trigger] combat damage "to a player or battle" (players-only trigger isn't enough).
    // Elvish Mariner: [needs:keyword-trigger] "Whenever you scry, tap up to X target nonland permanents", X cards looked at.
    // Paladin Class: [needs:other] level 3 attack trigger +1/+1 per other attacker and double strike; level 1 opponents' spells cost {1} more on your turn.
    // Trail of Crumbs: [needs:keyword-trigger] "Whenever you sacrifice a Food, you may pay {1}" then look two.
    // Campsite Cuisine: [needs:cost] sacrifice X Foods on attack, then up to X attacking targets.
    // Case of the Locked Hothouse: [needs:zone-cast] solved: play lands and cast creature/enchantment spells from the top.
    // Bag of Holding: [needs:other] return all cards exiled with it (linked discard exile).
    // Vorpal Sword: [needs:other] activated grant of "that player loses the game" combat-damage trigger until end of turn.
    // Spiteful Banditry: [needs:other] ETB "deals X damage to each creature" with the permanent spell's X; once-per-turn Treasure.
    // Golgari Grave-Troll: [needs:cost] "{1}, Remove a +1/+1 counter from this creature: Regenerate".
    // Dragon-Cursed Halls: [needs:other] grant "combat damage to a player: create a Treasure" to target creature until end of turn.
    // Scheming Symmetry: [needs:choice] each of two target players searches for a card of their choice to put on top.
    // Varragoth, Bloodsky Sire: [needs:choice] boast: target player searches for a card of their choice to put on top.
    // Witch-king of Angmar: [needs:multiplayer] each opponent sacrifices a creature that dealt combat damage to you this turn.
    // The Key to the Vault: [needs:zone-cast] look at that many, exile a nonland card, cast it free.
    // Manabarbs: [needs:keyword-trigger] "Whenever a player taps a land for mana" deals 1 to that player.
    // Ulvenwald Tracker: [needs:choice] "fights another target creature": the second slot overlaps the first.
    // Young Necromancer: [needs:cost] may exile two graveyard cards, "when you do" reflexive reanimate.
    // Caduceus, Staff of Hermes: [needs:other] granted "Prevent all damage that would be dealt to this creature" at 30+ life.
    // Defiler of Dreams: [needs:cost] optional 2 life to reduce {U} on blue permanent spells.
    // Lagomos, Hand of Hatred: [needs:token=2/1 red Elemental, trample, haste] plus tutor gated on five creatures dying this turn.
    // Bilbo, Fellow Conspirator: [needs:token] Food replacement also makes a Treasure.
    // Kozilek's Unsealing: [needs:keyword-trigger] cast a creature spell with mana value 4-6 / 7+.
    // Inga and Esika: [needs:other] granted creature-only mana; "three or more mana from creatures spent".
    // Coppercoat Vanguard: [needs:other] other Humans have ward {1} (no scoped ward grant).
    // Infiltration Lens: [needs:keyword-trigger] "becomes blocked by a creature" (once per blocker).
    // Rakdos Joins Up: [needs:counters] reanimate "with two additional +1/+1 counters"; legendary dies damage equal to its power to target opponent.
    // Elspeth Conquers Death: [needs:cost] II: opponents' noncreature spells cost {2} more until your next turn; III counter-or-loyalty choice.
    // Crystal Skull, Isu Spyglass: [needs:zone-cast] play historic lands and cast historic spells from the top.
    // Breaker of Creation: [needs:other] hexproof from each color; cast trigger gains per colorless permanent.
    // Library of Leng: [needs:other] discards may go on top of the library instead.
    // Nyxborn Hydra: [needs:cost] bestow with {X}; Aura +1/+1 per counter on it.
    // March from the Black Gate: [needs:choice] amass Orcs: which Army gets the counter.
    // Ori, Plate Stacker: [needs:count] gain 1 life per permanent destroyed this way (mass destroy has no destroyed count).
    // Koth, Fire of Resistance: [needs:other] −7 emblem "Whenever a Mountain you control enters" (no such emblem trigger).
    // Esika, God of the Tree // The Prismatic Bridge: [needs:other] other legendary creatures gain "{T}: Add one mana of any color"; back reveals until a creature or planeswalker.
    // Ishgard, the Holy See // Faith & Grief: [needs:zone-cast] a land with an Adventure (play the land from exile later).
    // Encroaching Mycosynth: [needs:other] your nonland permanents, spells and cards everywhere are artifacts.
    // Tori D'Avenant, Fury Rider: [needs:other] attack trigger: other attackers +1/+1, red ones trample, untap other white attackers.
    // Muxus, Goblin Grandee: [needs:other] reveal six, all Goblin creature cards MV 5 or less onto the battlefield.
    // Clavileño, First of the Blessed: [needs:token=4/3 white and black Vampire Demon, flying] plus granted dies trigger.
    // Caesar, Legion's Emperor: [needs:choice] reflexive choose-two after a may-sacrifice; tapped-and-attacking tokens at 3+ seats.
    // Oviya, Automech Artisan: [needs:other] trample for creatures attacking your opponents; put creature or Vehicle from hand, counters if artifact.
    // Trespasser's Curse: [needs:keyword-trigger] "Whenever a creature enchanted player controls enters".
    // Tranquil Frillback: [needs:cost] pay {G} up to three times, then choose up to that many modes.
    // Eruth, Tormented Prophet: [needs:zone-cast] draw replacement: exile two, may play them this turn.
    // Gishath, Sun's Avatar: [needs:other] reveal that many, any number of Dinosaur creature cards onto the battlefield.
    // Yidaro, Wandering Monster: [needs:count] cycled-Yidaro count; shuffle into library on cycle.
    // Dihada, Binder of Wills: [needs:other] −3 legendary cards to hand, Treasure per card milled; −11 steal all nonland permanents.
    // Ellivere of the Wild Court: [needs:token] Virtuous Role attached to another target creature (no Virtuous Role token).
    // Sword Coast Sailor: [needs:multiplayer] commanders get "attacks a player with no opponent above their life" unblockability.
    // Dwarven Recruiter: [needs:choice] search any number of Dwarf cards, put on top in any order.
    // Ulalek, Fused Atrocity: [needs:copy] copy all spells and abilities you control.
    // Faith's Reward: [needs:other] return permanent cards put into your graveyard from the battlefield this turn.
    // Brokkos, Apex of Forever: [needs:zone-cast] mutate, castable from graveyard with mutate.
    // Omo, Queen of Vesuva: [needs:counters] everything counters (every land type / every creature type).
    // Liesa, Shroud of Dusk: [needs:cost] commander tax paid in life; "Whenever a player casts a spell, they lose 2 life".
    // Kaalia, Zenith Seeker: [needs:choice] look at six, reveal an Angel, a Demon and/or a Dragon.
    // Otrimi, the Ever-Playful: [needs:other] mutate; return target creature card with mutate.
    // Kunoros, Hound of Athreos: [needs:other] creature cards in graveyards can't enter; no casting from graveyards.
    // Bomat Courier: [needs:other] face-down exile on attack; discard hand, return the exiled cards.
    // Curse of Misfortunes: [needs:other] search a Curse with a different name, attach it to enchanted player.
    // Shiko and Narset, Unified: [needs:copy] flurry copy if it targets, else draw.
    // Kudo, King Among Bears: [needs:other] other creatures have base P/T 2/2 and are Bears.
    // Slicer, Hired Muscle // Slicer, High-Speed Antagonist: [needs:multiplayer] opponent gains control each upkeep, goad; convert; living metal back.
    // Anowon, the Ruin Thief: [needs:count] Rogues' combat damage: that player mills per damage, draw if a creature card milled.
    // Kalemne, Disciple of Iroas: [needs:keyword-trigger] cast a creature spell with mana value 5 or greater (experience counter).
    // Tatyova, Steward of Tides: [needs:other] landfall at seven lands: up to one land becomes a 3/3 Elemental with haste.
    // Untaidake, the Cloud Keeper: [needs:other] {C}{C} spendable only on legendary spells, pay 2 life.
    // Kathril, Aspect Warper: [needs:counters] keyword counters per keyword among creature cards in your graveyard.
    // Narset, Enlightened Exile: [needs:zone-cast] exile a graveyard noncreature card, copy it, cast free; creatures have prowess.
    // Mirko, Obsessive Theorist: [needs:counters] finality counter reanimation with power less than Mirko's.
    // Exquisite Archangel: [needs:other] lose-the-game replacement sets life to your starting total (only The Golden Throne's "becomes 1").
    // Anikthea, Hand of Erebos: [needs:copy] token copy of an enchantment card that's also a 3/3 black Zombie.
    // Ranar the Ever-Watchful: [needs:cost] foretell cost {0}; exile-from-hand/permanents trigger.
    // Anhelo, the Painter: [needs:keyword-trigger] casualty 2 for the first instant or sorcery each turn.
    // Unholy Indenture: [needs:counters] ghostform return "with a +1/+1 counter on it".
    // Sidequest: Card Collection // Magicked Card: [needs:other] end-step transform at eight graveyard cards; back Vehicle with crew 1.
    // Obosh, the Preypiercer: [needs:other] odd-mana-value sources deal double damage; companion.
    // Circle of Confinement: [needs:other] "an opponent casts a Vampire spell with the same name as a card exiled with this".
    // Worf, Defiant Commander: [needs:zone-cast] battlefront: exile X (opponents attacked), play until end of your next turn.
    // Kaust, Eyes of the Glade: [needs:other] turn a face-down attacker face up; "turned face up this turn" damage trigger.
    // Esika, God of the Tree: [needs:other] other legendary creatures gain vigilance and "{T}: Add one mana of any color"; back reveals until a creature or planeswalker.
    // Perrie, the Pulverizer: [needs:count] X = different kinds of counters among your permanents (shield counter ETB).
    // Gavi, Nest Warden: [needs:token=2/2 red and white Dinosaur Cat] plus free first cycling each turn.
    // Kadena, Slinking Sorcerer: [needs:cost] first face-down creature spell costs {3} less; face-down creature enters draw.
    // Placeholder 140: [needs:other] no oracle text in the pool (placeholder row).
    // Placeholder 141: [needs:other] no oracle text in the pool (placeholder row).
    // Placeholder 142: [needs:other] no oracle text in the pool (placeholder row).
    // Placeholder 143: [needs:other] no oracle text in the pool (placeholder row).
    // Placeholder 144: [needs:other] no oracle text in the pool (placeholder row).
    // Placeholder 145: [needs:other] no oracle text in the pool (placeholder row).
    // Placeholder 146: [needs:other] no oracle text in the pool (placeholder row).
    // Placeholder 147: [needs:other] no oracle text in the pool (placeholder row).
    // Pulse of the Grid: [needs:branch] returns to hand only if an opponent has more cards in hand than you.
}
