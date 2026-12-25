//! Cards push 5, lane O. Scripts in src/scripts/w5_o.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

fn at(id: ObjId) -> Action {
    Action::Target(Target::Object(id))
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// Answers with the first of `want` that's legal, else Yes, else the first legal action.
fn prefer(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .copied()
            .find(|a| l.contains(a))
            .unwrap_or(if l.contains(&Action::Yes) {
                Action::Yes
            } else {
                l[0]
            })
    }
}

/// Player 0 declares `who` as attackers (at player `q` when there are more than two seats), and
/// the attack triggers resolve with `f`'s answers.
fn attack_with(g: &mut Game, who: &[ObjId], q: usize, f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &x in who {
        if g.n_players() > 2 {
            act(g, Action::AttackPlayer(x, q));
        } else {
            act(g, Action::Attack(x));
        }
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

fn ready(g: &mut Game, id: ObjId) {
    g.objects[id.0 as usize].since_turn = 0;
}

#[test]
fn rashel_gives_your_auras_exalted() {
    let mut g = game2();
    let r = put(&mut g, 0, "Rashel, Fist of Torm");
    assert!(g.keywords(r).has(Keywords::DOUBLE_STRIKE));
    let bears = put(&mut g, 1, "Grizzly Bears");
    let p = hand(&mut g, 0, "Pacifism");
    cast_with(&mut g, p, pick(vec![obj(bears)]));
    assert_eq!(g.obj(p).zone, Zone::Battlefield);
    attack_with(&mut g, &[r], 1, first);
    assert_eq!(
        (g.power(r), g.toughness(r)),
        (3, 5),
        "one exalted instance, from the Aura"
    );
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[1].life, 34, "double strike, 3 twice");
}

#[test]
fn rashel_without_auras_gets_nothing() {
    let mut g = game2();
    let r = put(&mut g, 0, "Rashel, Fist of Torm");
    attack_with(&mut g, &[r], 1, first);
    assert_eq!(g.power(r), 2);
}

#[test]
fn the_wandering_rescuer_gives_other_tapped_creatures_hexproof() {
    let mut g = game2();
    let w = put(&mut g, 0, "The Wandering Rescuer");
    let tapped = put(&mut g, 0, "Grizzly Bears");
    let untapped = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    for x in [w, tapped, theirs] {
        g.objects[x.0 as usize].tapped = true;
    }
    assert!(g.keywords(tapped).has(Keywords::HEXPROOF));
    assert!(!g.keywords(untapped).has(Keywords::HEXPROOF));
    assert!(!g.keywords(w).has(Keywords::HEXPROOF), "other");
    assert!(!g.keywords(theirs).has(Keywords::HEXPROOF));
    assert!(g.keywords(w).has(Keywords::DOUBLE_STRIKE) && g.keywords(w).has(Keywords::FLASH));
    assert!(g.def_of(w).mana_ext.convoke);
}

#[test]
fn overlord_of_the_floodpits_loots_two_when_impending() {
    let mut g = game2();
    let o = hand(&mut g, 0, "Overlord of the Floodpits");
    let before = hand_len(&g, 0);
    act(&mut g, Action::CastAlternative(o));
    settle(&mut g);
    assert_eq!((g.obj(o).zone, g.obj(o).time_counters), (Zone::Battlefield, 4));
    assert!(!g.types_of(o).creature);
    assert_eq!(hand_len(&g, 0), before - 1 + 2 - 1, "drew two, discarded one");
    assert_eq!(g.players[0].graveyard.len(), 1);
}

#[test]
fn overlord_of_the_floodpits_loots_when_it_attacks() {
    let mut g = game2();
    let o = hand(&mut g, 0, "Overlord of the Floodpits");
    cast_with(&mut g, o, first);
    assert!(g.types_of(o).creature && g.keywords(o).has(Keywords::FLYING));
    ready(&mut g, o);
    let before = hand_len(&g, 0);
    attack_with(&mut g, &[o], 1, first);
    assert_eq!(hand_len(&g, 0), before + 1);
    assert_eq!(g.players[0].graveyard.len(), 2);
}

#[test]
fn rals_reinforcements_makes_two_blue_red_elementals() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Ral's Reinforcements");
    cast_with(&mut g, c, first);
    let e = tokens(&g, 0, "Elemental");
    assert_eq!(e.len(), 2);
    for x in e {
        assert_eq!((g.power(x), g.toughness(x)), (1, 1));
        assert_eq!(g.colors_of(x), [false, true, false, true, false]);
        assert!(g.has_subtype(x, "Elemental"));
    }
}

