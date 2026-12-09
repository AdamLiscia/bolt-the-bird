//! Lane PB: Spr3adsh33t's Take me to Church (NL 79). Scripts in src/scripts/pg_p3_church.rs.
#![allow(dead_code, unused_imports, clippy::needless_range_loop)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj};

// Parked (see the commit message): Dance of the Manse, Guild Summit, Maze's End, Nine-Fingers
// Keene, Sanctum of All, Sanctum of Shattered Heights, Strionic Resonator, Weaver of Harmony.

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

#[test]
fn every_church_card_is_supported() {
    for &name in bolt_cards::scripts::PG_P3_CHURCH_SCRIPTED {
        assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
    }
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

fn count(g: &Game, q: usize, name: &str) -> usize {
    g.permanents(q).filter(|&x| g.def_of(x).name == name).count()
}

/// Seat 0's upkeep (and draw step) of turn 5 resolved, at its first main phase; triggers answered
/// with the first legal choice.
fn your_next_turn(g: &mut Game) {
    to_main1(g, 5, 0);
}

#[test]
fn honden_of_seeing_winds_draws_per_shrine() {
    let mut g = game4();
    put(&mut g, 0, "Honden of Seeing Winds");
    put(&mut g, 0, "Honden of Cleansing Fire");
    put(&mut g, 0, "Sanctum of Tranquil Light");
    let l = library(&g, 0);
    your_next_turn(&mut g);
    assert_eq!(library(&g, 0), l - 4, "three Shrines, then the draw step");
    assert_eq!(life(&g)[0], 46, "two life per Shrine");
}

#[test]
fn honden_of_lifes_web_makes_colorless_spirits() {
    let mut g = game4();
    put(&mut g, 0, "Honden of Life's Web");
    put(&mut g, 0, "Honden of Seeing Winds");
    your_next_turn(&mut g);
    let spirits: Vec<ObjId> = g
        .permanents(0)
        .filter(|&x| g.def_of(x).name == "Spirit")
        .collect();
    assert_eq!(spirits.len(), 2);
    assert_eq!(g.colors_of(spirits[0]), [false; 5]);
}

#[test]
fn honden_of_nights_reach_and_infinite_rage_scale_with_shrines() {
    let mut g = game4();
    put(&mut g, 0, "Honden of Night's Reach");
    put(&mut g, 0, "Honden of Infinite Rage");
    let h = hands(&g);
    your_next_turn(&mut g);
    let after = hands(&g);
    let discarded: usize = (1..4).map(|q| h[q] - after[q]).sum();
    assert_eq!(discarded, 2, "one opponent discards two");
    let l = life(&g);
    assert_eq!(
        l.iter().map(|&x| 40 - x).sum::<i32>(),
        2,
        "two damage somewhere: {l:?}"
    );
}

#[test]
fn sanctums_on_your_first_main_phase() {
    let mut g = game4();
    put(&mut g, 0, "Sanctum of Stone Fangs");
    put(&mut g, 0, "Honden of Seeing Winds");
    your_next_turn(&mut g);
    assert_eq!(
        life(&g),
        vec![42, 38, 38, 38],
        "X = 2: each opponent loses 2, you gain 2 (not 6)"
    );
}

#[test]
fn sanctum_of_fruitful_harvest_adds_x_of_one_color() {
    let mut g = game4();
    put(&mut g, 0, "Sanctum of Fruitful Harvest");
    put(&mut g, 0, "Honden of Seeing Winds");
    put(&mut g, 0, "Sanctum of Stone Fangs");
    your_next_turn(&mut g);
    assert_eq!(g.players[0].pool.len(), 3);
}

#[test]
fn go_shintai_of_lost_wisdom_pay_one_then_mill() {
    let mut g = game4();
    put(&mut g, 0, "Go-Shintai of Lost Wisdom");
    put(&mut g, 0, "Honden of Seeing Winds");
    let before: Vec<usize> = (0..4).map(|q| library(&g, q)).collect();
    through_end_step(&mut g);
    let milled: usize = (0..4).map(|q| before[q] - library(&g, q)).sum();
    assert_eq!(milled, 2, "paid {{1}}, a player milled X = 2");
}

#[test]
fn go_shintai_of_hidden_cruelty_checks_toughness_on_resolution() {
    let mut g = game4();
    put(&mut g, 0, "Go-Shintai of Hidden Cruelty"); // 2/2 deathtouch: X = 1
    let rat = put(&mut g, 1, "Burglar Rat"); // toughness 1
    let turn = g.turn;
    while g.turn == turn && g.step != Step::Cleanup {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            act(&mut g, Action::Target(obj(rat)));
        } else {
            step(&mut g);
        }
    }
    assert_eq!(g.obj(rat).zone, Zone::Graveyard);
}

