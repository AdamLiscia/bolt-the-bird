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
use bolt_core::{
    Action, Color, CommanderOptions, Decision, Game, Keywords, ManaSource, ObjId, Pending, Step, Target, Zone,
};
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

/// The targets offered at the next target choice.
fn offered(g: &mut Game) -> Vec<ObjId> {
    let mut guard = 0;
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        guard += 1;
        assert!(guard < 50, "no target choice");
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    object_targets(g)
}
#[test]
fn venomous_changeling_is_every_creature_type() {
    let mut g = game2();
    let c = put(&mut g, 0, "Venomous Changeling");
    assert!(g.has_subtype(c, "Goblin") && g.has_subtype(c, "Knight"));
    assert!(g.keywords(c).has(Keywords::DEATHTOUCH));
}

#[test]
fn repository_skaab_exploits_to_regrow_an_instant() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let c = hand(&mut g, 0, "Repository Skaab");
    cast_with(&mut g, c, prefer(vec![Action::Pick(bears), at(bolt)]));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(bolt).zone, Zone::Hand);
}

#[test]
fn repository_skaab_without_exploiting_returns_nothing() {
    let mut g = game2();
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let c = hand(&mut g, 0, "Repository Skaab");
    cast_with(&mut g, c, no_or_first);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
}

#[test]
fn faerie_dreamthief_surveils_and_cashes_in_from_the_graveyard() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Faerie Dreamthief");
    let library = g.players[0].library.len();
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert_eq!(
        g.players[0].library.len() + g.players[0].graveyard.len(),
        library,
        "surveil 1"
    );
    let d = graveyard(&mut g, 0, "Faerie Dreamthief");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(d, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(g.players[0].life, 39);
    assert_eq!(g.obj(d).zone, Zone::Exile);
}

#[test]
fn reinforced_ronin_returns_at_your_end_step_and_channels() {
    let mut g = game2();
    let r = hand(&mut g, 0, "Reinforced Ronin");
    cast_with(&mut g, r, first);
    assert!(g.keywords(r).has(Keywords::HASTE));
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(r).zone, Zone::Hand);
    let mut g = game2();
    let r = hand(&mut g, 0, "Reinforced Ronin");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(r, 0));
    settle(&mut g);
    assert_eq!(g.obj(r).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n);
}

/// Channel isn't cycling: "whenever you cycle" must not see Reinforced Ronin's channel ability.
#[test]
fn reinforced_ronin_channel_is_not_cycling() {
    let s = set("CMD").unwrap();
    let d = &s.defs[cid("Reinforced Ronin")];
    assert!(!d
        .activated
        .iter()
        .any(|a| bolt_core::W3cDAbilityCost::is_cycling(d, a)));
}

#[test]
fn archwing_dragon_returns_at_every_end_step() {
    let mut g = game2();
    let a = put(&mut g, 0, "Archwing Dragon");
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(a).zone, Zone::Hand);
    let b = put(&mut g, 0, "Archwing Dragon");
    turn_of(&mut g, 5, 0);
    assert_eq!(g.obj(b).zone, Zone::Hand, "the opponent's end step too");
}

#[test]
fn marshal_of_zhalfir_pumps_knights_and_taps() {
    let mut g = game2();
    let m = put(&mut g, 0, "Marshal of Zhalfir");
    let k = put(&mut g, 0, "Knight of Dawn's Light");
    let bears = put(&mut g, 1, "Grizzly Bears");
    assert_eq!((g.power(k), g.power(m)), (3, 2));
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, pick(vec![obj(bears)]));
    assert!(g.obj(bears).tapped);
}

#[test]
fn cooped_up_pacifies_then_exiles() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Cooped Up");
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Exile);
}

#[test]
fn cooped_up_creature_cant_attack() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let free = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Cooped Up");
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    turn_of(&mut g, 4, 1);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(1)));
    assert!(can(&g, Action::Attack(free)));
    assert!(!can(&g, Action::Attack(bears)));
}

#[test]
fn mana_geode_scries_and_taps_for_any_color() {
    let mut g = game2();
    let m = hand(&mut g, 0, "Mana Geode");
    cast_with(&mut g, m, first);
    assert_eq!(g.obj(m).zone, Zone::Battlefield);
    let mana = g.def_of(m).mana.expect("a mana ability");
    assert_eq!(mana, ManaSource::of(&Color::ALL));
}

#[test]
fn silverglade_elemental_may_fetch_a_forest() {
    let mut g = game2();
    let f = g.add_card(0, cid("Forest"), Zone::Library);
    let c = hand(&mut g, 0, "Silverglade Elemental");
    cast_with(&mut g, c, prefer(vec![Action::Yes, Action::Pick(f)]));
    assert_eq!(g.obj(f).zone, Zone::Battlefield);
    assert!(!g.obj(f).tapped);
}

#[test]
fn slum_reaper_makes_each_player_sacrifice_4_seats() {
    let mut g = multi(4);
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let c = hand(&mut g, 0, "Slum Reaper");
    cast_with(&mut g, c, prefer(vec![Action::Pick(bears[0])]));
    for p in 0..4 {
        assert_eq!(g.obj(bears[p]).zone, Zone::Graveyard, "seat {p}");
    }
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
}

#[test]
fn shelter_protects_and_draws() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Shelter");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, prefer(vec![at(bears), Action::Mode(2)]));
    assert!(g.protection(bears)[2], "protection from black");
    assert_eq!(hand_len(&g, 0), n, "cast one, drew one");
}

#[test]
fn dawntreader_elk_sacrifices_for_a_tapped_basic() {
    let mut g = game2();
    let e = put(&mut g, 0, "Dawntreader Elk");
    let before: Vec<ObjId> = g.permanents(0).collect();
    act(&mut g, Action::Activate(e, 0));
    settle(&mut g);
    assert_eq!(g.obj(e).zone, Zone::Graveyard);
    let new: Vec<ObjId> = g.permanents(0).filter(|x| !before.contains(x)).collect();
    assert_eq!(new.len(), 1);
    assert!(g.types_of(new[0]).land && g.obj(new[0]).tapped);
}

