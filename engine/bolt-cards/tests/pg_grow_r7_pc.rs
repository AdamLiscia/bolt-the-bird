//! Pool-grow round 7 (lane PC): the 49 cards of grow_rounds.json[6]. Engine pieces in game/gr_pc7.rs.
//! Cards whose text mentions opponents or players are also tested at 4 seats.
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

fn game4() -> Game {
    game_n(4)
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

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .count()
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

/// The players offered as targets now.
fn player_targets(g: &Game) -> Vec<usize> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Player(q)) => Some(q),
            _ => None,
        })
        .collect()
}

fn decision(g: &Game) -> Decision {
    g.decision
        .clone()
        .unwrap_or_else(|| panic!("no decision: {:?}", g.pending))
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

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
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

/// Taps all of `p`'s lands except `keep` of the land named `name`.
fn only_lands(g: &mut Game, p: usize, name: &str, keep: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    let mut kept = 0;
    for x in lands {
        if g.def_of(x).name == name && kept < keep {
            kept += 1;
            continue;
        }
        g.objects[x.0 as usize].tapped = true;
    }
}

/// The mana in `p`'s pool that can be `color` (WUBRG index).
fn pool_can(g: &Game, p: usize, color: usize) -> usize {
    g.players[p].pool.iter().filter(|m| m.colors[color]).count()
}

fn lands(g: &Game, p: usize) -> usize {
    g.permanents(p).filter(|&x| g.types_of(x).land).count()
}

/// The activation of `id`'s ability `n` offered now.
fn activate(g: &mut Game, id: ObjId, n: usize) {
    let a = Action::Activate(id, n);
    assert!(
        g.legal_actions().contains(&a),
        "{a:?} not offered: {:?}",
        g.legal_actions()
    );
    act(g, a);
}

#[test]
fn every_round_seven_card_is_supported() {
    for &name in bolt_cards::scripts::PG_GROW_R7_PC_SCRIPTED {
        supported(name);
    }
}

fn free_cast(g: &mut Game, cards: &[ObjId]) {
    let mut guard = 0;
    while let Pending::FreeCast(_) = g.pending {
        guard += 1;
        assert!(guard < 20);
        let l = g.legal_actions();
        let a = cards
            .iter()
            .map(|&c| Action::Cast(c))
            .find(|a| l.contains(a))
            .unwrap_or(Action::PassPriority);
        act(g, a);
        while matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_)) {
            let a = first(g);
            act(g, a);
        }
    }
    run(g, first);
}

/// Casts Languish (all creatures get -4/-4) from `p`'s hand.
fn languish(g: &mut Game, p: usize) {
    let l = hand(g, p, "Languish");
    cast_with(g, l, first);
}

#[test]
fn grown_tokens_have_their_printed_colors_and_the_pest_gains_life() {
    let mut g = game2();
    let m = hand(&mut g, 0, "Moseo, Vein's New Dean");
    cast_with(&mut g, m, first);
    let pest = named(&g, 0, "Pest")[0];
    assert_eq!(g.colors_of(pest), [false, false, true, false, true]);
    g.objects[pest.0 as usize].since_turn = 0;
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(pest));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, first);
    assert_eq!(life(&g)[0], 41, "Whenever this token attacks, you gain 1 life.");
}

#[test]
fn afterlife_insurance_makes_a_spirit_for_each_creature_that_dies() {
    let mut g = game2();
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Grizzly Bears");
    let ai = hand(&mut g, 0, "Afterlife Insurance");
    let before = g.players[0].hand.len();
    cast_with(&mut g, ai, first);
    assert_eq!(g.players[0].hand.len(), before, "cast one, drew one");
    languish(&mut g, 0);
    assert_eq!(
        tokens(&g, 0, "Spirit"),
        2,
        "only the caster's creatures had afterlife"
    );
    assert_eq!(tokens(&g, 1, "Spirit"), 0);
}

#[test]
fn ainok_strike_leader_makes_a_goblin_attacking_each_opponent() {
    for n in [2, 4] {
        let mut g = multi(n);
        let a = put(&mut g, 0, "Ainok Strike Leader");
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
        act(&mut g, Action::Attack(a));
        act(&mut g, Action::FinishAttacks);
        run(&mut g, first);
        assert_eq!(tokens(&g, 0, "Goblin"), n - 1, "{n} seats");
        let attacking = g.combat.as_ref().map_or(0, |c| c.attackers.len());
        assert_eq!(attacking, n, "{n} seats: the Goblins attack too");
    }
}