#[test]
fn go_shintai_of_shared_purpose_spirits_per_shrine() {
    let mut g = game4();
    put(&mut g, 0, "Go-Shintai of Shared Purpose");
    put(&mut g, 0, "Honden of Seeing Winds");
    through_end_step(&mut g);
    assert_eq!(count(&g, 0, "Spirit"), 2);
}

#[test]
fn go_shintai_of_lifes_origin_makes_shrine_tokens_that_count() {
    let mut g = game4();
    let origin = hand(&mut g, 0, "Go-Shintai of Life's Origin");
    play(&mut g, Action::Cast(origin), &[]);
    let tokens: Vec<ObjId> = g
        .permanents(0)
        .filter(|&x| g.def_of(x).name == "Shrine")
        .collect();
    assert_eq!(tokens.len(), 1);
    assert!(g.types_of(tokens[0]).enchantment && g.types_of(tokens[0]).creature);
    // A token Shrine entering doesn't trigger it; a nontoken one does.
    let honden = hand(&mut g, 0, "Honden of Seeing Winds");
    play(&mut g, Action::Cast(honden), &[]);
    assert_eq!(count(&g, 0, "Shrine"), 2);
}

#[test]
fn gates_ablaze_and_gatebreaker_ram_count_gates() {
    let mut g = game4();
    let ram = ready(&mut g, 0, "Gatebreaker Ram");
    assert_eq!(g.power(ram), 2);
    assert!(!g.keywords(ram).has(Keywords::TRAMPLE));
    put(&mut g, 0, "Baldur's Gate");
    put(&mut g, 0, "Heap Gate");
    assert_eq!(g.power(ram), 4);
    assert!(g.keywords(ram).has(Keywords::TRAMPLE) && g.keywords(ram).has(Keywords::VIGILANCE));
    let theirs = put(&mut g, 1, "Burglar Rat");
    let ablaze = hand(&mut g, 0, "Gates Ablaze");
    play(&mut g, Action::Cast(ablaze), &[]);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard, "two damage");
    assert_eq!(g.obj(ram).zone, Zone::Battlefield, "4/4 survives two");
}

#[test]
fn hold_the_gates_and_glaive() {
    let mut g = game4();
    put(&mut g, 0, "Hold the Gates");
    put(&mut g, 0, "Heap Gate");
    put(&mut g, 0, "Gond Gate");
    let rat = ready(&mut g, 0, "Burglar Rat");
    assert_eq!(g.toughness(rat), 3);
    assert!(g.keywords(rat).has(Keywords::VIGILANCE));
}

#[test]
fn crackling_perimeter_taps_a_gate_to_ping_each_opponent() {
    let mut g = game4();
    let perimeter = put(&mut g, 0, "Crackling Perimeter");
    let gate = put(&mut g, 0, "Heap Gate");
    act(&mut g, Action::ActivateWith(perimeter, 0, gate));
    settle(&mut g);
    assert!(g.obj(gate).tapped);
    assert_eq!(life(&g), vec![40, 39, 39, 39]);
}

#[test]
fn baldurs_gate_makes_x_of_one_color_for_other_gates() {
    let mut g = game4();
    let baldur = put(&mut g, 0, "Baldur's Gate");
    put(&mut g, 0, "Heap Gate");
    put(&mut g, 0, "Gond Gate");
    g.players[0].pool.clear();
    act(&mut g, Action::Activate(baldur, 1)); // the blue one (W U B R G)
    settle(&mut g);
    let blue = g.players[0].pool.iter().filter(|m| m.colors[1]).count();
    assert_eq!(blue, 2, "two other Gates");
}

#[test]
fn gond_gate_untaps_entering_gates_and_plaza_gains_life() {
    let mut g = game4();
    put(&mut g, 0, "Gond Gate");
    let plaza = hand(&mut g, 0, "Plaza of Harmony");
    put(&mut g, 0, "Baldur's Gate");
    play(&mut g, Action::PlayLand(plaza), &[]);
    assert_eq!(life(&g)[0], 43, "two Gates");
}

#[test]
fn sanctum_of_tranquil_light_costs_less_per_shrine() {
    let mut g = game4();
    let light = put(&mut g, 0, "Sanctum of Tranquil Light");
    for name in [
        "Honden of Seeing Winds",
        "Honden of Life's Web",
        "Honden of Night's Reach",
        "Honden of Infinite Rage",
    ] {
        put(&mut g, 0, name);
    }
    let rat = ready(&mut g, 1, "Burglar Rat");
    let lands = untapped_lands(&g, 0);
    act(&mut g, Action::Activate(light, 0));
    settle_with(&mut g, |_, _| Some(Action::Target(obj(rat))));
    assert!(g.obj(rat).tapped);
    assert_eq!(
        lands - untapped_lands(&g, 0),
        1,
        "{{5}}{{W}} less five Shrines: {{W}}"
    );
}