#[test]
fn bloodcrazed_paladin_counts_this_turns_deaths() {
    let mut g = game2();
    // In hand from the start, as in a real deck, so the game counts deaths.
    let c = hand(&mut g, 0, "Bloodcrazed Paladin");
    for _ in 0..2 {
        let b = put(&mut g, 1, "Grizzly Bears");
        let m = hand(&mut g, 0, "Murder");
        cast_with(&mut g, m, pick(vec![obj(b)]));
    }
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(c).counters, 2);
    assert_eq!(g.power(c), 3);
}

#[test]
fn horrid_vigor_grants_deathtouch_and_indestructible() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Horrid Vigor");
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    let k = g.keywords(bears);
    assert!(k.has(Keywords::DEATHTOUCH) && k.has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn commune_with_evil_keeps_one_bins_three_and_gains_3() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Commune with Evil");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), n);
    assert_eq!(g.players[0].graveyard.len(), 4, "three cards and the spell");
    assert_eq!(g.players[0].life, 43);
}

#[test]
fn defy_gravity_grants_flying_and_flashes_back() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Defy Gravity");
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    assert!(g.keywords(bears).has(Keywords::FLYING));
    let other = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::CastFlashback(c));
    run(&mut g, pick(vec![obj(other)]));
    assert!(g.keywords(other).has(Keywords::FLYING));
    assert_eq!(g.obj(c).zone, Zone::Exile);
}

#[test]
fn sudden_breakthrough_pumps_and_makes_treasure() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Sudden Breakthrough");
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    assert_eq!(g.power(bears), 4);
    assert!(g.keywords(bears).has(Keywords::FIRST_STRIKE));
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn resurrection_reanimates() {
    let mut g = game2();
    let angel = graveyard(&mut g, 0, "Serra Angel");
    let c = hand(&mut g, 0, "Resurrection");
    cast_with(&mut g, c, pick(vec![obj(angel)]));
    assert_eq!(g.obj(angel).zone, Zone::Battlefield);
}

#[test]
fn amarant_coral_must_attack_and_splashes_each_other_opponent() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Amarant Coral");
    assert!(g.def_of(a).must_attack);
    attack_with(&mut g, &[a], 2, first);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), vec![40, 35, 35, 35]);
}

#[test]
fn flourishing_hunter_gains_the_greatest_other_toughness() {
    let mut g = game2();
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Serra Angel");
    put(&mut g, 1, "Overlord of the Floodpits");
    let c = hand(&mut g, 0, "Flourishing Hunter");
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].life, 44, "Serra Angel's 4, not its own 6");
}

#[test]
fn tuya_bearclaw_gets_the_greatest_other_power() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tuya Bearclaw");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Serra Angel");
    attack_with(&mut g, &[t], 1, first);
    assert_eq!((g.power(t), g.toughness(t)), (6, 6));
}

#[test]
fn minions_murmurs_draws_and_loses_per_creature() {
    let mut g = game2();
    for _ in 0..3 {
        put(&mut g, 0, "Grizzly Bears");
    }
    put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Minions' Murmurs");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), n - 1 + 3);
    assert_eq!(g.players[0].life, 37);
}

#[test]
fn martyr_for_the_cause_proliferates_when_it_dies() {
    let mut g = game2();
    let m = put(&mut g, 0, "Martyr for the Cause");
    let n = put(&mut g, 0, "Mer-Ek Nightblade");
    act(&mut g, Action::Activate(n, 0));
    settle(&mut g);
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, prefer(vec![at(m), Action::Pick(n)]));
    assert_eq!(g.obj(m).zone, Zone::Graveyard);
    assert_eq!(g.obj(n).counters, 2);
}

#[test]
fn courage_in_crisis_counters_then_proliferates() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Courage in Crisis");
    cast_with(&mut g, c, prefer(vec![at(bears), Action::Pick(bears)]));
    assert_eq!(g.obj(bears).counters, 2);
}

#[test]
fn temur_banner_taps_for_three_colors_and_cashes_in() {
    let mut g = game2();
    let b = put(&mut g, 0, "Temur Banner");
    assert_eq!(
        g.def_of(b).mana,
        Some(ManaSource::of(&[Color::Green, Color::Blue, Color::Red]))
    );
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(b, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
}

#[test]
fn harrier_strix_taps_and_loots() {
    let mut g = game2();
    let land = g.permanents(1).next().unwrap();
    let c = hand(&mut g, 0, "Harrier Strix");
    cast_with(&mut g, c, pick(vec![obj(land)]));
    assert!(g.obj(land).tapped);
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n);
    assert_eq!(g.players[0].graveyard.len(), 1);
}

#[test]
fn network_disruptor_taps_a_permanent() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Network Disruptor");
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    assert!(g.obj(bears).tapped);
}

#[test]
fn guiding_bolt_destroys_only_power_4_or_more() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let big = put(&mut g, 1, "Overlord of the Floodpits");
    let c = hand(&mut g, 0, "Guiding Bolt");
    act(&mut g, Action::Cast(c));
    let t = offered(&mut g);
    assert!(t.contains(&big) && !t.contains(&bears));
    run(&mut g, pick(vec![obj(big)]));
    assert_eq!(g.obj(big).zone, Zone::Graveyard);
}

#[test]
fn short_bow_gives_reach_and_vigilance() {
    let mut g = game2();
    let b = put(&mut g, 0, "Short Bow");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(b, 0));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 3));
    let k = g.keywords(bears);
    assert!(k.has(Keywords::REACH) && k.has(Keywords::VIGILANCE));
}

#[test]
fn fungal_fortitude_returns_the_creature_tapped() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let f = hand(&mut g, 0, "Fungal Fortitude");
    cast_with(&mut g, f, pick(vec![obj(bears)]));
    assert_eq!(g.power(bears), 4);
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![obj(bears)]));
    let back = named(&g, 0, "Grizzly Bears");
    assert_eq!(back.len(), 1, "returned");
    assert!(g.obj(back[0]).tapped);
}

#[test]
fn waterfront_district_enters_tapped_and_cycles_itself() {
    let mut g = game2();
    let w = hand(&mut g, 0, "Waterfront District");
    act(&mut g, Action::PlayLand(w));
    settle(&mut g);
    assert!(g.obj(w).tapped);
    g.objects[w.0 as usize].tapped = false;
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(g.obj(w).zone, Zone::Graveyard);
}

#[test]
fn combat_courier_sacrifices_to_draw_and_unearths() {
    let mut g = game2();
    let c = put(&mut g, 0, "Combat Courier");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    act(&mut g, Action::Activate(c, 1));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
}