#[test]
fn ainok_strike_leader_sacrificed_makes_tokens_indestructible() {
    let mut g = game2();
    let a = put(&mut g, 0, "Ainok Strike Leader");
    let m = hand(&mut g, 0, "Moseo, Vein's New Dean");
    cast_with(&mut g, m, first);
    let pest = named(&g, 0, "Pest")[0];
    activate(&mut g, a, 0);
    run(&mut g, first);
    assert!(g.keywords(pest).has(Keywords::INDESTRUCTIBLE));
    languish(&mut g, 0);
    assert_eq!(tokens(&g, 0, "Pest"), 0, "-4/-4 still kills it");
}

#[test]
fn bloodghast_returns_on_landfall_and_has_haste_at_ten_life() {
    let mut g = game2();
    let b = graveyard(&mut g, 0, "Bloodghast");
    let land = hand(&mut g, 0, "Swamp");
    act(&mut g, Action::PlayLand(land));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
    assert!(!g.keywords(b).has(Keywords::HASTE));
    g.players[1].life = 10;
    assert!(g.keywords(b).has(Keywords::HASTE));
    // On the battlefield, landfall doesn't trigger it.
    let land = hand(&mut g, 0, "Swamp");
    g.players[0].lands_played = 0;
    act(&mut g, Action::PlayLand(land));
    assert!(g.triggered.is_empty() && g.items.is_empty());
}

#[test]
fn body_of_research_counts_the_library() {
    let mut g = game2();
    let b = hand(&mut g, 0, "Body of Research");
    let n = g.players[0].library.len() as i32;
    cast_with(&mut g, b, first);
    let f = named(&g, 0, "Fractal")[0];
    assert_eq!(g.power(f), n);
}

#[test]
fn boggart_trawler_exiles_a_graveyard() {
    let mut g = game2();
    graveyard(&mut g, 1, "Grizzly Bears");
    graveyard(&mut g, 1, "Languish");
    let b = hand(&mut g, 0, "Boggart Trawler // Boggart Bog");
    cast_with(&mut g, b, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Player(1))) {
            Action::Target(Target::Player(1))
        } else {
            l[0]
        }
    });
    assert!(g.players[1].graveyard.is_empty());
}

#[test]
fn call_the_coppercoats_counts_each_targeted_opponents_creatures() {
    let mut g = game_n(4);
    put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 2, "Grizzly Bears");
    put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Call the Coppercoats");
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, pick(vec![Target::Player(1), Target::Player(2)]));
    assert_eq!(tokens(&g, 0, "Human Soldier"), 3);
}

#[test]
fn cosmogrand_zenith_triggers_on_the_second_spell() {
    let mut g = game2();
    put(&mut g, 0, "Cosmogrand Zenith");
    let a = hand(&mut g, 0, "Withering Torment");
    let b = hand(&mut g, 0, "Withering Torment");
    let x = put(&mut g, 1, "Grizzly Bears");
    let y = put(&mut g, 1, "Grizzly Bears");
    cast_with(&mut g, a, pick(vec![Target::Object(x)]));
    assert_eq!(tokens(&g, 0, "Human Soldier"), 0);
    cast_with(&mut g, b, pick(vec![Target::Object(y)]));
    assert_eq!(tokens(&g, 0, "Human Soldier"), 2);
}

#[test]
fn dragons_approach_finds_a_dragon_with_four_more_in_the_graveyard() {
    for n in [2, 4] {
        let mut g = game_n(n);
        for _ in 0..4 {
            graveyard(&mut g, 0, "Dragon's Approach");
        }
        top(&mut g, 0, "Knollspine Dragon");
        let d = hand(&mut g, 0, "Dragon's Approach");
        cast_with(&mut g, d, yes_or_first);
        for q in 1..n {
            assert_eq!(life(&g)[q], 37, "{n} seats");
        }
        assert_eq!(named(&g, 0, "Knollspine Dragon").len(), 1, "{n} seats");
        assert_eq!(g.obj(d).zone, Zone::Exile);
    }
}

#[test]
fn endrek_sahr_makes_thrulls_and_dies_at_seven() {
    let mut g = game2();
    let e = put(&mut g, 0, "Endrek Sahr, Master Breeder");
    let c = hand(&mut g, 0, "Gisa, the Hellraiser");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Thrull"), 5);
    assert_eq!(g.obj(e).zone, Zone::Battlefield);
    let c = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Thrull"), 7);
    assert_eq!(g.obj(e).zone, Zone::Graveyard, "seven Thrulls: sacrificed");
}

#[test]
fn feign_death_returns_the_creature_tapped_with_a_counter() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let f = hand(&mut g, 0, "Feign Death");
    cast_with(&mut g, f, pick(vec![Target::Object(b)]));
    languish(&mut g, 0);
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
    assert!(g.obj(b).tapped);
    assert_eq!(g.obj(b).counters, 1);
}