#[test]
fn archetype_of_courage_gives_yours_first_strike_and_takes_theirs() {
    let mut g = game2();
    put(&mut g, 0, "Archetype of Courage");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Knight of Dawn's Light");
    assert!(g.keywords(mine).has(Keywords::FIRST_STRIKE));
    assert!(!g.keywords(theirs).has(Keywords::FIRST_STRIKE));
}

#[test]
fn unsubstantiate_bounces_a_creature() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Unsubstantiate");
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Hand);
}

#[test]
fn unsubstantiate_returns_a_spell_to_its_owners_hand() {
    let mut g = game2();
    let div = hand(&mut g, 0, "Divination");
    act(&mut g, Action::Cast(div));
    let c = hand(&mut g, 0, "Unsubstantiate");
    act(&mut g, Action::Cast(c));
    run(&mut g, pick(vec![obj(div)]));
    assert_eq!(g.obj(div).zone, Zone::Hand);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn glistener_elf_deals_poison() {
    let mut g = game2();
    let e = put(&mut g, 0, "Glistener Elf");
    attack_with(&mut g, &[e], 1, first);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!((g.players[1].life, g.players[1].poison), (40, 1));
}

#[test]
fn gilded_pinions_makes_treasure_and_grants_flying() {
    let mut g = game2();
    let p = hand(&mut g, 0, "Gilded Pinions");
    cast_with(&mut g, p, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(p, 0));
    run(&mut g, pick(vec![obj(bears)]));
    assert!(g.keywords(bears).has(Keywords::FLYING));
}

#[test]
fn orzhov_enforcer_leaves_a_white_black_flying_spirit() {
    let mut g = game2();
    let e = put(&mut g, 0, "Orzhov Enforcer");
    assert!(g.keywords(e).has(Keywords::DEATHTOUCH));
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![obj(e)]));
    let s = tokens(&g, 0, "Spirit");
    assert_eq!(s.len(), 1);
    assert_eq!((g.power(s[0]), g.toughness(s[0])), (1, 1));
    assert_eq!(g.colors_of(s[0]), [true, false, true, false, false]);
    assert!(g.keywords(s[0]).has(Keywords::FLYING));
}

#[test]
fn knight_of_dawns_light_adds_one_to_life_gain_and_pumps() {
    let mut g = game2();
    let k = put(&mut g, 0, "Knight of Dawn's Light");
    let o = hand(&mut g, 0, "Inspiring Overseer");
    cast_with(&mut g, o, first);
    assert_eq!(g.players[0].life, 42);
    act(&mut g, Action::Activate(k, 0));
    settle(&mut g);
    assert_eq!((g.power(k), g.toughness(k)), (3, 3));
}

#[test]
fn mer_ek_nightblade_outlasts_and_gives_countered_creatures_deathtouch() {
    let mut g = game2();
    let m = put(&mut g, 0, "Mer-Ek Nightblade");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert!(!g.keywords(m).has(Keywords::DEATHTOUCH));
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(g.obj(m).counters, 1);
    assert!(g.obj(m).tapped);
    assert!(g.keywords(m).has(Keywords::DEATHTOUCH));
    assert!(!g.keywords(bears).has(Keywords::DEATHTOUCH));
}