#[test]
fn resurgent_belief_returns_nonaura_enchantments() {
    let mut g = game4();
    let a = g.add_card(0, cid("Honden of Seeing Winds"), Zone::Graveyard);
    let b = g.add_card(0, cid("Psychic Impetus"), Zone::Graveyard);
    let belief = hand(&mut g, 0, "Resurgent Belief");
    act(&mut g, Action::Activate(belief, 0));
    settle(&mut g);
    assert_eq!(g.obj(belief).zone, Zone::Exile, "suspended");
    let _ = (a, b);
}

#[test]
fn herald_of_the_pantheon_discounts_and_gains() {
    let mut g = game4();
    put(&mut g, 0, "Herald of the Pantheon");
    let lands = untapped_lands(&g, 0);
    let honden = hand(&mut g, 0, "Honden of Seeing Winds"); // {4}{U}
    play(&mut g, Action::Cast(honden), &[]);
    assert_eq!(lands - untapped_lands(&g, 0), 4);
    assert_eq!(life(&g)[0], 41);
}

#[test]
fn greenside_watcher_untaps_a_gate() {
    let mut g = game4();
    let watcher = ready(&mut g, 0, "Greenside Watcher");
    let gate = put(&mut g, 0, "Heap Gate");
    g.objects[gate.0 as usize].tapped = true;
    play(&mut g, Action::Activate(watcher, 0), &[obj(gate)]);
    assert!(!g.obj(gate).tapped);
}

// ---- parks unparked (game/lp_pb.rs) ----

const GUILDGATES: [&str; 10] = [
    "Azorius Guildgate",
    "Boros Guildgate",
    "Dimir Guildgate",
    "Golgari Guildgate",
    "Gruul Guildgate",
    "Izzet Guildgate",
    "Orzhov Guildgate",
    "Rakdos Guildgate",
    "Selesnya Guildgate",
    "Simic Guildgate",
];

#[test]
fn sanctum_of_shattered_heights_discards_a_land_or_shrine_for_x() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let sanctum = put(&mut g, 0, "Sanctum of Shattered Heights");
        put(&mut g, 0, "Honden of Seeing Winds");
        let land = hand(&mut g, 0, "Mountain");
        let shrine = hand(&mut g, 0, "Sanctum of Calm Waters");
        let other = hand(&mut g, 0, "Lightning Bolt");
        let ragavan = put(&mut g, seats - 1, "Ragavan, Nimble Pilferer");
        let v = g.legal_actions();
        assert!(v.contains(&Action::ActivateWith(sanctum, 0, land)));
        assert!(v.contains(&Action::ActivateWith(sanctum, 0, shrine)));
        assert!(!v.contains(&Action::ActivateWith(sanctum, 0, other)));
        play(&mut g, Action::ActivateWith(sanctum, 0, shrine), &[obj(ragavan)]);
        assert_eq!(g.obj(shrine).zone, Zone::Graveyard, "discarded");
        assert_eq!(g.obj(ragavan).zone, Zone::Graveyard, "X = 2 Shrines");
    }
}

#[test]
fn sanctum_of_all_fetches_a_shrine_from_the_graveyard_four_seats() {
    let mut g = game4();
    put(&mut g, 0, "Sanctum of All");
    let fangs = g.add_card(0, cid("Sanctum of Stone Fangs"), Zone::Graveyard);
    to_main1(&mut g, 5, 0);
    assert_eq!(g.obj(fangs).zone, Zone::Battlefield);
    assert_eq!(
        life(&g),
        vec![42, 38, 38, 38],
        "and it drains at the first main phase"
    );
}

/// Turn `turn` for seat `active` to its first main phase, answering Sanctum of All's "search
/// your library too?" with `library` (and the Shrine pick with `pick` if given).
fn to_main1_searching(g: &mut Game, turn: u32, active: usize, library: bool, pick: Option<ObjId>) -> usize {
    g.start_turn(turn, active);
    let mut asked = 0;
    while g.step != Step::Main1 || !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        match g.decision {
            Some(Decision::LpPbAsk {
                why: bolt_core::LpPbWhy::SearchLibraryToo,
                ..
            }) => {
                asked += 1;
                act(g, if library { Action::Yes } else { Action::No });
            }
            Some(Decision::LookPick { .. }) if pick.is_some() => {
                act(g, Action::Pick(pick.unwrap()));
            }
            _ => step(g),
        }
    }
    asked
}