#[test]
fn gaius_van_baelsar_makes_each_player_sacrifice_the_chosen_kind() {
    for n in [2, 4] {
        for (mode, kind) in [(0u8, "token"), (2u8, "enchantment")] {
            let mut g = game_n(n);
            for p in 0..n {
                put(&mut g, p, "Infernal Genesis");
                put(&mut g, p, "Grizzly Bears");
            }
            let m = hand(&mut g, 0, "Moseo, Vein's New Dean");
            cast_with(&mut g, m, first);
            let gaius = hand(&mut g, 0, "Gaius van Baelsar");
            cast_with(&mut g, gaius, |g: &Game| {
                if matches!(g.decision, Some(Decision::ChooseMode)) {
                    Action::Mode(mode)
                } else {
                    first(g)
                }
            });
            if kind == "token" {
                assert_eq!(tokens(&g, 0, "Pest"), 0, "{n} seats");
                assert_eq!(
                    named(&g, 1, "Grizzly Bears").len(),
                    1,
                    "{n} seats: no token, nothing"
                );
            } else {
                for p in 0..n {
                    assert!(named(&g, p, "Infernal Genesis").is_empty(), "{n} seats");
                }
            }
        }
    }
}

#[test]
fn gisa_pumps_skeletons_and_zombies_and_makes_zombies_on_a_crime() {
    let mut g = game2();
    put(&mut g, 0, "Gisa, the Hellraiser");
    let m = put(&mut g, 0, "Moseo, Vein's New Dean");
    assert_eq!(g.power(m), 3, "a Skeleton");
    assert!(g.keywords(m).has(Keywords::MENACE));
    let k = hand(&mut g, 0, "Knollspine Dragon");
    cast_with(&mut g, k, no_or_first);
    assert_eq!(
        tokens(&g, 0, "Zombie Rogue"),
        2,
        "targeting an opponent is a crime"
    );
    let z = named(&g, 0, "Zombie Rogue")[0];
    assert!(g.obj(z).tapped);
    assert_eq!(g.power(z), 3);
}

#[test]
fn gisas_ward_costs_two_mana_and_two_life() {
    let mut g = game2();
    let gisa = put(&mut g, 1, "Gisa, the Hellraiser");
    let w = hand(&mut g, 0, "Withering Torment");
    act(&mut g, Action::Cast(w));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(gisa))) {
            Action::Target(Target::Object(gisa))
        } else if l.contains(&Action::Yes) {
            Action::Yes
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(gisa).zone, Zone::Graveyard);
    assert_eq!(life(&g)[0], 40 - 2 - 2, "2 for Withering Torment, 2 for the ward");
}

#[test]
fn gwennas_mana_pays_only_for_creatures() {
    let mut g = game2();
    let gw = put(&mut g, 0, "Gwenna, Eyes of Gaea");
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    for x in lands {
        g.objects[x.0 as usize].tapped = true;
    }
    let w = hand(&mut g, 0, "Withering Torment");
    put(&mut g, 1, "Grizzly Bears");
    assert!(!g.legal_actions().contains(&Action::Cast(w)));
    let bears = hand(&mut g, 0, "Grizzly Bears");
    assert!(g.legal_actions().contains(&Action::Cast(bears)));
    let _ = gw;
}

#[test]
fn gwenna_grows_and_untaps_on_a_big_creature_spell() {
    let mut g = game2();
    let gw = put(&mut g, 0, "Gwenna, Eyes of Gaea");
    g.objects[gw.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Trumpeting Carnosaur");
    cast_with(&mut g, c, no_or_first);
    assert_eq!(g.obj(gw).counters, 1);
    assert!(!g.obj(gw).tapped);
}

#[test]
fn indoraptor_has_bloodthirst_x_and_its_enrage_hits_an_opponent() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let d = hand(&mut g, 0, "Dragon's Approach");
        cast_with(&mut g, d, no_or_first);
        let i = hand(&mut g, 0, "Indoraptor, the Perfect Hybrid");
        cast_with(&mut g, i, first);
        let x = 3 * (n as i32 - 1);
        assert_eq!(g.obj(i).counters, x, "{n} seats");
        let before: i32 = life(&g)[1..].iter().sum();
        let s = hand(
            &mut g,
            0,
            "Shatterskull Smashing // Shatterskull, the Hammer Pass",
        );
        act(&mut g, Action::CastX(s, 1));
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            if l.contains(&Action::Target(Target::Object(i))) {
                Action::Target(Target::Object(i))
            } else if l.contains(&Action::No) {
                Action::No
            } else {
                l[0]
            }
        });
        let after: i32 = life(&g)[1..].iter().sum();
        assert_eq!(
            before - after,
            3 + x,
            "{n} seats: no creature to sacrifice, the damage"
        );
    }
}

#[test]
fn infernal_genesis_mills_each_player_and_makes_minions() {
    let mut g = game2();
    put(&mut g, 0, "Infernal Genesis");
    top(&mut g, 1, "Languish");
    advance(&mut g, |g| g.active == 1 && g.step == Step::Draw);
    assert_eq!(tokens(&g, 1, "Minion"), 4, "Languish has mana value 4");
}