#[test]
fn lightning_skelemental_makes_the_player_it_hit_discard_two_seat_2_of_4() {
    let mut g = multi(4);
    let s = put(&mut g, 0, "Lightning Skelemental");
    for p in 1..4 {
        for _ in 0..3 {
            hand(&mut g, p, "Grizzly Bears");
        }
    }
    let before: Vec<usize> = (1..4).map(|p| hand_len(&g, p)).collect();
    attack_with(&mut g, &[s], 2, first);
    advance(&mut g, |g| g.step == Step::Main2);
    let hands: Vec<usize> = (1..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(hands, vec![before[0], before[1] - 2, before[2]]);
    assert_eq!(g.players[2].life, 34);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(s).zone, Zone::Graveyard, "sacrificed at the end step");
}

#[test]
fn copper_tablet_pings_each_player_on_their_upkeep() {
    let mut g = multi(4);
    put(&mut g, 0, "Copper Tablet");
    turn_of(&mut g, 4, 1);
    turn_of(&mut g, 5, 2);
    assert_eq!(life(&g), vec![40, 39, 39, 40]);
}

#[test]
fn black_market_tycoon_makes_treasure_and_hurts_per_treasure() {
    let mut g = game2();
    let t = put(&mut g, 0, "Black Market Tycoon");
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    let pan = hand(&mut g, 0, "Gold Pan");
    cast_with(&mut g, pan, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
    turn_of(&mut g, 5, 0);
    assert_eq!(g.players[0].life, 36, "two Treasures, 2 each");
}

#[test]
fn clone_enters_as_a_copy() {
    let mut g = game2();
    put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Clone");
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert_eq!((g.power(c), g.toughness(c)), (4, 4));
    assert!(g.keywords(c).has(Keywords::FLYING));
}

#[test]
fn mishras_foundry_animates_and_pumps_an_attacking_worker() {
    let mut g = game2();
    let f = put(&mut g, 0, "Mishra's Foundry");
    let f2 = put(&mut g, 0, "Mishra's Foundry");
    act(&mut g, Action::Activate(f, 0));
    settle(&mut g);
    assert!(g.types_of(f).creature && g.types_of(f).land && g.types_of(f).artifact);
    assert!(g.has_subtype(f, "Assembly-Worker"));
    attack_with(&mut g, &[f], 1, first);
    act(&mut g, Action::Activate(f2, 1));
    run(&mut g, pick(vec![obj(f)]));
    assert_eq!((g.power(f), g.toughness(f)), (4, 4));
    turn_of(&mut g, 4, 1);
    assert!(!g.types_of(f).creature);
}

#[test]
fn guardian_idol_enters_tapped_and_becomes_a_golem() {
    let mut g = game2();
    let i = hand(&mut g, 0, "Guardian Idol");
    cast_with(&mut g, i, first);
    assert!(g.obj(i).tapped);
    act(&mut g, Action::Activate(i, 0));
    settle(&mut g);
    assert!(g.types_of(i).creature && g.has_subtype(i, "Golem"));
    assert_eq!((g.power(i), g.toughness(i)), (2, 2));
}

#[test]
fn mammoth_umbra_pumps_and_saves_its_creature() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let u = hand(&mut g, 0, "Mammoth Umbra");
    cast_with(&mut g, u, pick(vec![obj(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (5, 5));
    assert!(g.keywords(bears).has(Keywords::VIGILANCE));
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![obj(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(u).zone, Zone::Graveyard);
}

#[test]
fn skatewing_spy_adapts_and_flies() {
    let mut g = game2();
    let s = put(&mut g, 0, "Skatewing Spy");
    assert!(!g.keywords(s).has(Keywords::FLYING));
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    assert_eq!(g.obj(s).counters, 2);
    assert!(g.keywords(s).has(Keywords::FLYING));
}

#[test]
fn corpse_connoisseur_entombs_a_creature_and_unearths() {
    let mut g = game2();
    let angel = g.add_card(0, cid("Serra Angel"), Zone::Library);
    let c = hand(&mut g, 0, "Corpse Connoisseur");
    cast_with(&mut g, c, prefer(vec![Action::Yes, Action::Pick(angel)]));
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![obj(c)]));
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
}

#[test]
fn mystic_speculation_with_buyback_returns_to_hand() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Mystic Speculation");
    act(&mut g, Action::CastKicked(c));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Hand);
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn runic_shot_destroys_only_tapped_creatures() {
    let mut g = game2();
    let tapped = put(&mut g, 1, "Grizzly Bears");
    let untapped = put(&mut g, 1, "Grizzly Bears");
    g.objects[tapped.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Runic Shot");
    act(&mut g, Action::CastKicked(c));
    let t = object_targets(&g);
    assert!(t.contains(&tapped) && !t.contains(&untapped));
    run(&mut g, pick(vec![obj(tapped)]));
    assert_eq!(g.obj(tapped).zone, Zone::Graveyard);
}

#[test]
fn photon_blinks_another_creature_when_it_attacks() {
    let mut g = game2();
    let p = put(&mut g, 0, "Photon, Lady of Light");
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].tapped = true;
    attack_with(&mut g, &[p], 1, pick(vec![obj(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert!(!g.obj(bears).tapped, "a new object");
}

#[test]
fn ruin_ghost_blinks_a_land() {
    let mut g = game2();
    let r = put(&mut g, 0, "Ruin Ghost");
    let land = put(&mut g, 0, "Forest");
    g.objects[land.0 as usize].tapped = true;
    act(&mut g, Action::Activate(r, 0));
    run(&mut g, pick(vec![obj(land)]));
    assert_ne!(g.obj(land).zone, Zone::Exile);
    assert_eq!(count_named(&g, 0, "Forest"), 6);
}

#[test]
fn downwind_ambusher_kills_a_damaged_creature() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, pick(vec![obj(angel)]));
    let c = hand(&mut g, 0, "Downwind Ambusher");
    act(&mut g, Action::Cast(c));
    run(&mut g, prefer(vec![Action::Mode(1), at(angel)]));
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
}

#[test]
fn downwind_ambusher_shrinks() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Downwind Ambusher");
    act(&mut g, Action::Cast(c));
    run(&mut g, prefer(vec![Action::Mode(0), at(bears)]));
    assert_eq!(g.power(bears), 1);
}

#[test]
fn spider_man_2099_bounces_and_draws_on_combat_damage_seat_2_of_4() {
    let mut g = multi(4);
    let bears = put(&mut g, 2, "Grizzly Bears");
    let s = hand(&mut g, 0, "Spider-Man 2099, Miguel O'Hara");
    cast_with(&mut g, s, pick(vec![obj(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Hand);
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let n = hand_len(&g, 0);
    let before = life(&g);
    attack_with(&mut g, &[a, b], 2, first);
    advance(&mut g, |g| g.step == Step::Main2);
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1, "once for one or more");
    assert_eq!(life(&g)[2], before[2] - 4);
    assert_eq!((life(&g)[1], life(&g)[3]), (before[1], before[3]));
}

#[test]
fn embodiment_of_fury_animates_a_land_with_trample() {
    let mut g = game2();
    put(&mut g, 0, "Embodiment of Fury");
    let land = put(&mut g, 0, "Forest");
    let f = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(f));
    run(&mut g, prefer(vec![at(land), Action::Yes]));
    assert!(g.types_of(land).creature);
    assert_eq!(g.power(land), 3);
    let k = g.keywords(land);
    assert!(k.has(Keywords::HASTE) && k.has(Keywords::TRAMPLE));
}

#[test]
fn marching_duodrone_gives_each_player_a_treasure() {
    let mut g = multi(4);
    let d = put(&mut g, 0, "Marching Duodrone");
    attack_with(&mut g, &[d], 2, first);
    for p in 0..4 {
        assert_eq!(tokens(&g, p, "Treasure").len(), 1, "seat {p}");
    }
}

#[test]
fn overwhelming_forces_wipes_one_opponent_and_draws_per_creature_seat_2_of_4() {
    let mut g = multi(4);
    for p in 0..4 {
        put(&mut g, p, "Grizzly Bears");
        put(&mut g, p, "Grizzly Bears");
    }
    let c = hand(&mut g, 0, "Overwhelming Forces");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    let bears: Vec<usize> = (0..4).map(|p| named(&g, p, "Grizzly Bears").len()).collect();
    assert_eq!(bears, vec![2, 2, 0, 2]);
    assert_eq!(hand_len(&g, 0), n - 1 + 2);
}

#[test]
fn taunting_kobold_goads_a_creature_of_the_defending_side_seat_2_of_4() {
    let mut g = multi(4);
    let k = put(&mut g, 0, "Taunting Kobold");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let other = put(&mut g, 1, "Grizzly Bears");
    attack_with(&mut g, &[k], 2, pick(vec![obj(theirs)]));
    assert!(g.is_goaded(theirs) && !g.is_goaded(other));
}

#[test]
fn blunt_the_assault_gains_per_creature_and_fogs() {
    let mut g = game2();
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Blunt the Assault");
    let before = g.players[0].life;
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].life, before + 3);
}

#[test]
fn brightmare_taps_and_gains_that_power() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Brightmare");
    let before = g.players[0].life;
    cast_with(&mut g, c, pick(vec![obj(angel)]));
    assert!(g.obj(angel).tapped);
    assert_eq!(g.players[0].life, before + 4);
}