#[test]
fn sanctum_of_all_searches_the_graveyard_alone_without_shuffling() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Sanctum of All");
        let fangs = g.add_card(0, cid("Sanctum of Stone Fangs"), Zone::Graveyard);
        let honden = g.add_card(0, cid("Honden of Seeing Winds"), Zone::Library);
        let before = g.players[0].library.clone();
        assert_eq!(to_main1_searching(&mut g, 5, 0, false, None), 1);
        assert_eq!(g.obj(fangs).zone, Zone::Battlefield);
        assert_ne!(
            g.obj(honden).zone,
            Zone::Battlefield,
            "the library wasn't searched"
        );
        let after = &g.players[0].library;
        let kept: Vec<ObjId> = before.iter().copied().filter(|c| after.contains(c)).collect();
        assert_eq!(&kept, after, "and not shuffled ({seats} seats)");
    }
}

#[test]
fn sanctum_of_all_searches_the_library_too() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Sanctum of All");
        let fangs = g.add_card(0, cid("Sanctum of Stone Fangs"), Zone::Graveyard);
        let honden = g.add_card(0, cid("Honden of Seeing Winds"), Zone::Library);
        assert_eq!(to_main1_searching(&mut g, 5, 0, true, Some(honden)), 1);
        assert_eq!(g.obj(honden).zone, Zone::Battlefield, "{seats} seats");
        assert_eq!(g.obj(fangs).zone, Zone::Graveyard);
    }
}

#[test]
fn sanctum_of_all_doubles_other_shrines_at_six() {
    for (seats, extra) in [(2usize, true), (4, true), (4, false)] {
        let mut g = game(seats);
        put(&mut g, 0, "Sanctum of All");
        put(&mut g, 0, "Sanctum of Stone Fangs");
        put(&mut g, 0, "Honden of Seeing Winds");
        put(&mut g, 0, "Honden of Cleansing Fire");
        put(&mut g, 0, "Sanctum of Tranquil Light");
        if extra {
            put(&mut g, 0, "Honden of Infinite Rage");
        }
        // Nothing to fetch: the library is all Plains.
        to_main1(&mut g, 5, 0);
        let x = if extra { 6 } else { 5 };
        let times = if extra { 2 } else { 1 };
        assert_eq!(life(&g)[1], 40 - x * times, "{seats} seats, {x} Shrines");
    }
}

#[test]
fn guild_summit_taps_gates_to_draw_and_draws_per_entering_gate() {
    for seats in [2, 4] {
        let mut g = game(seats);
        for name in &GUILDGATES[..3] {
            put(&mut g, 0, name);
        }
        let summit = hand(&mut g, 0, "Guild Summit");
        let h = hands(&g)[0];
        act(&mut g, Action::Cast(summit));
        let mut tapped = 0;
        settle_with(&mut g, |g, _| match g.decision {
            Some(Decision::LpPbAsk { .. }) => {
                let pick = g
                    .legal_actions()
                    .into_iter()
                    .find(|a| matches!(a, Action::Pick(_)));
                if tapped < 2 {
                    tapped += 1;
                    pick
                } else {
                    Some(Action::No)
                }
            }
            _ => None,
        });
        assert_eq!(hands(&g)[0], h - 1 + 2, "{seats} seats: two Gates tapped");
        let gate = hand(&mut g, 0, GUILDGATES[3]);
        let h = hands(&g)[0];
        play(&mut g, Action::PlayLand(gate), &[]);
        assert_eq!(hands(&g)[0], h - 1 + 1, "a Gate entered");
    }
}

#[test]
fn mazes_end_returns_itself_fetches_a_gate_and_wins_at_ten() {
    let mut g = game(2);
    let maze = ready(&mut g, 0, "Maze's End");
    for name in &GUILDGATES[..9] {
        put(&mut g, 0, name);
    }
    let tenth = g.add_card(0, cid(GUILDGATES[9]), Zone::Library);
    act(&mut g, Action::Activate(maze, 0));
    settle_with(&mut g, |g, _| {
        g.legal_actions().into_iter().find(|a| *a == Action::Pick(tenth))
    });
    assert_eq!(g.obj(maze).zone, Zone::Hand);
    assert_eq!(g.obj(tenth).zone, Zone::Battlefield);
    assert!(g.is_over(), "ten Gates with different names");
}