#[test]
fn jumbo_cactuar_attacks_for_ten_thousand() {
    let mut g = game2();
    let j = put(&mut g, 0, "Jumbo Cactuar");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(j));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, first);
    assert_eq!(g.power(j), 10000);
}

#[test]
fn karns_temporal_sundering_needs_a_legend_and_bounces() {
    let mut g = game2();
    let k = hand(&mut g, 0, "Karn's Temporal Sundering");
    assert!(
        !g.legal_actions().contains(&Action::Cast(k)),
        "a legendary sorcery"
    );
    put(&mut g, 0, "Gisa, the Hellraiser");
    let b = put(&mut g, 1, "Grizzly Bears");
    cast_with(&mut g, k, pick(vec![Target::Player(0), Target::Object(b)]));
    assert_eq!(g.obj(b).zone, Zone::Hand);
    assert_eq!(g.obj(k).zone, Zone::Exile);
}

#[test]
fn knollspine_dragon_draws_the_damage_dealt_this_turn() {
    let mut g = game2();
    let d = hand(&mut g, 0, "Dragon's Approach");
    cast_with(&mut g, d, no_or_first);
    hand(&mut g, 0, "Languish");
    let k = hand(&mut g, 0, "Knollspine Dragon");
    cast_with(&mut g, k, yes_or_first);
    assert_eq!(g.players[0].hand.len(), 3);
    assert!(g.players[0].hand.iter().all(|&c| g.def_of(c).name != "Languish"));
}

#[test]
fn languish_kills_every_four_toughness_creature() {
    for n in [2, 4] {
        let mut g = game_n(n);
        for p in 0..n {
            put(&mut g, p, "Gaius van Baelsar");
        }
        let j = put(&mut g, 0, "Jumbo Cactuar");
        languish(&mut g, 0);
        for p in 0..n {
            assert!(named(&g, p, "Gaius van Baelsar").is_empty(), "{n} seats");
        }
        assert_eq!(g.obj(j).zone, Zone::Battlefield);
    }
}

#[test]
fn locket_of_yesterdays_discounts_namesakes() {
    let mut g = game2();
    put(&mut g, 0, "Locket of Yesterdays");
    graveyard(&mut g, 0, "Withering Torment");
    graveyard(&mut g, 0, "Withering Torment");
    put(&mut g, 1, "Grizzly Bears");
    only_lands(&mut g, 0, "Swamp", 1);
    let w = hand(&mut g, 0, "Withering Torment");
    assert!(
        g.legal_actions().contains(&Action::Cast(w)),
        "{{2}}{{B}} less {{2}}"
    );
}

#[test]
fn meathook_massacre_two_sacrifices_and_steals_the_dead() {
    let mut g = game2();
    let b1 = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Meathook Massacre II");
    act(&mut g, Action::CastX(m, 1));
    // Answer: sacrifice, pay for mine, the opponent declines.
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.decision, Some(Decision::MayPayLife { .. })) {
            if g.pending == Pending::Decide(0) {
                Action::Yes
            } else {
                Action::No
            }
        } else {
            l[0]
        }
    });
    let _ = b1;
    assert_eq!(
        named(&g, 0, "Grizzly Bears").len(),
        2,
        "mine back, and theirs stolen"
    );
    assert_eq!(g.obj(b1).controller, 0);
    assert_eq!(life(&g)[0], 37, "paid 3 for mine");
    assert!(named(&g, 1, "Grizzly Bears").is_empty());
    assert!(g.obj(mine).zone == Zone::Battlefield);
    assert!(named(&g, 0, "Grizzly Bears").iter().all(|&x| g.obj(x).finality));
}

#[test]
fn minds_desire_copies_for_each_earlier_spell() {
    let mut g = game2();
    put(&mut g, 1, "Grizzly Bears");
    let w = hand(&mut g, 0, "Withering Torment");
    cast_with(&mut g, w, first);
    let md = hand(&mut g, 0, "Mind's Desire");
    let ex_before = g.exile.len();
    cast_with(&mut g, md, first);
    assert!(
        g.exile.len() >= ex_before + 2,
        "the spell and one copy each exiled a card"
    );
}

#[test]
fn moseo_returns_a_creature_up_to_the_life_gained() {
    let mut g = game2();
    put(&mut g, 0, "Moseo, Vein's New Dean");
    let small = graveyard(&mut g, 0, "Grizzly Bears");
    let big = graveyard(&mut g, 0, "Jumbo Cactuar");
    g.life_gained_this_turn[0] = 2;
    advance(&mut g, |g| {
        g.step == Step::End && matches!(g.pending, Pending::ChooseTarget(_))
    });
    let l = g.legal_actions();
    assert!(l.contains(&Action::Target(Target::Object(small))));
    assert!(
        !l.contains(&Action::Target(Target::Object(big))),
        "mana value 7 > 2"
    );
    act(&mut g, Action::Target(Target::Object(small)));
    run(&mut g, first);
    assert_eq!(g.obj(small).zone, Zone::Battlefield);
}