#[test]
fn fuming_effigy_pings_each_opponent_when_a_card_leaves_your_graveyard() {
    let mut g = multi(4);
    put(&mut g, 0, "Fuming Effigy");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let gd = hand(&mut g, 0, "Gravedigger");
    cast_with(&mut g, gd, prefer(vec![at(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Hand);
    assert_eq!(life(&g), vec![40, 39, 39, 39]);
}

#[test]
fn spawn_of_thraxes_deals_damage_equal_to_your_mountains() {
    let mut g = multi(4);
    put(&mut g, 0, "Mountain");
    put(&mut g, 1, "Mountain");
    let s = hand(&mut g, 0, "Spawn of Thraxes");
    cast_with(&mut g, s, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 34, 40], "six Mountains");
}

fn count_named(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).count()
}

#[test]
fn navigation_orb_fetches_one_tapped_and_one_to_hand() {
    let mut g = game2();
    let orb = put(&mut g, 0, "Navigation Orb");
    let before: Vec<ObjId> = g.permanents(0).collect();
    let cards = hand_len(&g, 0);
    act(&mut g, Action::Activate(orb, 0));
    settle(&mut g);
    assert_eq!(g.obj(orb).zone, Zone::Graveyard);
    let new: Vec<ObjId> = g.permanents(0).filter(|x| !before.contains(x)).collect();
    assert_eq!(new.len(), 1);
    assert!(g.def_of(new[0]).name == "Plains" && g.obj(new[0]).tapped);
    assert_eq!(hand_len(&g, 0), cards + 1);
}

#[test]
fn journey_of_discovery_entwined_fetches_two_and_allows_three_lands() {
    let mut g = game2();
    let j = hand(&mut g, 0, "Journey of Discovery");
    let cards = hand_len(&g, 0);
    act(&mut g, Action::CastModal(j, 2));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), cards - 1 + 2);
    for _ in 0..3 {
        let l = hand(&mut g, 0, "Forest");
        assert!(can(&g, Action::PlayLand(l)));
        act(&mut g, Action::PlayLand(l));
    }
    let l = hand(&mut g, 0, "Forest");
    assert!(!can(&g, Action::PlayLand(l)), "only two additional");
}

#[test]
fn journey_of_discovery_second_mode_only_adds_land_plays() {
    let mut g = game2();
    let j = hand(&mut g, 0, "Journey of Discovery");
    let cards = hand_len(&g, 0);
    act(&mut g, Action::CastModal(j, 1));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), cards - 1);
    for _ in 0..3 {
        let l = hand(&mut g, 0, "Forest");
        act(&mut g, Action::PlayLand(l));
    }
}

#[test]
fn avarice_totem_exchanges_itself_for_a_nonland_permanent() {
    let mut g = game2();
    let t = put(&mut g, 0, "Avarice Totem");
    let bears = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(t, 0));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!((g.obj(t).controller, g.obj(bears).controller), (1, 0));
}

#[test]
fn campaign_of_vengeance_drains_each_attackers_defending_player_seat_2_of_4() {
    let mut g = multi(4);
    put(&mut g, 0, "Campaign of Vengeance");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[a, b], 2, first);
    assert_eq!(life(&g), vec![42, 40, 38, 40]);
}

#[test]
fn cynical_loner_entombs_any_card_if_tapped_in_your_second_main() {
    let mut g = game2();
    let c = put(&mut g, 0, "Cynical Loner");
    assert_eq!(g.def_of(c).not_blocked_by, Some("Glimmer"));
    let angel = g.add_card(0, cid("Serra Angel"), Zone::Library);
    attack_with(&mut g, &[c], 1, first);
    advance(&mut g, |g| g.step == Step::Main2);
    run(&mut g, prefer(vec![Action::Yes, Action::Pick(angel)]));
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
}

#[test]
fn cynical_loner_untapped_gets_nothing() {
    let mut g = game2();
    put(&mut g, 0, "Cynical Loner");
    advance(&mut g, |g| g.step == Step::Main2);
    settle(&mut g);
    assert!(g.players[0].graveyard.is_empty());
}