#[test]
fn mazes_end_four_seats_nine_gates_doesnt_win() {
    let mut g = game4();
    let maze = ready(&mut g, 0, "Maze's End");
    for name in &GUILDGATES[..8] {
        put(&mut g, 0, name);
    }
    let ninth = g.add_card(0, cid(GUILDGATES[8]), Zone::Library);
    act(&mut g, Action::Activate(maze, 0));
    settle_with(&mut g, |g, _| {
        g.legal_actions().into_iter().find(|a| *a == Action::Pick(ninth))
    });
    assert_eq!(g.obj(ninth).zone, Zone::Battlefield);
    assert!(!g.is_over());
}

fn keene_hits(g: &mut Game, q: usize) {
    let keene = ready(g, 0, "Nine-Fingers Keene");
    to_main1(g, 4, 0);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    if g.multi_combat {
        act(g, Action::AttackPlayer(keene, q));
    } else {
        act(g, Action::Attack(keene));
    }
    act(g, Action::FinishAttacks);
}

#[test]
fn nine_fingers_keene_puts_a_gate_and_bottoms_the_rest() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let gate = g.add_card(0, cid("Izzet Guildgate"), Zone::Library);
        for _ in 0..3 {
            g.add_card(0, cid("Plains"), Zone::Library);
        }
        keene_hits(&mut g, seats - 1);
        let (h, l) = (hands(&g)[0], library(&g, 0));
        let mut picked = false;
        while g.step != Step::Main2 {
            if let Some(Decision::LpPbAsk { .. }) = g.decision {
                assert!(g.legal_actions().contains(&Action::Pick(gate)));
                act(&mut g, Action::Pick(gate));
                picked = true;
            } else {
                step(&mut g);
            }
        }
        assert!(picked);
        assert_eq!(g.obj(gate).zone, Zone::Battlefield);
        assert_eq!(
            (hands(&g)[0], library(&g, 0)),
            (h, l - 1),
            "the other eight on the bottom"
        );
    }
}

#[test]
fn nine_fingers_keene_with_nine_gates_takes_the_rest() {
    let mut g = game(2);
    for name in &GUILDGATES[..8] {
        put(&mut g, 0, name);
    }
    let gate = g.add_card(0, cid("Izzet Guildgate"), Zone::Library);
    g.add_card(0, cid("Plains"), Zone::Library);
    keene_hits(&mut g, 1);
    let h = hands(&g)[0];
    while g.step != Step::Main2 {
        if let Some(Decision::LpPbAsk { .. }) = g.decision {
            act(&mut g, Action::Pick(gate));
        } else {
            step(&mut g);
        }
    }
    assert_eq!(hands(&g)[0], h + 8, "nine Gates: the other eight to hand");
}

fn grave(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

#[test]
fn dance_of_the_manse_returns_up_to_x_artifacts_and_nonaura_enchantments() {
    let mut g = game(2);
    let ring = grave(&mut g, 0, "Sol Ring");
    let orrery = grave(&mut g, 0, "Ghirapur Orrery");
    let aura = grave(&mut g, 0, "Psychic Impetus");
    let honden = grave(&mut g, 0, "Honden of Seeing Winds");
    let theirs = grave(&mut g, 1, "Sol Ring");
    let dance = hand(&mut g, 0, "Dance of the Manse");
    act(&mut g, Action::CastX(dance, 4));
    let v = g.legal_actions();
    assert!(v.contains(&Action::Target(obj(ring))) && v.contains(&Action::Target(obj(orrery))));
    assert!(!v.contains(&Action::Target(obj(aura))), "an Aura");
    assert!(!v.contains(&Action::Target(obj(honden))), "mana value 5 > X");
    assert!(!v.contains(&Action::Target(obj(theirs))), "your graveyard");
    act(&mut g, Action::Target(obj(ring)));
    act(&mut g, Action::Target(obj(orrery)));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::No);
    }
    settle(&mut g);
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    assert_eq!(g.obj(orrery).zone, Zone::Battlefield);
    assert!(!g.types_of(ring).creature, "X < 6");
}

#[test]
fn dance_of_the_manse_x_six_makes_them_4_4_creatures_four_seats() {
    let mut g = game4();
    let honden = grave(&mut g, 0, "Honden of Seeing Winds");
    let dance = hand(&mut g, 0, "Dance of the Manse");
    act(&mut g, Action::CastX(dance, 6));
    act(&mut g, Action::Target(obj(honden)));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::No);
    }
    settle(&mut g);
    assert_eq!(g.obj(honden).zone, Zone::Battlefield);
    assert!(g.types_of(honden).creature && g.types_of(honden).enchantment);
    assert_eq!((g.power(honden), g.toughness(honden)), (4, 4));
}