#[test]
fn myrel_locks_opponents_on_your_turn_and_makes_soldiers() {
    let mut g = game2();
    let my = put(&mut g, 0, "Myrel, Shield of Argive");
    put(&mut g, 0, "Cosmogrand Zenith");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(my));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, first);
    assert_eq!(
        tokens(&g, 0, "Soldier"),
        2,
        "Myrel and Cosmogrand Zenith are Soldiers"
    );
}

#[test]
fn nether_traitor_returns_when_another_creature_dies() {
    let mut g = game2();
    let n = graveyard(&mut g, 0, "Nether Traitor");
    put(&mut g, 0, "Grizzly Bears");
    let l = hand(&mut g, 0, "Languish");
    cast_with(&mut g, l, yes_or_first);
    assert_eq!(g.obj(n).zone, Zone::Battlefield);
    assert!(g.keywords(n).has(Keywords::SHADOW));
}

#[test]
fn omenpath_journey_exiles_lands_and_puts_one_in_each_end_step() {
    let mut g = game2();
    for name in ["Volatile Fault", "Rupture Spire", "Sulfurous Mire"] {
        top(&mut g, 0, name);
    }
    let o = hand(&mut g, 0, "Omenpath Journey");
    cast_with(&mut g, o, first);
    let exiled = g.exile.iter().filter(|&&c| g.types_of(c).land).count();
    assert!(exiled >= 3, "lands with different names: {exiled}");
    let before = lands(&g, 0);
    advance(&mut g, |g| g.step == Step::Cleanup || g.active == 1);
    assert_eq!(lands(&g, 0), before + 1);
}

#[test]
fn pawn_of_ulamog_makes_spawn_for_nontoken_deaths() {
    let mut g = game2();
    let pawn = put(&mut g, 0, "Pawn of Ulamog");
    let b = put(&mut g, 0, "Grizzly Bears");
    let w = hand(&mut g, 0, "Withering Torment");
    cast_with(&mut g, w, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(b))) {
            Action::Target(Target::Object(b))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(tokens(&g, 0, "Eldrazi Spawn"), 1, "another nontoken creature");
    let w = hand(&mut g, 0, "Withering Torment");
    cast_with(&mut g, w, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(pawn))) {
            Action::Target(Target::Object(pawn))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(tokens(&g, 0, "Eldrazi Spawn"), 2, "this creature");
}

#[test]
fn priest_of_forgotten_gods_hits_any_number_of_players() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let pr = put(&mut g, 0, "Priest of Forgotten Gods");
        let a = put(&mut g, 0, "Grizzly Bears");
        let keep = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Jumbo Cactuar");
        for q in 1..n {
            put(&mut g, q, "Grizzly Bears");
        }
        let hand_before = g.players[0].hand.len();
        activate(&mut g, pr, 0);
        // The player picks both creatures for the cost.
        for (k, x) in [a, b].into_iter().enumerate() {
            assert!(
                matches!(g.decision, Some(Decision::SacrificeCreaturesForCost { .. })),
                "{n} seats, pick {k}: {:?}",
                g.decision
            );
            let l = g.legal_actions();
            assert!(!l.contains(&Action::Pick(pr)), "another creature");
            act(&mut g, Action::Pick(x));
        }
        let targets: Vec<Target> = (1..n).map(Target::Player).collect();
        run(&mut g, move |g: &Game| {
            let l = g.legal_actions();
            targets
                .iter()
                .map(|&t| Action::Target(t))
                .find(|a| l.contains(a))
                .unwrap_or(if l.contains(&Action::No) { Action::No } else { l[0] })
        });
        assert_eq!(g.obj(a).zone, Zone::Graveyard, "{n} seats");
        assert_eq!(g.obj(b).zone, Zone::Graveyard, "{n} seats");
        assert_eq!(
            g.obj(keep).zone,
            Zone::Battlefield,
            "{n} seats: not the engine's pick"
        );
        assert!(g.obj(pr).tapped);
        for q in 1..n {
            assert_eq!(life(&g)[q], 38, "{n} seats");
            assert!(named(&g, q, "Grizzly Bears").is_empty(), "{n} seats");
        }
        assert_eq!(g.players[0].hand.len(), hand_before + 1);
    }
}