#[test]
fn sadistic_hypnotist_makes_target_player_discard_two_seat_2_of_4() {
    let mut g = multi(4);
    let h = put(&mut g, 0, "Sadistic Hypnotist");
    let fodder = put(&mut g, 0, "Grizzly Bears");
    for p in 1..4 {
        for _ in 0..3 {
            hand(&mut g, p, "Grizzly Bears");
        }
    }
    let n: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    act(&mut g, Action::ActivateWith(h, 0, fodder));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(g.obj(fodder).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 2), n[2] - 2);
    assert_eq!((hand_len(&g, 1), hand_len(&g, 3)), (n[1], n[3]));
}

#[test]
fn attentive_sunscribe_scries_when_tapped() {
    let mut g = game2();
    let s = put(&mut g, 0, "Attentive Sunscribe");
    attack_with(&mut g, &[s], 1, first);
    assert!(g.obj(s).tapped);
}

#[test]
fn part_the_waterveil_takes_an_extra_turn_and_awakens() {
    let mut g = game_with(2, 9);
    let land = put(&mut g, 0, "Island");
    let c = hand(&mut g, 0, "Part the Waterveil");
    act(&mut g, Action::CastKicked(c));
    run(&mut g, pick(vec![obj(land)]));
    assert_eq!(g.obj(c).zone, Zone::Exile);
    assert_eq!(g.obj(land).counters, 6);
    assert!(g.types_of(land).creature);
    let t = g.turn;
    advance(&mut g, |g| g.turn == t + 1 && g.step == Step::Main1);
    assert_eq!(g.active, 0, "an extra turn");
}

#[test]
fn ingenious_infiltrator_draws_when_a_ninja_connects_seat_2_of_4() {
    let mut g = multi(4);
    let n = put(&mut g, 0, "Ingenious Infiltrator");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let cards = hand_len(&g, 0);
    let before = life(&g);
    attack_with(&mut g, &[n, bears], 2, first);
    advance(&mut g, |g| g.step == Step::Main2);
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), cards + 1, "the Ninja only");
    assert_eq!(life(&g)[2], before[2] - 4);
}

#[test]
fn champion_of_the_flame_grows_per_aura_and_equipment() {
    let mut g = game2();
    let c = put(&mut g, 0, "Champion of the Flame");
    let u = hand(&mut g, 0, "Mammoth Umbra");
    cast_with(&mut g, u, pick(vec![obj(c)]));
    assert_eq!((g.power(c), g.toughness(c)), (1 + 3 + 2, 1 + 3 + 2));
}

#[test]
fn shambling_suit_counts_artifacts_and_enchantments() {
    let mut g = game2();
    let s = put(&mut g, 0, "Shambling Suit");
    put(&mut g, 0, "Mammoth Umbra");
    put(&mut g, 1, "Gold Pan");
    assert_eq!((g.power(s), g.toughness(s)), (2, 3), "itself and the enchantment");
}

