//! Lane PB: Wheel of Snakes and The Lich King parks. Scripts in src/scripts/pg_p3_mech.rs; 2 and 4 seats
//! for each card.
#![allow(dead_code, unused_imports, clippy::needless_range_loop)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// A Commander game on the CMD pool (99 Plains each, 40 life) with `seats` seats, at seat 0's
/// first main phase on turn 3. Every seat has 5 of each basic land.
fn game(seats: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = vec![&plains; seats];
    let (a, b) = ([cid("Bello, Bard of the Brambles")], [cid("Ms. Bumbleflower")]);
    let cms: Vec<&[usize]> = (0..seats)
        .map(|i| if i % 2 == 0 { &a[..] } else { &b[..] })
        .collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; bolt_core::game::MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cms, options, 7, 0);
    g.auto_pass = false;
    g.multi_combat = seats > 2;
    for p in 0..seats {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..5 {
                put(&mut g, p, land);
            }
        }
    }
    to_main1(&mut g, 3, 0);
    g
}

fn game4() -> Game {
    game(4)
}

fn to_main1(g: &mut Game, turn: u32, active: usize) {
    g.start_turn(turn, active);
    while g.step != Step::Main1 || !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        step(g);
    }
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Battlefield)
}

fn ready(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = put(g, p, name);
    g.objects[c.0 as usize].since_turn = 0;
    c
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn life(g: &Game) -> Vec<i32> {
    g.players.iter().take(g.n_players()).map(|p| p.life).collect()
}

fn hands(g: &Game) -> Vec<usize> {
    g.players
        .iter()
        .take(g.n_players())
        .map(|p| p.hand.len())
        .collect()
}

fn named(g: &Game, q: usize, name: &str) -> usize {
    g.permanents(q).filter(|&x| g.def_of(x).name == name).count()
}

fn player(q: usize) -> Target {
    Target::Player(q)
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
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

/// Resolves everything; each decision or target answered by `answer(seat, legal)` (None: the first
/// legal answer). Returns the seats asked, in order.
fn settle_with(g: &mut Game, mut answer: impl FnMut(&Game, usize) -> Option<Action>) -> Vec<usize> {
    let mut asked = Vec::new();
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(g.pending, Pending::Decide(_) | Pending::ChooseTarget(_))
    {
        match g.pending {
            Pending::Decide(p) | Pending::ChooseTarget(p) => {
                asked.push(p);
                let a = answer(g, p).unwrap_or_else(|| g.legal_actions()[0]);
                act(g, a);
            }
            _ => step(g),
        }
    }
    asked
}

fn settle(g: &mut Game) -> Vec<usize> {
    settle_with(g, |_, _| None)
}

/// Acts with `a` and `targets`, then resolves everything (first legal answers).
fn play(g: &mut Game, a: Action, targets: &[Target]) -> Vec<usize> {
    act(g, a);
    for &t in targets {
        act(g, Action::Target(t));
    }
    settle(g)
}

fn priority_to(g: &mut Game, p: usize) {
    while g.pending != Pending::Priority(p) || !g.items.is_empty() {
        step(g);
    }
}

/// Seat `q`'s permanent named `name`.
fn find(g: &Game, q: usize, name: &str) -> ObjId {
    g.permanents(q)
        .find(|&x| g.def_of(x).name == name)
        .unwrap_or_else(|| panic!("seat {q} has no {name}"))
}

fn library(g: &Game, q: usize) -> usize {
    g.players[q].library.len()
}

/// Steps until the end step's triggers have resolved (the start of cleanup or the next turn).
fn through_end_step(g: &mut Game) {
    let turn = g.turn;
    while g.turn == turn && g.step != Step::Cleanup {
        step(g);
    }
}

fn to_attacks(g: &mut Game, turn: u32, active: usize) {
    to_main1(g, turn, active);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
}

fn amount_by_seat(ns: &'static [u8]) -> impl FnMut(&Game, usize) -> Option<Action> {
    move |_, p| Some(Action::Amount(ns[p]))
}

// ---- Crawlspace (CR 508.1c) ----

#[test]
fn crawlspace_two_players_stops_the_third_attacker() {
    let mut g = game(2);
    put(&mut g, 1, "Crawlspace");
    let elves: Vec<ObjId> = (0..3).map(|_| ready(&mut g, 0, "Llanowar Elves")).collect();
    to_attacks(&mut g, 4, 0);
    act(&mut g, Action::Attack(elves[0]));
    assert!(g.legal_actions().contains(&Action::Attack(elves[1])));
    act(&mut g, Action::Attack(elves[1]));
    assert!(!g.legal_actions().contains(&Action::Attack(elves[2])));
    assert!(g.legal_actions().contains(&Action::FinishAttacks));
}

#[test]
fn crawlspace_two_players_without_it_three_attack() {
    let mut g = game(2);
    let elves: Vec<ObjId> = (0..3).map(|_| ready(&mut g, 0, "Llanowar Elves")).collect();
    to_attacks(&mut g, 4, 0);
    act(&mut g, Action::Attack(elves[0]));
    act(&mut g, Action::Attack(elves[1]));
    assert!(g.legal_actions().contains(&Action::Attack(elves[2])));
}

#[test]
fn crawlspace_four_seats_caps_each_defending_player_separately() {
    let mut g = game4();
    put(&mut g, 1, "Crawlspace");
    let elves: Vec<ObjId> = (0..4).map(|_| ready(&mut g, 0, "Llanowar Elves")).collect();
    to_attacks(&mut g, 4, 0);
    act(&mut g, Action::AttackPlayer(elves[0], 1));
    act(&mut g, Action::AttackPlayer(elves[1], 1));
    let v = g.legal_actions();
    assert!(
        !v.contains(&Action::AttackPlayer(elves[2], 1)),
        "a third at Crawlspace's controller"
    );
    assert!(
        v.contains(&Action::AttackPlayer(elves[2], 2)),
        "another player is still open"
    );
    act(&mut g, Action::AttackPlayer(elves[2], 2));
    act(&mut g, Action::AttackPlayer(elves[3], 2));
    act(&mut g, Action::FinishAttacks);
}

// ---- Minds Aglow (join forces) ----

#[test]
fn minds_aglow_four_seats_everyone_draws_the_total() {
    let mut g = game4();
    let spell = hand(&mut g, 0, "Minds Aglow");
    let before = hands(&g);
    act(&mut g, Action::Cast(spell));
    let asked = settle_with(&mut g, amount_by_seat(&[2, 1, 0, 3]));
    assert_eq!(asked, vec![0, 1, 2, 3], "starting with you, in turn order");
    let after = hands(&g);
    assert_eq!(after[0], before[0] - 1 + 6);
    for q in 1..4 {
        assert_eq!(after[q], before[q] + 6, "seat {q}");
    }
    assert_eq!(untapped_lands(&g, 3), 25 - 3);
}

#[test]
fn minds_aglow_two_players_nobody_pays_nobody_draws() {
    let mut g = game(2);
    let spell = hand(&mut g, 0, "Minds Aglow");
    let before = hands(&g);
    act(&mut g, Action::Cast(spell));
    settle_with(&mut g, amount_by_seat(&[0, 0]));
    assert_eq!(hands(&g), vec![before[0] - 1, before[1]]);
}

// ---- Khorvath's Fury ----

#[test]
fn khorvaths_fury_friends_wheel_plus_one_foes_take_their_hand() {
    let mut g = game4();
    let spell = hand(&mut g, 0, "Khorvath's Fury");
    let before = hands(&g);
    act(&mut g, Action::Cast(spell));
    // The caster chooses for each player: seats 0 and 2 friends, 1 and 3 foes.
    let asked = settle_with(&mut g, |g, _| match g.decision {
        Some(Decision::LpPbAsk { player, .. }) => {
            Some(if player % 2 == 0 { Action::Yes } else { Action::No })
        }
        _ => None,
    });
    assert_eq!(asked, vec![0, 0, 0, 0], "the caster makes every choice");
    let after = hands(&g);
    assert_eq!(after[0], before[0] - 1 + 1);
    assert_eq!(after[2], before[2] + 1);
    let l = life(&g);
    assert_eq!((l[1], l[3]), (40 - before[1] as i32, 40 - before[3] as i32));
    assert_eq!((l[0], l[2]), (40, 40));
}

#[test]
fn khorvaths_fury_two_players_foe() {
    let mut g = game(2);
    let spell = hand(&mut g, 0, "Khorvath's Fury");
    let before = hands(&g);
    act(&mut g, Action::Cast(spell));
    settle_with(&mut g, |g, _| match g.decision {
        Some(Decision::LpPbAsk { player: 1, .. }) => Some(Action::No),
        Some(Decision::LpPbAsk { .. }) => Some(Action::Yes),
        _ => None,
    });
    assert_eq!(life(&g)[1], 40 - before[1] as i32);
    assert_eq!(hands(&g)[0], before[0]);
}

// ---- Wheel of Misfortune (secret numbers: APNAP, hidden until all chosen) ----

#[test]
fn wheel_of_misfortune_four_seats() {
    let mut g = game4();
    let spell = hand(&mut g, 0, "Wheel of Misfortune");
    act(&mut g, Action::Cast(spell));
    let mut seen_others = false;
    let asked = settle_with(&mut g, |g, p| {
        // Nothing about earlier answers is on the card while the round is open.
        seen_others |= g.obj(spell).chosen_number.is_some();
        Some(Action::Amount([0, 5, 5, 2][p]))
    });
    assert!(!seen_others);
    assert_eq!(asked, vec![0, 1, 2, 3]);
    let l = life(&g);
    assert_eq!(
        l,
        vec![40, 35, 35, 40],
        "the highest number hits whoever chose it"
    );
    let h = hands(&g);
    assert_eq!((h[1], h[2], h[3]), (7, 7, 7), "everyone but the lowest wheels");
}

#[test]
fn wheel_of_misfortune_two_players_same_number_nobody_wheels() {
    let mut g = game(2);
    let spell = hand(&mut g, 0, "Wheel of Misfortune");
    let extra = hand(&mut g, 1, "Llanowar Elves");
    let before = hands(&g);
    act(&mut g, Action::Cast(spell));
    settle_with(&mut g, amount_by_seat(&[3, 3]));
    assert_eq!(life(&g), vec![37, 37]);
    assert_eq!(hands(&g), vec![before[0] - 1, before[1]]);
    assert_eq!(g.obj(extra).zone, Zone::Hand);
}

// ---- Diminishing Returns ----

#[test]
fn diminishing_returns_each_player_draws_up_to_seven() {
    let mut g = game4();
    let spell = hand(&mut g, 0, "Diminishing Returns");
    let exiled = g.exile.len();
    act(&mut g, Action::Cast(spell));
    let asked = settle_with(&mut g, amount_by_seat(&[7, 2, 0, 5]));
    assert_eq!(asked, vec![0, 1, 2, 3]);
    assert_eq!(hands(&g), vec![7, 2, 0, 5]);
    assert_eq!(g.exile.len(), exiled + 10, "you exile the top ten");
}

#[test]
fn diminishing_returns_two_players() {
    let mut g = game(2);
    let spell = hand(&mut g, 0, "Diminishing Returns");
    act(&mut g, Action::Cast(spell));
    settle_with(&mut g, amount_by_seat(&[4, 7]));
    assert_eq!(hands(&g), vec![4, 7]);
    assert_eq!(g.players[0].graveyard.len(), 1, "only the spell");
}

// ---- Mogis ----

#[test]
fn mogis_isnt_a_creature_and_punishes_each_opponent_upkeep() {
    let mut g = game4();
    let mogis = put(&mut g, 0, "Mogis, God of Slaughter");
    assert!(!g.types_of(mogis).creature);
    let elf = ready(&mut g, 2, "Llanowar Elves");
    to_main1(&mut g, 4, 1); // no creature: 2 damage
    assert_eq!(life(&g)[1], 38);
    to_main1(&mut g, 5, 2); // first legal answer: sacrifice the Elves
    assert_eq!(g.obj(elf).zone, Zone::Graveyard);
    assert_eq!(life(&g)[2], 40);
    to_main1(&mut g, 6, 0); // not on your own upkeep
    assert_eq!(life(&g)[0], 40);
}

#[test]
fn mogis_two_players_decline_takes_two() {
    let mut g = game(2);
    put(&mut g, 0, "Mogis, God of Slaughter");
    let elf = ready(&mut g, 1, "Llanowar Elves");
    g.start_turn(4, 1);
    while g.step != Step::Main1 {
        match g.decision {
            Some(Decision::LpPbAsk { .. }) => {
                act(&mut g, Action::No);
            }
            _ => step(&mut g),
        }
    }
    assert_eq!(life(&g)[1], 38);
    assert_eq!(g.obj(elf).zone, Zone::Battlefield);
}

// ---- Keranos ----

#[test]
fn keranos_land_first_draw_draws_another() {
    let mut g = game(2);
    let k = put(&mut g, 0, "Keranos, God of Storms");
    assert!(!g.types_of(k).creature);
    g.add_card(0, cid("Island"), Zone::Library);
    let l = library(&g, 0);
    to_main1(&mut g, 4, 0);
    assert_eq!(library(&g, 0), l - 2);
}

#[test]
fn keranos_nonland_first_draw_deals_three() {
    let mut g = game4();
    put(&mut g, 0, "Keranos, God of Storms");
    g.add_card(0, cid("Llanowar Elves"), Zone::Library);
    g.start_turn(4, 0);
    while g.step != Step::Main1 || !g.items.is_empty() {
        match g.pending {
            Pending::ChooseTarget(_) => {
                act(&mut g, Action::Target(player(2)));
            }
            _ => step(&mut g),
        }
    }
    assert_eq!(life(&g)[2], 37);
    // Not on an opponent's turn.
    g.add_card(1, cid("Llanowar Elves"), Zone::Library);
    let l = life(&g);
    to_main1(&mut g, 5, 1);
    assert_eq!(life(&g), l);
}

// ---- Sycorax Commander (villainous choice, CR 701.56) ----

#[test]
fn sycorax_commander_each_opponent_chooses() {
    let mut g = game4();
    let syc = hand(&mut g, 0, "Sycorax Commander");
    let before = hands(&g);
    act(&mut g, Action::Cast(syc));
    let asked = settle_with(&mut g, |g, p| match g.decision {
        Some(Decision::LpPbAsk { .. }) => Some(if p == 2 { Action::No } else { Action::Yes }),
        _ => None,
    });
    assert_eq!(asked, vec![1, 2, 3], "each opponent makes their own choice");
    let h = hands(&g);
    assert_eq!((h[1], h[3]), (before[1] - 1, before[3] - 1));
    assert_eq!(life(&g)[2], 40 - before[2] as i32);
}

#[test]
fn sycorax_commander_two_players_damage() {
    let mut g = game(2);
    let syc = hand(&mut g, 0, "Sycorax Commander");
    let before = hands(&g);
    act(&mut g, Action::Cast(syc));
    settle_with(&mut g, |_, _| Some(Action::No));
    assert_eq!(life(&g)[1], 40 - before[1] as i32);
}

#[test]
fn every_mech_card_is_supported() {
    for &name in bolt_cards::scripts::PG_P3_MECH_SCRIPTED {
        assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
    }
}

// ---- Game Plan (assist, CR 702.132a) ----

/// Taps all but `keep` of seat `q`'s untapped lands (Islands kept first).
fn leave_untapped(g: &mut Game, q: usize, keep: usize) {
    let mut lands: Vec<ObjId> = g
        .permanents(q)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .collect();
    lands.sort_by_key(|&x| g.def_of(x).name != "Island");
    for &l in lands.iter().skip(keep) {
        g.objects[l.0 as usize].tapped = true;
    }
}

#[test]
fn game_plan_assisted_by_an_opponent_four_seats() {
    let mut g = game4();
    let gp = hand(&mut g, 0, "Game Plan");
    leave_untapped(&mut g, 0, 2); // {5}{U} with two lands: someone must pay at least 4
    assert!(g.legal_actions().contains(&Action::Cast(gp)));
    act(&mut g, Action::Cast(gp));
    assert!(matches!(g.decision, Some(Decision::LpPbAsk { .. })));
    let v = g.legal_actions();
    assert!(!v.contains(&Action::No), "can't cast it alone");
    assert!(v.contains(&Action::ChoosePlayer(2)));
    act(&mut g, Action::ChoosePlayer(2));
    assert_eq!(g.pending, Pending::Decide(2), "the helper chooses how much");
    let v = g.legal_actions();
    assert_eq!(v.first(), Some(&Action::Amount(4)));
    assert_eq!(v.last(), Some(&Action::Amount(5)));
    act(&mut g, Action::Amount(5));
    assert_eq!(untapped_lands(&g, 2), 25 - 5);
    assert_eq!(untapped_lands(&g, 0), 1, "the caster paid only the blue");
    settle(&mut g);
    assert_eq!(hands(&g), vec![7, 7, 7, 7]);
    assert_eq!(g.obj(gp).zone, Zone::Exile);
}

#[test]
fn game_plan_two_players_cast_alone_or_with_help() {
    let mut g = game(2);
    let gp = hand(&mut g, 0, "Game Plan");
    act(&mut g, Action::Cast(gp));
    let v = g.legal_actions();
    assert!(v.contains(&Action::No) && v.contains(&Action::ChoosePlayer(1)));
    act(&mut g, Action::No);
    assert_eq!(untapped_lands(&g, 0), 25 - 6);
    assert_eq!(untapped_lands(&g, 1), 25);
    settle(&mut g);
    assert_eq!(hands(&g), vec![7, 7]);
}

#[test]
fn game_plan_no_helper_mana_casts_plainly() {
    let mut g = game(2);
    leave_untapped(&mut g, 1, 0);
    let gp = hand(&mut g, 0, "Game Plan");
    act(&mut g, Action::Cast(gp));
    assert!(g.decision.is_none(), "nobody could help: no question");
    settle(&mut g);
    assert_eq!(g.obj(gp).zone, Zone::Exile);
}