#[test]
fn rivers_rebuke_bounces_a_players_nonland_permanents() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let l = put(&mut g, 1, "Locket of Yesterdays");
    let r = hand(&mut g, 0, "River's Rebuke");
    cast_with(&mut g, r, pick(vec![Target::Player(1)]));
    assert_eq!(g.obj(b).zone, Zone::Hand);
    assert_eq!(g.obj(l).zone, Zone::Hand);
    assert!(lands(&g, 1) > 0);
}

#[test]
fn semblance_anvil_discounts_spells_sharing_a_type() {
    let mut g = game2();
    hand(&mut g, 0, "Withering Torment");
    let a = hand(&mut g, 0, "Semblance Anvil");
    cast_with(&mut g, a, |g: &Game| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Pick(c) if g.def_of(*c).name == "Withering Torment"))
            .unwrap_or(l[0])
    });
    put(&mut g, 1, "Grizzly Bears");
    only_lands(&mut g, 0, "Swamp", 1);
    let w = hand(&mut g, 0, "Withering Torment");
    assert!(
        g.legal_actions().contains(&Action::Cast(w)),
        "an instant: {{2}} less"
    );
}

#[test]
fn shatterskull_smashing_doubles_at_six() {
    let mut g = game_with(2, 8);
    let a = put(&mut g, 1, "Jumbo Cactuar");
    let s = hand(
        &mut g,
        0,
        "Shatterskull Smashing // Shatterskull, the Hammer Pass",
    );
    act(&mut g, Action::CastX(s, 6));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(a))) {
            Action::Target(Target::Object(a))
        } else if l.contains(&Action::No) {
            Action::No
        } else {
            *l.last().unwrap()
        }
    });
    assert_eq!(g.obj(a).zone, Zone::Graveyard, "12 damage to a 1/7");
}