#[test]
fn lieutenant_kirtar_exiles_an_attacker() {
    let mut g = game2();
    let k = put(&mut g, 0, "Lieutenant Kirtar");
    turn_of(&mut g, 4, 1);
    let bears = put(&mut g, 1, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(1)));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    act(&mut g, Action::Activate(k, 0));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    assert_eq!(g.obj(k).zone, Zone::Graveyard);
}

#[test]
fn voltaic_servant_untaps_an_artifact_at_your_end_step() {
    let mut g = game2();
    let v = put(&mut g, 0, "Voltaic Servant");
    let orb = put(&mut g, 0, "Navigation Orb");
    g.objects[orb.0 as usize].tapped = true;
    advance(&mut g, |g| {
        g.step == Step::End && !g.triggered.is_empty() || matches!(g.pending, Pending::ChooseTarget(_))
    });
    run(&mut g, pick(vec![obj(orb)]));
    assert!(!g.obj(orb).tapped);
    let _ = v;
}

#[test]
fn clutch_of_the_undercity_bounces_and_its_controller_loses_3_seat_2_of_4() {
    let mut g = multi(4);
    let bears = put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Clutch of the Undercity");
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Hand);
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
}

#[test]
fn clutch_of_the_undercity_transmutes_for_a_four() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Clutch of the Undercity");
    let four = g.add_card(0, cid("Gravedigger"), Zone::Library);
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, prefer(vec![Action::Pick(four)]));
    assert_eq!(g.obj(four).zone, Zone::Hand);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn levitation_gives_your_creatures_flying() {
    let mut g = game2();
    put(&mut g, 0, "Levitation");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert!(g.keywords(mine).has(Keywords::FLYING));
    assert!(!g.keywords(theirs).has(Keywords::FLYING));
}

#[test]
fn vitalizing_wind_pumps_your_creatures() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Vitalizing Wind");
    cast_with(&mut g, c, first);
    assert_eq!((g.power(mine), g.toughness(mine)), (9, 9));
    assert_eq!(g.power(theirs), 2);
}

#[test]
fn gold_pan_makes_treasure_and_pumps() {
    let mut g = game2();
    let p = hand(&mut g, 0, "Gold Pan");
    cast_with(&mut g, p, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(p, 0));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 3));
}

#[test]
fn chaplains_blessing_gains_5() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Chaplain's Blessing");
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].life, 45);
}

#[test]
fn vryn_wingmare_taxes_noncreature_spells() {
    let mut g = game_with(2, 0);
    put(&mut g, 1, "Vryn Wingmare");
    put(&mut g, 0, "Mountain");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    assert!(!can(&g, Action::Cast(bolt)), "{{R}} plus {{1}}");
    put(&mut g, 0, "Mountain");
    assert!(can(&g, Action::Cast(bolt)));
    let mut g = game_with(2, 0);
    put(&mut g, 1, "Vryn Wingmare");
    put(&mut g, 0, "Forest");
    let elf = hand(&mut g, 0, "Llanowar Elves");
    assert!(can(&g, Action::Cast(elf)), "creature spells aren't taxed");
}

#[test]
fn sheltering_light_grants_indestructible_and_scries() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Sheltering Light");
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    assert!(g.keywords(bears).has(Keywords::INDESTRUCTIBLE));
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![obj(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
}

#[test]
fn persistent_specimen_returns_tapped_from_the_graveyard() {
    let mut g = game2();
    let p = graveyard(&mut g, 0, "Persistent Specimen");
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    assert_eq!(g.obj(p).zone, Zone::Battlefield);
    assert!(g.obj(p).tapped);
}

#[test]
fn blood_tithe_drains_each_opponent_3() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Blood Tithe");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), vec![49, 37, 37, 37]);
}

#[test]
fn every_lane_w5_o_card_is_supported() {
    // Parked, one line per card:
    for name in bolt_cards::scripts::W5_O_SCRIPTED {
        supported(name);
    }
}