#[test]
fn golem_skin_gauntlets_count_equipment_on_the_creature() {
    let mut g = game_with(2, 4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let a = put(&mut g, 0, "Golem-Skin Gauntlets");
    let b = put(&mut g, 0, "Golem-Skin Gauntlets");
    act(&mut g, Action::Activate(a, 0));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!(g.power(bears), 3);
    act(&mut g, Action::Activate(b, 0));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!(g.power(bears), 2 + 2 + 2);
}

#[test]
fn lady_spider_counters_a_spider_on_each_discard() {
    let mut g = game2();
    let l = put(&mut g, 0, "Lady Spider, Maybelle Reilly");
    let w = put(&mut g, 0, "Skirge Familiar");
    let card = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(w, 0, card));
    run(&mut g, pick(vec![obj(l)]));
    assert_eq!(g.obj(l).counters, 1);
}

#[test]
fn rampage_of_the_clans_gives_each_controller_centaurs() {
    let mut g = multi(4);
    put(&mut g, 1, "Gold Pan");
    put(&mut g, 1, "Gold Pan");
    put(&mut g, 2, "Levitation");
    put(&mut g, 3, "Grizzly Bears");
    let c = hand(&mut g, 0, "Rampage of the Clans");
    cast_with(&mut g, c, first);
    let centaurs: Vec<usize> = (0..4).map(|p| tokens(&g, p, "Centaur").len()).collect();
    assert_eq!(centaurs, vec![0, 2, 1, 0]);
    let x = tokens(&g, 1, "Centaur")[0];
    assert_eq!((g.power(x), g.toughness(x)), (3, 3));
}

#[test]
fn trap_essence_counters_a_creature_spell_and_grows_a_creature() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = hand(&mut g, 0, "Serra Angel");
    act(&mut g, Action::Cast(theirs));
    assert_eq!(g.pending, Pending::Priority(0), "on the stack");
    let t = hand(&mut g, 0, "Trap Essence");
    act(&mut g, Action::Cast(t));
    run(&mut g, prefer(vec![at(theirs), at(mine)]));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.obj(mine).counters, 2);
}

#[test]
fn elvish_pioneer_puts_a_basic_land_from_hand() {
    let mut g = game2();
    let f = hand(&mut g, 0, "Forest");
    let e = hand(&mut g, 0, "Elvish Pioneer");
    cast_with(&mut g, e, prefer(vec![Action::Pick(f)]));
    assert_eq!(g.obj(f).zone, Zone::Battlefield);
    assert!(g.obj(f).tapped);
}

#[test]
fn bog_witch_discards_for_three_black() {
    let mut g = game2();
    let w = put(&mut g, 0, "Bog Witch");
    let card = hand(&mut g, 0, "Grizzly Bears");
    assert!(can(&g, Action::ActivateWith(w, 0, card)));
    act(&mut g, Action::ActivateWith(w, 0, card));
    settle(&mut g);
    assert_eq!(g.obj(card).zone, Zone::Graveyard);
    let black = g.players[0]
        .pool
        .iter()
        .filter(|m| m.colors == [false, false, true, false, false])
        .count();
    assert!(black >= 3, "{black}");
}

#[test]
fn soothing_of_smeagol_bounces_a_nontoken_and_tempts() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Soothing of Sméagol");
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Hand);
    assert_eq!(g.ring_tempted[0], 1);
}

#[test]
fn gollums_bite_shrinks_then_tempts_from_the_graveyard() {
    let mut g = game_with(2, 4);
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Gollum's Bite");
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Exile);
    assert_eq!(g.ring_tempted[0], 1);
}

#[test]
fn bilbo_tempts_and_makes_treasure_on_combat_damage_seat_2_of_4() {
    let mut g = multi(4);
    let b = hand(&mut g, 0, "Bilbo, Retired Burglar");
    cast_with(&mut g, b, first);
    assert_eq!(g.ring_tempted[0], 1);
    ready(&mut g, b);
    let before = life(&g);
    attack_with(&mut g, &[b], 2, first);
    advance(&mut g, |g| g.step == Step::Main2);
    settle(&mut g);
    assert_eq!(life(&g)[2], before[2] - 1);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![obj(b)]));
    assert_eq!(g.ring_tempted[0], 2, "leaves the battlefield");
}

#[test]
fn undercity_scrounger_needs_a_death_this_turn() {
    let mut g = game2();
    let s = put(&mut g, 0, "Undercity Scrounger");
    assert!(!can(&g, Action::Activate(s, 0)));
    let bears = put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![obj(bears)]));
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn fanatical_offering_sacrifices_then_draws_two_and_maps() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Fanatical Offering");
    let n = hand_len(&g, 0);
    act(&mut g, Action::CastWith(c, bears));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n - 1 + 2);
    assert_eq!(tokens(&g, 0, "Map").len(), 1);
}

#[test]
fn boon_of_safety_shields_a_creature() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Boon of Safety");
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![obj(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Battlefield, "the shield went instead");
}

#[test]
fn swarming_of_moria_makes_treasure_and_an_army() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Swarming of Moria");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    let army = tokens(&g, 0, "Orc Army");
    assert_eq!(army.len(), 1);
    assert_eq!(g.obj(army[0]).counters, 2);
}

#[test]
fn dunland_crebain_amasses_onto_its_army() {
    let mut g = game2();
    let a = hand(&mut g, 0, "Dunland Crebain");
    cast_with(&mut g, a, first);
    let b = hand(&mut g, 0, "Dunland Crebain");
    cast_with(&mut g, b, first);
    let army = tokens(&g, 0, "Orc Army");
    assert_eq!(army.len(), 1);
    assert_eq!(g.obj(army[0]).counters, 4);
}

#[test]
fn overeager_apprentice_discards_and_sacrifices_for_three_black() {
    let mut g = game2();
    let a = put(&mut g, 0, "Overeager Apprentice");
    let card = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(a, 0, card));
    settle(&mut g);
    assert_eq!(
        (g.obj(a).zone, g.obj(card).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
    let black = g.players[0]
        .pool
        .iter()
        .filter(|m| m.colors == [false, false, true, false, false])
        .count();
    assert!(black >= 3, "{black}");
}

#[test]
fn solid_ground_earthbends_with_the_extra_counter() {
    let mut g = game2();
    let land = put(&mut g, 0, "Forest");
    let c = hand(&mut g, 0, "Solid Ground");
    cast_with(&mut g, c, pick(vec![obj(land)]));
    assert!(g.types_of(land).creature);
    assert_eq!(g.obj(land).counters, 4, "three plus one");
}

#[test]
fn dragon_mantle_draws_and_grants_firebreathing() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Dragon Mantle");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    assert_eq!(hand_len(&g, 0), n);
    let ability = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, _) if *x == bears || *x == c));
    act(&mut g, ability.expect("the granted ability"));
    settle(&mut g);
    assert_eq!(g.power(bears), 3);
}