#[test]
fn silverquill_gives_casualty_and_copies() {
    let mut g = game2();
    put(&mut g, 0, "Silverquill, the Disputant");
    let b = put(&mut g, 0, "Grizzly Bears");
    let t1 = put(&mut g, 1, "Grizzly Bears");
    let t2 = put(&mut g, 1, "Grizzly Bears");
    let w = hand(&mut g, 0, "Withering Torment");
    assert!(g.legal_actions().contains(&Action::CastWith(w, b)));
    act(&mut g, Action::CastWith(w, b));
    let mut used = false;
    run(&mut g, move |g: &Game| {
        let l = g.legal_actions();
        if !used && l.contains(&Action::Target(Target::Object(t1))) {
            used = true;
            Action::Target(Target::Object(t1))
        } else if l.contains(&Action::Target(Target::Object(t2))) {
            Action::Target(Target::Object(t2))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert!(
        named(&g, 1, "Grizzly Bears").is_empty(),
        "the copy chose the other"
    );
    assert_eq!(life(&g)[0], 36);
}

#[test]
fn temporal_extortion_is_countered_if_a_player_pays() {
    for (pay, extra) in [(true, false), (false, true)] {
        let mut g = game2();
        let t = hand(&mut g, 0, "Temporal Extortion");
        act(&mut g, Action::Cast(t));
        run(&mut g, |g: &Game| {
            if matches!(g.decision, Some(Decision::MayPayLife { .. })) && g.pending == Pending::Decide(1) {
                if pay {
                    Action::Yes
                } else {
                    Action::No
                }
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(life(&g)[1], if pay { 20 } else { 40 });
        assert_eq!(!g.extra_turns.is_empty(), extra);
    }
}

#[test]
fn the_masamune_doubles_dying_triggers_and_lures() {
    let mut g = game2();
    let pawn = put(&mut g, 0, "Pawn of Ulamog");
    let m = put(&mut g, 0, "The Masamune");
    activate(&mut g, m, 0);
    run(&mut g, pick(vec![Target::Object(pawn)]));
    put(&mut g, 0, "Grizzly Bears");
    let w = hand(&mut g, 0, "Withering Torment");
    let bears = named(&g, 0, "Grizzly Bears")[0];
    cast_with(&mut g, w, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(bears))) {
            Action::Target(Target::Object(bears))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(tokens(&g, 0, "Eldrazi Spawn"), 2, "Pawn's trigger triggers twice");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(pawn));
    act(&mut g, Action::FinishAttacks);
    assert!(g.keywords(pawn).has(Keywords::FIRST_STRIKE));
}

/// Gandalf the White and The Masamune together (lane MD): each adds one more instance of the original
/// trigger (CR 603.2d), so a legendary creature dying with both out makes Pawn of Ulamog trigger
/// 1 + 1 + 1 = 3 times, not 4 (Gandalf used to copy The Masamune's copy too). Each alone: 2.
#[test]
fn gandalf_and_the_masamune_each_copy_only_the_original_trigger() {
    for seats in [2, 4] {
        for (gandalf, masamune, want) in [
            (true, true, 3),
            (true, false, 2),
            (false, true, 2),
            (false, false, 1),
        ] {
            let mut g = game_n(seats);
            let pawn = put(&mut g, 0, "Pawn of Ulamog");
            if masamune {
                let m = put(&mut g, 0, "The Masamune");
                activate(&mut g, m, 0);
                run(&mut g, pick(vec![Target::Object(pawn)]));
            }
            if gandalf {
                put(&mut g, 0, "Gandalf the White");
            }
            let thalia = put(&mut g, 0, "Thalia, Guardian of Thraben");
            let w = hand(&mut g, 0, "Withering Torment");
            cast_with(&mut g, w, |g: &Game| {
                let l = g.legal_actions();
                if l.contains(&Action::Target(Target::Object(thalia))) {
                    Action::Target(Target::Object(thalia))
                } else {
                    yes_or_first(g)
                }
            });
            assert_eq!(g.obj(thalia).zone, Zone::Graveyard);
            assert_eq!(
                tokens(&g, 0, "Eldrazi Spawn"),
                want,
                "{seats} seats, Gandalf {gandalf}, Masamune {masamune}"
            );
        }
    }
}

#[test]
fn the_skullspore_nexus_makes_a_dinosaur_with_the_total_power() {
    let mut g = game2();
    put(&mut g, 0, "The Skullspore Nexus");
    let gaius = put(&mut g, 0, "Gaius van Baelsar");
    let w = hand(&mut g, 0, "Withering Torment");
    cast_with(&mut g, w, pick(vec![Target::Object(gaius)]));
    let d = named(&g, 0, "Fungus Dinosaur");
    assert_eq!(d.len(), 1);
    assert_eq!((g.power(d[0]), g.toughness(d[0])), (3, 3));
    let m = hand(&mut g, 0, "Moseo, Vein's New Dean");
    cast_with(&mut g, m, first);
    let pest = named(&g, 0, "Pest")[0];
    let w = hand(&mut g, 0, "Withering Torment");
    cast_with(&mut g, w, pick(vec![Target::Object(pest)]));
    assert_eq!(
        named(&g, 0, "Fungus Dinosaur").len(),
        1,
        "a token dying doesn't count"
    );
}

#[test]
fn tinybones_casts_from_the_damaged_players_graveyard_with_any_mana() {
    for n in [2, 4] {
        let mut g = multi(n);
        let t = put(&mut g, 0, "Tinybones, the Pickpocket");
        let card = graveyard(&mut g, 1, "Gaius van Baelsar");
        if n > 2 {
            graveyard(&mut g, 2, "Gaius van Baelsar");
        }
        only_lands(&mut g, 0, "Plains", 4);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
        act(
            &mut g,
            if n > 2 {
                Action::AttackPlayer(t, 1)
            } else {
                Action::Attack(t)
            },
        );
        act(&mut g, Action::FinishAttacks);
        advance(&mut g, |g| {
            matches!(g.pending, Pending::ChooseTarget(_)) || g.step == Step::Main2
        });
        if n > 2 {
            let l = g.legal_actions();
            assert!(!l
                .iter()
                .any(|a| matches!(a, Action::Target(Target::Object(c)) if g.obj(*c).owner == 2)));
        }
        act(&mut g, Action::Target(Target::Object(card)));
        run(&mut g, first);
        free_cast(&mut g, &[card]);
        run(&mut g, first);
        assert_eq!(
            g.obj(card).zone,
            Zone::Battlefield,
            "{n} seats: Plains paid {{B}}{{B}}"
        );
        assert_eq!(g.obj(card).controller, 0);
    }
}

#[test]
fn trumpeting_carnosaur_channels_three_damage() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Trumpeting Carnosaur");
    activate(&mut g, c, 0);
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn valakut_awakening_draws_one_more_than_it_bottoms() {
    let mut g = game2();
    hand(&mut g, 0, "Languish");
    hand(&mut g, 0, "Languish");
    let v = hand(&mut g, 0, "Valakut Awakening // Valakut Stoneforge");
    let before = g.players[0].hand.len();
    let mut picked = 0;
    cast_with(&mut g, v, move |g: &Game| {
        if matches!(g.decision, Some(Decision::HandToBottom { .. })) && picked < 2 {
            picked += 1;
            return g.legal_actions()[0];
        }
        no_or_first(g)
    });
    assert_eq!(g.players[0].hand.len(), before - 1 - 2 + 3);
}

#[test]
fn valakut_needs_five_other_mountains() {
    let mut g = game_with(2, 4);
    put(&mut g, 0, "Valakut, the Molten Pinnacle");
    let m = hand(&mut g, 0, "Mountain");
    act(&mut g, Action::PlayLand(m));
    run(&mut g, yes_or_first);
    assert_eq!(life(&g)[1], 40, "four other Mountains");
    put(&mut g, 0, "Mountain");
    g.players[0].lands_played = 0;
    let m = hand(&mut g, 0, "Mountain");
    act(&mut g, Action::PlayLand(m));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Player(1))) {
            Action::Target(Target::Player(1))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(life(&g)[1], 37);
}

#[test]
fn veilstone_amulet_shields_your_creatures_this_turn() {
    let mut g = game2();
    put(&mut g, 0, "Veilstone Amulet");
    let b = put(&mut g, 0, "Grizzly Bears");
    let l = hand(&mut g, 0, "Locket of Yesterdays");
    act(&mut g, Action::Cast(l));
    let mut guard = 0;
    while !(g.pending == Pending::Priority(1) && g.items.len() == 1 && g.triggered.is_empty()) {
        guard += 1;
        assert!(guard < 20, "{:?}", g.pending);
        act(&mut g, Action::PassPriority);
    }
    let w = hand(&mut g, 1, "Withering Torment");
    assert!(!g.legal_actions().contains(&Action::Cast(w)), "no legal target");
    put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Cast(w));
    assert!(!g.legal_actions().contains(&Action::Target(Target::Object(b))));
}

#[test]
fn veteran_explorer_lets_each_player_search_two_basics() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let v = put(&mut g, 0, "Veteran Explorer");
        for q in 0..n {
            top(&mut g, q, "Forest");
            top(&mut g, q, "Forest");
        }
        let before: Vec<usize> = (0..n).map(|q| lands(&g, q)).collect();
        let _ = v;
        languish(&mut g, 0);
        for q in 0..n {
            assert!(lands(&g, q) >= before[q] + 2, "{n} seats, player {q}");
        }
    }
}

#[test]
fn volatile_fault_destroys_a_nonbasic_and_makes_a_treasure() {
    let mut g = game2();
    let v = put(&mut g, 0, "Volatile Fault");
    let r = put(&mut g, 1, "Rupture Spire");
    activate(&mut g, v, 0);
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(r))) {
            Action::Target(Target::Object(r))
        } else {
            no_or_first(g)
        }
    });
    assert_eq!(g.obj(r).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Treasure"), 1);
}

#[test]
fn will_of_the_mardu_both_modes_with_a_commander() {
    let mut g = game2();
    for _ in 0..3 {
        put(&mut g, 1, "Grizzly Bears");
    }
    let w = hand(&mut g, 0, "Will of the Mardu");
    let both = Action::CastModal(w, 2);
    assert!(
        !g.legal_actions().contains(&both),
        "no commander on the battlefield"
    );
    act(&mut g, Action::CastModal(w, 0));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(tokens(&g, 0, "Warrior"), 3);
}

#[test]
fn withering_torment_destroys_an_enchantment() {
    let mut g = game2();
    let e = put(&mut g, 1, "Infernal Genesis");
    let w = hand(&mut g, 0, "Withering Torment");
    cast_with(&mut g, w, pick(vec![Target::Object(e)]));
    assert_eq!(g.obj(e).zone, Zone::Graveyard);
    assert_eq!(life(&g)[0], 38);
}

#[test]
fn zodiark_halves_non_gods_and_grows_on_each_sacrifice() {
    for n in [2, 4] {
        let mut g = game_n(n);
        for p in 0..n {
            for _ in 0..3 {
                put(&mut g, p, "Grizzly Bears");
            }
        }
        let z = hand(&mut g, 0, "Zodiark, Umbral God");
        cast_with(&mut g, z, first);
        for p in 0..n {
            assert_eq!(
                named(&g, p, "Grizzly Bears").len(),
                2,
                "{n} seats: half of 3, rounded down"
            );
        }
        assert_eq!(g.obj(z).counters, n as i32, "{n} seats");
    }
}

#[test]
fn altar_of_the_wretched_crafts_a_bonemass() {
    let mut g = game2();
    let gaius = put(&mut g, 0, "Gaius van Baelsar");
    let a = hand(&mut g, 0, "Altar of the Wretched // Wretched Bonemass");
    let hand_before = g.players[0].hand.len();
    cast_with(&mut g, a, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(gaius)) {
            Action::Pick(gaius)
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(gaius).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), hand_before - 1 + 3, "drew 3");
    let j = graveyard(&mut g, 0, "Jumbo Cactuar");
    let craft = Action::ActivateWith(a, 0, j);
    assert!(g.legal_actions().contains(&craft), "{:?}", g.legal_actions());
    act(&mut g, craft);
    let more = Action::Pick(gaius);
    if g.legal_actions().contains(&more) {
        act(&mut g, more);
    }
    act(&mut g, Action::Yes);
    run(&mut g, first);
    assert_eq!(g.obj(a).zone, Zone::Battlefield);
    assert_eq!(g.power(a), 1 + 3);
    assert_eq!(g.toughness(a), 4);
}