#[test]
fn every_lane_w5_o_card_is_supported() {
    // Parked, one line per card:
    // Saheeli Rai: [needs:copy] -2 token copy "except it's an artifact" with haste and end-step exile; -7 search for different-named artifacts/creatures.
    // Gandalf, Party Guest: [needs:count][needs:zone-cast] free cast with X equal to twice the legendary Wizards.
    // Vesuvan Duplimancy: [needs:copy] token copy of the single artifact/creature you control a spell targets, nonlegendary.
    // Kellan Joins Up: [needs:zone-cast][needs:other] exile-from-hand plot + "legendary creature enters" trigger.
    // Merry, Esquire of Rohan: [needs:other] first strike while equipped; attacking with another legendary creature trigger.
    // Atreus, Impulsive Son: [needs:counters][needs:count] experience counters.
    // Galadriel of Lothlórien: [needs:other] Ring-tempts ring-bearer choice + scry trigger on the ring-bearer.
    // Ancient Animus: [needs:branch] extra counter only if the creature is legendary.
    // Thassa's Intervention: [needs:count] look at X, up to two to hand / counter unless pays twice X.
    // Wrath of the Skies: [needs:count] pay any amount of energy, destroy each with mana value equal.
    // Huatli, the Sun's Heart: [needs:other] each creature you control assigns combat damage equal to toughness.
    // Cosmic Rebirth: [needs:branch] mana value 3 or less onto the battlefield, else to hand.
    // Whispering Specter: [needs:count] discard a card per poison counter.
    // Fblthp, the Lost: [needs:branch] draws two if it entered from your library or was cast from it.
    // Samut, Vizier of Naktamun: [needs:branch] "if that creature entered this turn".
    // Invoke Justice: [needs:counters][needs:choice] distribute four +1/+1 counters among any number of creatures/Vehicles.
    // Kitnap: [needs:counters][needs:branch] gift; three stun counters unless the gift was promised.
    // Spark of Creativity: [needs:branch] damage or impulse play, chosen after the exile.
    // Jan Jansen, Chaos Crafter: [needs:cost][needs:token=1/1 colorless Construct artifact creature] sacrifice an artifact creature / a noncreature artifact costs.
    // Orcus, Prince of Undeath: [needs:count] X-cost pieces.
    // Loran, Disciple of History: [needs:other] "Loran or another legendary creature you control enters" trigger.
    // Demon's Horn: [needs:other] "a player casts a black spell" trigger.
    // Hex Parasite: [needs:counters] remove X counters of any kinds, +1/+0 per counter removed.
    // Barrin, Tolarian Archmage: [needs:other] "a permanent was put into your hand from the battlefield this turn" end-step condition.
    // Shadow of the Grave: [needs:other] return each card you cycled or discarded this turn.
    // Scorn-Blade Berserker: [needs:keyword-trigger] backup granting the triggered ability.
    // Dragon Throne of Tarkir: [needs:count] the equipped creature's greatest power.
    // Fleshtaker: [needs:other] "sacrifice another creature" trigger (YouSacrifice also fires on itself).
    // Scheming Fence: [needs:other] chosen-permanent ability shutdown and ability copy.
    // Analyze the Pollen: [needs:cost] collect evidence 8 alternative branch.
    // Tilonalli's Summoner: [needs:keyword-trigger][needs:count] ascend; X tapped and attacking Elementals.
    // Ib Halfheart, Goblin Tactician: [needs:cost] sacrifice two Mountains; becomes-blocked sacrifice trigger.
    // Outland Liberator // Frenzied Trapbreaker: [needs:other] daybound/nightbound.
    // Jhoira of the Ghitu: [needs:zone-cast][needs:counters] gives suspend to an exiled card.
    // Decimator of the Provinces: [needs:cost] emerge.
    // Tin Street Dodger: [needs:other] "can't be blocked except by creatures with defender".
    // Shield-Wall Sentinel: [needs:other] search for a creature card with defender.
    // Damping Sphere: [needs:cost] per-spell tax + land mana replacement.
    // Consign to Memory: [needs:copy] replicate; counter target triggered ability.
    // Tangle Wire: [needs:counters][needs:choice] fading; tap one per fade counter.
    // Storage Matrix: [needs:choice] untap-step type choice.
    // Michiko Konda, Truth Seeker: [needs:other] "a source an opponent controls deals damage to you" trigger.
    // Frozen Aether: [needs:other] opponents' basic lands enter tapped (only nonbasics today).
    // Kismet: [needs:other] opponents' basic lands enter tapped (only nonbasics today).
    // Soul Partition: [needs:zone-cast] owner may play it from exile with a tax.
    // Pestilent Cauldron // Restorative Burst: [needs:other] transforming card; mill equal to life gained this turn.
    // Insidious Dreams: [needs:count] discard X, search for X.
    // Vision, Spectral Synthezoid: [needs:zone-cast] free noncreature/Robot cast once each turn.
    // Freestrider Lookout: [needs:other] commit-a-crime trigger.
    // Tadeas, Juniper Ascendant: [needs:other] hexproof unless attacking; can't be blocked by greater power.
    // Michiko's Reign of Truth // Portrait of Michiko: [needs:other] saga that transforms.
    // Mindleech Mass: [needs:zone-cast] cast from that player's hand free.
    // Gnarlroot Trapper: [needs:cost] Elf-only restricted mana.
    // Hei Bai, Forest Guardian: [needs:count][needs:token=1/1 colorless Spirit "can't block or be blocked by non-Spirit creatures"] reveal-until Shrine; per legendary enchantment.
    // Squall, Gunblade Duelist: [needs:choice] chosen number.
    // Grand Architect: [needs:cost] tap an untapped blue creature cost; artifact-only mana.
    // Maestros Ascendancy: [needs:zone-cast] cast from graveyard by sacrificing a creature.
    // Invasion of Fiora // Marchesa, Resolute Monarch: [needs:other] battle.
    // Kinzu of the Bleak Coven: [needs:copy] 1/1 toxic copy of the dead creature.
    // Jeska, Thrice Reborn: [needs:count] loyalty per commander cast; triple damage.
    // Caves of Chaos Adventurer: [needs:other] initiative + dungeon-completed branch.
    // Waltz of Rage: [needs:other] damage to each other creature, die-exile delayed trigger.
    // Surgical Extraction: [needs:other] search graveyard, hand and library for same name.
    // Nuisance Engine: [needs:token=0/1 colorless Pest artifact creature] the shared Pest is a 1/1 black-green.
    // Tournament Grounds: [needs:cost] Knight/Equipment-only restricted mana.
    // Reality Acid: [needs:counters] vanishing on an Aura; enchanted permanent sacrificed when it leaves.
    // Malcator, Purity Overseer: [needs:count][needs:token=3/3 colorless Phyrexian Golem artifact creature] three artifacts entered this turn.
    // Triskaidekaphobia: [needs:other] exactly-13-life loss.
    // Thing Swing: [needs:cost] cost reduction if it targets a Hero you control; two creature targets of different controllers.
    // Equilibrium: [needs:branch] "you may pay {1}. If you do" on a cast trigger.
    // Gustha Ebbasdotter: [needs:other] first spell during each opponent's turn.
    // Blanchwood Prowler: [needs:branch] land to hand else counter.
    // Titania's Command: [needs:choice] choose two of four modes.
    // Kaito, Bane of Nightmares: [needs:other] planeswalker creature during your turn, emblem.
    // Aurelia's Fury: [needs:other] divided X damage, tap and silence those dealt damage.
    // Life Finds a Way: [needs:copy] populate.
    // Domri, Chaos Bringer: [needs:other] riot-granting mana.
    // Fire Nation Salvagers: [needs:other] creatures with counters connect: reanimate from that player's graveyard.
    // Ruin-Lurker Bat: [needs:other] descended this turn.
    // Road // Ruin: [needs:other] split card halves.
    // Aurelia, Exemplar of Justice: [needs:branch] trample if red, vigilance if white.
    // Azor, the Lawbringer: [needs:other] opponents can't cast instants/sorceries next turn; pay X.
    // Twist Reality: [needs:other] standalone manifest dread.
    // Foreboding Fruit: [needs:branch] adamant black.
    // Tectonic Split: [needs:cost] sacrifice half your lands.
    // Mysterio's Mirage: [needs:other][needs:token=3/3 blue Illusion Villain creature] discarded a card this turn.
    // Mathise, Surge Channeler: [needs:random] d20.
    // Wild Mongrel: [needs:choice] becomes the color of your choice.
    // Breaker of Armies: [needs:other] all creatures able to block it do so.
    // Sunshot Militia: [needs:cost] tap two untapped artifacts/creatures.
    // Eidolon of the Great Revel: [needs:other] any player casts a mana value 3 or less spell, damage to that player.
    // Shardmage's Rescue: [needs:other] hexproof while the Aura entered this turn.
    // Jade Monolith: [needs:other] damage redirection.
    // Shadow of the Enemy: [needs:zone-cast] cast from exile with any mana.
    // Forerunner of the Coalition: [needs:other] search for a Pirate card to the top.
    // City of Solitude: [needs:other] only during their own turns.
    // Words of Waste: [needs:other] draw replacement.
    // Release the Gremlins: [needs:count][needs:token=2/2 red Gremlin creature] X targets.
    // Mind Twist: [needs:random] discard X at random.
    // Devastating Mastery: [needs:cost][needs:choice] alternative cost; opponent chooses two to return.
    // Vivien's Invocation: [needs:other] put creature from top seven, damage by it.
    // Explorer's Cache: [needs:counters] move a +1/+1 counter.
    // Vile Consumption: [needs:other] grants each creature an upkeep pay-life-or-sacrifice.
    // Even the Odds: [needs:other] cast only if you control fewer creatures than each opponent.
    // Golos, Tireless Pilgrim: [needs:zone-cast] play the top three free.
    // Butcher of the Horde: [needs:choice] choice of vigilance, lifelink or haste.
    // Ringwraiths: [needs:branch] legendary loses 3; return when the Ring tempts you.
    // Ill-Gotten Gains: [needs:choice] each player returns up to three.
    // Leyline of Resonance: [needs:copy] copy single-target spells; opening hand.
    // Magnetic Theft: [needs:other] attach target Equipment to target creature.
    // Through the Breach: [needs:other] splice; hand to battlefield with sacrifice.
    // Elite Spellbinder: [needs:zone-cast] owner may cast it from exile for {2} more.
    // Insight: [needs:other] opponent casts a green spell trigger.
    // Evil Twin: [needs:copy] copy with an added ability.
    // Zimone and Dina: [needs:other] second card drawn each turn trigger.
    // Renegade Doppelganger: [needs:copy] becomes a copy until end of turn.
    // Colossal Rattlewurm: [needs:other] flash while you control a Desert.
    // Hand of Emrakul: [needs:cost] sacrifice four Eldrazi Spawn.
    // Starlit Soothsayer: [needs:other] gained or lost life this turn.
    // Paranormal Analyst: [needs:other] manifest dread trigger.
    // Valgavoth's Onslaught: [needs:count] manifest dread X times.
    // Deliver Unto Evil: [needs:choice] opponent chooses two.
    // Tarnation Vista: [needs:choice] chosen color; monocolored count.
    // Anvil of Bogardan: [needs:other] each player's draw step extra draw/discard.
    // Contest of Claws: [needs:other] excess damage discover.
    // Kazandu Mammoth // Kazandu Valley: [needs:other] modal land back face.
    // Elrond, Master of Healing: [needs:count] up to X targets by cards scried.
    // Arwen's Gift: [needs:cost] cost reduction for two legendary creatures.
    // Greenhilt Trainee: [needs:other] activate only if its power is 4 or greater.
    // Siege Veteran: [needs:other] "another nontoken Soldier you control dies" trigger.
    // Anara, Wolvid Familiar: [needs:other] commanders you control indestructible during your turn.
    // Palliation Accord: [needs:counters] palliation counters.
    // Golden-Tail Trainer: [needs:count][needs:cost] reductions by power; modified pump.
    // Mishra, Tamer of Mak Fawa: [needs:cost] granted ward-sacrifice and unearth.
    // Avatar Roku, Firebender: [needs:other] mana kept until end of combat.
    // Mega Flare: [needs:count] per-opponent targets, greatest power.
    // Leyline Immersion: [needs:cost] five mana in any combination, spells only.
    // Simic Guildmage: [needs:counters] move counters / Auras.
    // Gev, Scaled Scorch: [needs:count] counters per opponent who lost life.
    // Exuberant Fuseling: [needs:counters] oil counters.
    // Oblivion's Hunger: [needs:branch] draw if it has a +1/+1 counter.
    // Barbed Shocker: [needs:count] discard hand, draw that many.
    // Scrap Welder: [needs:cost] sacrifice an artifact with mana value X.
    // Owen Grady, Raptor Trainer: [needs:counters][needs:choice] keyword counter of your choice.
    // Bumi's Feast Lecture: [needs:count] earthbend twice the Foods.
    // Nadier, Agent of the Duskenel: [needs:count] tokens on leaving.
    // Brinelin, the Moon Kraken: [needs:other] cast a spell with mana value 6 or greater trigger.
    // Fumulus, the Infestation: [needs:other] a player sacrifices a nontoken creature trigger.
    // Forensic Researcher: [needs:cost] collect evidence 3.
    // Kari Zev's Expertise: [needs:zone-cast] free spell from hand.
    // Keleth, Sunmane Familiar: [needs:other] a commander you control attacks trigger.
    // Storm Cauldron: [needs:other] tapped-for-mana return trigger.
    // Salvaging Station: [needs:other] untap on any creature death; small-artifact reanimation.
    // Noxious Field: [needs:other] Aura granting a land damage ability.
    // Svella, Ice Shaper: [needs:token=colorless snow artifact named Icy Manalith "{T}: Add one mana of any color."][needs:zone-cast] free cast from top four.
    // Return to Action: [needs:other] granted dies-return trigger with lifelink.
    // Ruthless Negotiation: [needs:branch] draw if cast from a graveyard.
    // Rite of Consumption: [needs:cost] sacrifice a creature as an additional cost, damage by its power.
    // Fatal Grudge: [needs:choice] each opponent sacrifices a permanent sharing a type.
    // Varolz, the Scar-Striped: [needs:cost] scavenge granted to graveyard creatures.
    // Esior, Wardwing Familiar: [needs:cost] tax on spells targeting your commanders.
    // Fire Nation Turret: [needs:counters] fifty charge counters; firebending.
    // Patron of the Moon: [needs:cost] offering.
    // Wand of Vertebrae: [needs:other] shuffle up to five target graveyard cards with no player target.
    // Song-Mad Treachery // Song-Mad Ruins: [needs:other] modal land back face.
    // Soot Imp: [needs:other] a player casts a nonblack spell trigger.
    // Avatar Kyoshi, Earthbender: [needs:other] earthbend 8 then untap that land.
    // Cracked Earth Technique: [needs:other] two earthbends with one return trigger, untested.
    // Rofellos's Gift: [needs:count] reveal green cards, return per card.
    // Equinox: [needs:other] counter a spell that would destroy a land.
    // Seismic Tutelage: [needs:counters] double the counters on the enchanted creature.
    // Giant-Man, Gargantuan Genius: [needs:count] {G} per power 4+ creature.
    // Blot Out the Sky: [needs:count][needs:token=2/1 white and black Inkling with flying] X tapped tokens.
    // Obzedat, Ghost Council: [needs:other] exile and return at the next upkeep with haste.
    // Windshaper Planetar: [needs:multiplayer] reselect attack targets.
    // Tax Collector: [needs:other] detain; opponents' spells taxed until your next turn.
    // Quiet Speculation: [needs:other] search for flashback cards.
    // Bolg, Erebor's Reckoning: [needs:other] each-combat team and opponent pumps.
    // Storm of Saruman: [needs:copy] copy the second spell, nonlegendary.
    // Isildur's Fateful Strike: [needs:branch] exile hand if more than four cards.
    // Falthis, Shadowcat Familiar: [needs:other] commanders you control have menace and deathtouch.
    // Elite Arcanist: [needs:copy] copy the exiled instant.
    // Monk Class: [needs:other] Class levels with cost reduction.
    // Satoru Umezawa: [needs:other] ninjutsu-activation trigger; ninjutsu for all creatures.
    // Dokuchi Silencer: [needs:branch] reflexive discard-a-creature trigger.
    // Covert Technician: [needs:count] artifact with mana value up to that damage.
    // Virtus the Veiled: [needs:other] partner with; lose half life.
    // Staff of Eden, Vault's Key: [needs:other] legendary permanent reanimation from any graveyard; draw per legendary.
    // Annihilating Glare: [needs:cost] pay {4} or sacrifice an artifact or creature.
    // Chaos Shrine's Black Crystal: [needs:other] exile dying creatures, return one at upkeep.
    // Invasion of Shandalar // Leyline Surge: [needs:other] battle.
    // Starscream, Power Hungry // Starscream, Seeker Leader: [needs:other] More Than Meets the Eye; monarch.
    // Barbed Servitor: [needs:other] suspect; dealt-damage trigger.
    // Baboon Spirit: [needs:token=1/1 colorless Spirit "can't block or be blocked by non-Spirit creatures"] nontoken Spirit enters trigger.
    // Intellect Devourer: [needs:zone-cast] exile until it leaves; play those cards.
    // Wizened Snitches: [needs:other] top card revealed.
    // Dissection Tools: [needs:other] manifest dread then attach; equip by sacrifice.
    // Lord Skitter's Butcher: [needs:branch][needs:token=1/1 black Rat "This token can't block."] optional sacrifice mode.
    // Treacherous Blessing: [needs:other] sacrifice when it becomes a target.
    // Dragon Turtle: [needs:other] tap and doesn't untap during next untap step.
    // Gandalf, Friend of the Shire: [needs:other] sorceries as though they had flash; Ring-bearer-other-than-Gandalf trigger.
    // Fblthp, Lost on the Range: [needs:zone-cast] plot from the top of your library.
    for name in bolt_cards::scripts::W5_O_SCRIPTED {
        supported(name);
    }
}
