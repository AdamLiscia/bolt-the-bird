//! Cards push 5, lane std1: the cards core lane std1's pieces unlock (src/scripts/w5_std1.rs).
//! Helpers copied from handoff/push4/test_helpers.rs.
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
    Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step, Target, Zone,
};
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
/// turn 3, every player with `k` of each basic land. Every priority stop is visible.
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
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

/// Player 0 with exactly these lands (no others), two seats unless `n`.
fn with_lands(n: usize, lands: &[&str]) -> Game {
    let mut g = game_with(n, 0);
    for l in lands {
        put(&mut g, 0, l);
    }
    g
}

/// A permanent for `p`, there since before this turn (no summoning sickness, didn't enter now).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.objects[x.0 as usize].counters
}

fn tapped(g: &Game, x: ObjId) -> bool {
    g.objects[x.0 as usize].tapped
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !tapped(g, x))
        .count()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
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

fn obj(x: ObjId) -> Target {
    Target::Object(x)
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

fn cast(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Casts `card` using teamwork, naming `first` (and `rest` if asked), then resolves with `f`.
fn teamwork(g: &mut Game, card: ObjId, tap: &[ObjId], f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastWith(card, tap[0]));
    for &x in &tap[1..] {
        act(g, Action::Pick(x));
    }
    run(g, f);
}

fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn can_activate(g: &Game, id: ObjId, n: usize) -> bool {
    g.legal_actions().contains(&Action::Activate(id, n))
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

/// Declares the attackers (at seat 1) and stops with priority in the declare attackers step.
fn attack(g: &mut Game, who: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, 1)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

// ---- converge ----

#[test]
fn together_as_one_draws_hits_and_gains_converge_four_seats() {
    let mut g = with_lands(4, &["Plains", "Island", "Swamp", "Mountain", "Forest", "Plains"]);
    let c = hand(&mut g, 0, "Together as One");
    let before = hand_len(&g, 2);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Player(2))); // draws
    act(&mut g, Action::Target(Target::Player(2))); // and is dealt the damage (two target words)
    run(&mut g, first);
    assert_eq!(hand_len(&g, 2), before + 5);
    assert_eq!(life(&g), vec![45, 40, 35, 40]);
}

#[test]
fn arcane_omens_discards_converge_four_seats() {
    let mut g = with_lands(4, &["Swamp", "Swamp", "Swamp", "Plains", "Island"]);
    for _ in 0..5 {
        hand(&mut g, 2, "Plains");
    }
    let before = hand_len(&g, 2);
    let seat1 = hand_len(&g, 1);
    let c = hand(&mut g, 0, "Arcane Omens");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Player(2)));
    run(&mut g, first);
    assert_eq!(hand_len(&g, 2), before - 3, "black, white and blue spent");
    assert_eq!(hand_len(&g, 1), seat1, "only the target discards");
}

#[test]
fn radiant_flames_deals_converge_to_each_creature() {
    let mut g = with_lands(2, &["Mountain", "Forest", "Island"]);
    let hulk = put(&mut g, 1, "Hulk, Gamma Goliath");
    let mine = put(&mut g, 0, "Brave Brawler");
    let c = hand(&mut g, 0, "Radiant Flames");
    cast(&mut g, c, first);
    assert_eq!(g.objects[hulk.0 as usize].damage, 3);
    assert_eq!(zone(&g, mine), Zone::Graveyard);
}

#[test]
fn crystalline_crawler_enters_with_converge_and_makes_mana() {
    let mut g = with_lands(2, &["Plains", "Island", "Swamp", "Mountain"]);
    let c = hand(&mut g, 0, "Crystalline Crawler");
    cast(&mut g, c, first);
    assert_eq!(counters(&g, c), 4);
    activate(&mut g, c, 0, first);
    assert_eq!(counters(&g, c), 3);
    assert_eq!(g.players[0].pool.len(), 1);
}

#[test]
fn magmablood_archaic_pumps_by_the_spells_colors() {
    let mut g = with_lands(2, &["Mountain", "Mountain", "Mountain"]);
    let m = hand(&mut g, 0, "Magmablood Archaic");
    cast(&mut g, m, first);
    assert_eq!(counters(&g, m), 1, "{{2/R}} three times paid with red: one color");
    for l in ["Mountain", "Plains"] {
        put(&mut g, 0, l);
    }
    let brawler = put(&mut g, 0, "Brave Brawler");
    let tactics = hand(&mut g, 0, "Team Tactics");
    cast(&mut g, tactics, pick(vec![obj(brawler)]));
    assert_eq!(g.power(brawler), 4, "2 + red and white");
    assert_eq!(g.power(m), 5, "2 + 1 counter + 2");
}

#[test]
fn wildgrowth_archaic_gives_a_cast_creature_its_colors() {
    let mut g = with_lands(2, &["Plains", "Island", "Swamp", "Mountain", "Forest"]);
    put(&mut g, 0, "Wildgrowth Archaic");
    let r = hand(&mut g, 0, "Rancorous Archaic");
    cast(&mut g, r, first);
    assert_eq!(counters(&g, r), 10, "its own five and Wildgrowth's five");
}

#[test]
fn rancorous_archaic_enters_with_converge() {
    let mut g = with_lands(2, &["Plains", "Island", "Plains", "Island", "Island"]);
    let r = hand(&mut g, 0, "Rancorous Archaic");
    cast(&mut g, r, first);
    assert_eq!(counters(&g, r), 2);
    let other = put(&mut g, 0, "Rancorous Archaic");
    assert_eq!(counters(&g, other), 0, "not cast");
}

#[test]
fn snarl_song_makes_two_fractals_with_converge() {
    let mut g = with_lands(2, &["Plains", "Island", "Swamp", "Mountain", "Forest", "Forest"]);
    let c = hand(&mut g, 0, "Snarl Song");
    cast(&mut g, c, first);
    let f = tokens(&g, 0, "Fractal");
    assert_eq!(f.len(), 2);
    assert!(f.iter().all(|&t| counters(&g, t) == 5));
    assert_eq!(life(&g)[0], 45);
}

// ---- Fractals ----

#[test]
fn fractal_anomaly_counts_cards_drawn_this_turn() {
    let mut g = game_with(2, 3);
    let bio = put(&mut g, 0, "Bold Biochemist");
    activate(&mut g, bio, 0, first); // draws two
    put(&mut g, 0, "Island");
    let c = hand(&mut g, 0, "Fractal Anomaly");
    cast(&mut g, c, first);
    let f = tokens(&g, 0, "Fractal");
    assert_eq!(f.len(), 1);
    assert_eq!(counters(&g, f[0]), 3, "the draw step's card and two");
}

#[test]
fn wild_hypothesis_puts_x_counters_and_surveils() {
    let mut g = game_with(2, 2);
    let c = hand(&mut g, 0, "Wild Hypothesis");
    act(&mut g, Action::CastX(c, 3));
    run(&mut g, first);
    let f = tokens(&g, 0, "Fractal");
    assert_eq!(counters(&g, f[0]), 3);
}

#[test]
fn emil_counts_differently_named_lands_and_gives_trample() {
    let mut g = game_with(2, 2);
    let emil = put(&mut g, 0, "Emil, Vastlands Roamer");
    activate(&mut g, emil, 0, first);
    let f = tokens(&g, 0, "Fractal");
    assert_eq!(counters(&g, f[0]), 5, "five basic land names");
    assert!(g.keywords(f[0]).has(Keywords::TRAMPLE));
    assert!(!g.keywords(emil).has(Keywords::TRAMPLE));
}

#[test]
fn berta_makes_x_fractals_and_mana_from_increment() {
    let mut g = game_with(2, 2);
    let berta = put(&mut g, 0, "Berta, Wise Extrapolator");
    let brawler = put(&mut g, 0, "Brave Brawler");
    let tactics = hand(&mut g, 0, "Team Tactics");
    cast(&mut g, tactics, pick(vec![obj(brawler)])); // 2 mana > her power 1
    assert_eq!(counters(&g, berta), 1);
    assert_eq!(g.players[0].pool.len(), 1, "a mana from the counter");
    act(
        &mut g,
        Action::ActivateX {
            id: berta,
            n: 0,
            victim: None,
            x: 2,
        },
    );
    run(&mut g, first);
    let f = tokens(&g, 0, "Fractal");
    assert_eq!(counters(&g, f[0]), 2);
}

// ---- power-up ----

#[test]
fn captain_marvel_power_up() {
    let mut g = game_with(2, 2);
    let c = put(&mut g, 0, "Captain Marvel, Earth's Protector");
    activate(&mut g, c, 0, first);
    assert_eq!(counters(&g, c), 1);
    assert!(g.keywords(c).has(Keywords::INDESTRUCTIBLE));
    assert!(!can_activate(&g, c, 0), "once");
}

#[test]
fn quicksilver_power_up_and_leyline() {
    let mut g = game_with(2, 1);
    assert!(g.defs[cid("Quicksilver, Brash Blur")].leyline);
    let q = put(&mut g, 0, "Quicksilver, Brash Blur");
    activate(&mut g, q, 0, first);
    assert_eq!(counters(&g, q), 1);
    assert!(g.keywords(q).has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn human_torch_burns_a_far_opponent_on_draws_with_another_hero_four_seats() {
    let mut g = game_with(4, 3);
    put(&mut g, 0, "Human Torch, Johnny Storm");
    let bio = put(&mut g, 0, "Bold Biochemist");
    activate(&mut g, bio, 0, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 40, 40], "no other Hero: no trigger");
    put(&mut g, 0, "Brave Brawler"); // a Hero
    for _ in 0..6 {
        put(&mut g, 0, "Island");
    }
    let bio2 = put(&mut g, 0, "Bold Biochemist");
    activate(&mut g, bio2, 0, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
}

#[test]
fn hercules_power_up_grants_keywords() {
    let mut g = game_with(2, 1);
    let h = put(&mut g, 0, "Hercules, Prince of Power");
    activate(&mut g, h, 0, first);
    assert_eq!(counters(&g, h), 1);
    let k = g.keywords(h);
    assert!(k.has(Keywords::VIGILANCE) && k.has(Keywords::INDESTRUCTIBLE) && k.has(Keywords::HASTE));
}

#[test]
fn she_hulk_power_up_destroys_up_to_one() {
    let mut g = game_with(2, 2);
    let s = put(&mut g, 0, "She-Hulk, Jade Defender");
    let ring = put(&mut g, 1, "Sol Ring");
    activate(&mut g, s, 0, pick(vec![obj(ring)]));
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    assert_eq!(counters(&g, s), 1);
}

#[test]
fn viv_vision_draws_attacking_with_power_four() {
    let mut g = game_with(2, 2);
    let v = put(&mut g, 0, "Viv Vision, Teen Synthezoid");
    activate(&mut g, v, 0, first);
    assert_eq!(g.power(v), 4);
    let before = hand_len(&g, 0);
    attack(&mut g, &[v]);
    run(&mut g, first);
    assert_eq!(hand_len(&g, 0), before + 1);
}

#[test]
fn brave_brawler_power_up_is_cheaper_the_turn_it_enters() {
    let mut g = game_with(2, 2);
    let b = hand(&mut g, 0, "Brave Brawler");
    cast(&mut g, b, first);
    let before = untapped_lands(&g, 0);
    activate(&mut g, b, 0, first);
    assert_eq!(before - untapped_lands(&g, 0), 3, "{{4}}{{W}} less {{1}}{{W}}");
    assert_eq!(counters(&g, b), 2);
}

#[test]
fn aerial_doombot_power_up() {
    let mut g = game_with(2, 2);
    let d = put(&mut g, 0, "Aerial Doombot");
    activate(&mut g, d, 0, first);
    assert_eq!(counters(&g, d), 3);
}

#[test]
fn bold_biochemist_power_up_draws_two() {
    let mut g = game_with(2, 2);
    let b = put(&mut g, 0, "Bold Biochemist");
    let before = hand_len(&g, 0);
    activate(&mut g, b, 0, first);
    assert_eq!(counters(&g, b), 1);
    assert_eq!(hand_len(&g, 0), before + 2);
}

#[test]
fn ninja_of_the_hand_each_opponent_discards_four_seats() {
    let mut g = game_with(4, 1);
    let n = put(&mut g, 0, "Ninja of the Hand");
    for p in 0..4 {
        hand(&mut g, p, "Plains");
    }
    let before: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    activate(&mut g, n, 0, first);
    let after: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(
        after,
        vec![before[0], before[1] - 1, before[2] - 1, before[3] - 1]
    );
    assert_eq!(counters(&g, n), 1);
}

#[test]
fn unliving_legionnaire_returns_a_creature_card() {
    let mut g = game_with(2, 2);
    let u = put(&mut g, 0, "Unliving Legionnaire");
    let dead = graveyard(&mut g, 0, "Brave Brawler");
    activate(&mut g, u, 0, pick(vec![obj(dead)]));
    assert_eq!(zone(&g, dead), Zone::Hand);
    assert_eq!(counters(&g, u), 2);
}

#[test]
fn volcanic_villain_power_up() {
    let mut g = game_with(2, 2);
    let v = put(&mut g, 0, "Volcanic Villain");
    activate(&mut g, v, 0, first);
    assert_eq!(counters(&g, v), 2);
}

#[test]
fn pet_avengers_power_up_makes_a_hero() {
    let mut g = game_with(2, 2);
    let p = put(&mut g, 0, "Pet Avengers");
    activate(&mut g, p, 0, first);
    assert_eq!(counters(&g, p), 1);
    let hero = tokens(&g, 0, "Hero");
    assert_eq!(hero.len(), 1);
    assert_eq!((g.power(hero[0]), g.toughness(hero[0])), (3, 2));
    assert!(g.keywords(hero[0]).has(Keywords::VIGILANCE));
}

#[test]
fn serpent_specialist_power_up_once() {
    let mut g = game_with(2, 2);
    let s = put(&mut g, 0, "Serpent Specialist");
    activate(&mut g, s, 0, first);
    assert_eq!(counters(&g, s), 2);
    assert!(!can_activate(&g, s, 0));
}

#[test]
fn ultron_drone_power_up_makes_a_robot() {
    let mut g = game_with(2, 2);
    let u = put(&mut g, 0, "Ultron Drone");
    activate(&mut g, u, 0, first);
    assert_eq!(counters(&g, u), 2);
    let r = tokens(&g, 0, "Robot Villain");
    assert_eq!(r.len(), 1);
    assert!(g.types_of(r[0]).artifact && g.types_of(r[0]).creature);
}

#[test]
fn hulk_makes_other_power_ups_cheaper() {
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Hulk, Gamma Goliath");
    let s = put(&mut g, 0, "Serpent Specialist");
    let before = untapped_lands(&g, 0);
    activate(&mut g, s, 0, first);
    assert_eq!(before - untapped_lands(&g, 0), 1, "{{3}}{{G}} less {{3}}");
}

#[test]
fn wonder_man_allows_a_second_power_up() {
    let mut g = game_with(2, 3);
    let w = put(&mut g, 0, "Wonder Man, Hollywood Hero");
    for _ in 0..4 {
        put(&mut g, 0, "Mountain");
    }
    activate(&mut g, w, 0, first);
    assert!(can_activate(&g, w, 0));
    activate(&mut g, w, 0, first);
    assert_eq!(counters(&g, w), 4);
    assert!(!can_activate(&g, w, 0));
}

#[test]
fn black_panther_redirects_damage_and_pumps_others() {
    let mut g = with_lands(2, &["Mountain", "Mountain", "Mountain"]);
    let bp = put(&mut g, 0, "Black Panther, Most Dangerous");
    let c = hand(&mut g, 0, "Radiant Flames");
    cast(&mut g, c, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 39, "dealt 1, deals 1");
    for _ in 0..7 {
        put(&mut g, 0, "Plains");
    }
    let other = put(&mut g, 0, "Serpent Specialist");
    activate(&mut g, bp, 0, first);
    assert_eq!(counters(&g, bp), 2);
    assert_eq!(g.power(other), 3);
    assert_eq!(g.power(bp), 5, "others only");
}

#[test]
fn shang_chi_doubles_counters() {
    let mut g = game_with(2, 2);
    let s = put(&mut g, 0, "Shang-Chi, Martial Mentor");
    activate(&mut g, s, 0, first);
    assert_eq!(counters(&g, s), 6);
}

#[test]
fn goliath_draws_per_creature_with_power_four() {
    let mut g = game_with(2, 2);
    let gol = put(&mut g, 0, "Goliath, Mass Manipulator");
    put(&mut g, 0, "Hulk, Gamma Goliath");
    put(&mut g, 0, "Brave Brawler");
    let before = hand_len(&g, 0);
    activate(&mut g, gol, 0, first);
    assert_eq!(counters(&g, gol), 2);
    assert_eq!(hand_len(&g, 0), before + 2, "Goliath (now 4) and Hulk");
}

#[test]
fn iron_fist_divides_five_damage() {
    let mut g = game_with(2, 2);
    let f = put(&mut g, 0, "Iron Fist, Hero for Hire");
    let hulk = put(&mut g, 1, "Hulk, Gamma Goliath");
    act(&mut g, Action::Activate(f, 0));
    act(&mut g, Action::Target(obj(hulk)));
    act(&mut g, Action::Target(Target::Player(1)));
    while matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::No); // done choosing
    }
    let mut split = vec![3, 2].into_iter();
    run(&mut g, |g| match g.pending {
        Pending::Divide(_) => Action::Amount(split.next().unwrap_or(1)),
        _ => first(g),
    });
    assert_eq!(g.objects[hulk.0 as usize].damage, 3);
    assert_eq!(life(&g)[1], 38);
    assert_eq!(counters(&g, f), 5);
}

/// {5}{R/G}{R/G} less its {3}{R/G} the turn it entered: {2}{R/G}.
#[test]
fn abomination_power_up_hybrid_reduction() {
    let mut g = game_with(2, 2);
    let a = put(&mut g, 0, "Abomination, Terrifying Titan");
    g.objects[a.0 as usize].entered_turn = g.turn;
    let before = untapped_lands(&g, 0);
    activate(&mut g, a, 0, first);
    assert_eq!(before - untapped_lands(&g, 0), 3, "{{2}}{{R/G}}");
    assert_eq!(counters(&g, a), 1);
}

/// Hulk's {3} and the entered-this-turn reduction stack: {4}{W} less {1}{W} less {3} is free.
#[test]
fn hulk_stacks_with_the_entered_this_turn_reduction() {
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Hulk, Gamma Goliath");
    let b = hand(&mut g, 0, "Brave Brawler");
    cast(&mut g, b, first);
    let before = untapped_lands(&g, 0);
    activate(&mut g, b, 0, first);
    assert_eq!(before - untapped_lands(&g, 0), 0);
    assert_eq!(counters(&g, b), 2);
}

#[test]
fn abomination_power_up_fights() {
    let mut g = game_with(2, 2);
    let a = put(&mut g, 0, "Abomination, Terrifying Titan");
    let b = put(&mut g, 1, "Brave Brawler");
    activate(&mut g, a, 0, pick(vec![obj(b)]));
    assert_eq!(counters(&g, a), 1);
    assert_eq!(zone(&g, b), Zone::Graveyard);
    assert_eq!(g.objects[a.0 as usize].damage, 2);
}

// ---- teamwork ----

#[test]
fn team_tactics_adds_trample_with_teamwork() {
    let mut g = game_with(2, 1);
    let tapper = put(&mut g, 0, "Serpent Specialist");
    let target = put(&mut g, 0, "Brave Brawler");
    let c = hand(&mut g, 0, "Team Tactics");
    teamwork(&mut g, c, &[tapper], pick(vec![obj(target)]));
    assert!(tapped(&g, tapper));
    let k = g.keywords(target);
    assert!(k.has(Keywords::DOUBLE_STRIKE) && k.has(Keywords::TRAMPLE));
    let other = put(&mut g, 0, "Volcanic Villain");
    put(&mut g, 0, "Mountain");
    let c = hand(&mut g, 0, "Team Tactics");
    cast(&mut g, c, pick(vec![obj(other)]));
    let k = g.keywords(other);
    assert!(k.has(Keywords::DOUBLE_STRIKE) && !k.has(Keywords::TRAMPLE));
}

#[test]
fn too_evil_to_stay_dead_reaches_bigger_cards_with_teamwork() {
    let mut g = game_with(2, 1);
    let big = graveyard(&mut g, 0, "Hulk, Gamma Goliath");
    let small = graveyard(&mut g, 0, "Brave Brawler");
    let c = hand(&mut g, 0, "Too Evil to Stay Dead");
    act(&mut g, Action::Cast(c));
    let offered = object_targets(&g);
    assert!(offered.contains(&small) && !offered.contains(&big));
    act(&mut g, Action::Target(obj(small)));
    run(&mut g, first);
    assert_eq!(zone(&g, small), Zone::Battlefield);
    let tappers = [put(&mut g, 0, "Hulk, Gamma Goliath")];
    for l in ["Swamp", "Swamp", "Plains"] {
        put(&mut g, 0, l);
    }
    let c = hand(&mut g, 0, "Too Evil to Stay Dead");
    teamwork(&mut g, c, &tappers, pick(vec![obj(big)]));
    assert_eq!(zone(&g, big), Zone::Battlefield);
}

#[test]
fn helicarrier_strike_deals_four_with_teamwork() {
    let mut g = game_with(2, 1);
    let hulk = put(&mut g, 0, "Hulk, Gamma Goliath");
    let tapper = put(&mut g, 0, "Volcanic Villain");
    attack(&mut g, &[hulk]);
    let c = hand(&mut g, 0, "Helicarrier Strike");
    teamwork(&mut g, c, &[tapper], pick(vec![obj(hulk)]));
    assert_eq!(g.objects[hulk.0 as usize].damage, 4);
}

#[test]
fn we_say_thee_nay_asks_four_with_teamwork() {
    let mut g = game_with(2, 2);
    let tapper = put(&mut g, 0, "Volcanic Villain");
    let spell = hand(&mut g, 0, "Brave Brawler");
    act(&mut g, Action::Cast(spell));
    let nay = hand(&mut g, 0, "We Say Thee Nay!");
    act(&mut g, Action::CastWith(nay, tapper));
    let mut asked = None;
    run(&mut g, |g| match &g.decision {
        Some(Decision::PayOrCountered { cost, .. }) => {
            asked = Some(cost.generic);
            Action::No
        }
        _ => pick(vec![obj(spell)])(g),
    });
    assert_eq!(asked, Some(4));
    assert_eq!(zone(&g, spell), Zone::Graveyard);
}

#[test]
fn cruel_alliance_exiles_any_creature_and_gains_with_teamwork() {
    let mut g = game_with(2, 1);
    let big = put(&mut g, 1, "Hulk, Gamma Goliath");
    let c = hand(&mut g, 0, "Cruel Alliance");
    assert!(
        !g.legal_actions().contains(&Action::Cast(c)),
        "mana value 3 or less only"
    );
    let tapper = put(&mut g, 0, "Volcanic Villain");
    teamwork(&mut g, c, &[tapper], pick(vec![obj(big)]));
    assert_eq!(zone(&g, big), Zone::Exile);
    assert_eq!(life(&g)[0], 43);
}

#[test]
fn widows_bite_does_both_to_one_creature_with_teamwork() {
    // Both modes on one creature: two "target" words (CR 115.3), at two and four seats.
    for n in [2, 4] {
        let mut g = game_with(n, 1);
        let tapper = put(&mut g, 0, "Volcanic Villain");
        let target = put(&mut g, n - 1, "Pet Avengers");
        let c = hand(&mut g, 0, "Widow's Bite");
        assert!(!g.legal_actions().contains(&Action::CastModal(c, 2)));
        let power = g.power(target);
        teamwork(&mut g, c, &[tapper], pick(vec![obj(target)]));
        assert!(g.keywords(target).has(Keywords::DEATHTOUCH), "{n} seats");
        assert_eq!(g.power(target), power - 2, "{n} seats");
    }
}

/// Passes and answers until `card` is offered to be cast for free; returns those actions.
fn free_cast_offer(g: &mut Game, card: ObjId) -> Vec<Action> {
    let mut guard = 0;
    loop {
        let l = g.legal_actions();
        if l.iter()
            .any(|a| matches!(a, Action::CastModal(c, _) if *c == card))
        {
            return l;
        }
        guard += 1;
        assert!(guard < 200, "no free cast offered: {:?}", g.pending);
        let a = if l.contains(&Action::PassPriority) {
            Action::PassPriority
        } else {
            l[0]
        };
        act(g, a);
    }
}

/// Teamwork can't be paid during a free cast: cascading into a teamwork card offers no both-modes.
#[test]
fn a_cascade_into_a_teamwork_card_offers_no_both_modes() {
    for name in ["Widow's Bite", "HULK SMASH!"] {
        let mut g = game_with(2, 2);
        put(&mut g, 1, "Pet Avengers");
        put(&mut g, 1, "Sol Ring");
        put(&mut g, 0, "Brave Brawler");
        let card = g.add_card(0, cid(name), Zone::Library);
        let altisaur = hand(&mut g, 0, "Annoyed Altisaur");
        act(&mut g, Action::Cast(altisaur));
        let offered = free_cast_offer(&mut g, card);
        assert!(
            offered.contains(&Action::CastModal(card, 0)),
            "{name}: {offered:?}"
        );
        assert!(
            offered.contains(&Action::CastModal(card, 1)),
            "{name}: {offered:?}"
        );
        assert!(
            !offered.contains(&Action::CastModal(card, 2)),
            "{name}: both modes only with teamwork"
        );
        assert!(
            !offered
                .iter()
                .any(|a| matches!(a, Action::CastWith(c, _) if *c == card)),
            "{name}"
        );
    }
}

/// Lullmage's Familiar: "Whenever you cast a kicked spell": a teamwork cast isn't one.
#[test]
fn a_teamwork_cast_is_not_a_kicked_spell() {
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Lullmage's Familiar");
    let tapper = put(&mut g, 0, "Volcanic Villain");
    let target = put(&mut g, 0, "Brave Brawler");
    let c = hand(&mut g, 0, "Team Tactics");
    teamwork(&mut g, c, &[tapper], pick(vec![obj(target)]));
    assert!(tapped(&g, tapper));
    assert_eq!(life(&g)[0], 40, "teamwork: no life");
    let victim = put(&mut g, 1, "Pet Avengers");
    let lesson = hand(&mut g, 0, "Firebending Lesson");
    act(&mut g, Action::CastKicked(lesson));
    run(&mut g, pick(vec![obj(victim)]));
    assert_eq!(life(&g)[0], 42, "a kicked spell: 2 life");
}

#[test]
fn hulk_smash_does_both_with_teamwork() {
    let mut g = game_with(2, 1);
    let tapper = put(&mut g, 0, "Hulk, Gamma Goliath");
    let biter = put(&mut g, 0, "Volcanic Villain");
    let ring = put(&mut g, 1, "Sol Ring");
    let victim = put(&mut g, 1, "Brave Brawler");
    let c = hand(&mut g, 0, "HULK SMASH!");
    teamwork(
        &mut g,
        c,
        &[tapper],
        pick(vec![obj(ring), obj(biter), obj(victim)]),
    );
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    assert_eq!(zone(&g, victim), Zone::Graveyard);
}

#[test]
fn repulsor_blast_hits_the_controller_with_teamwork() {
    let mut g = game_with(2, 1);
    let tapper = put(&mut g, 0, "Volcanic Villain");
    let hulk = put(&mut g, 1, "Hulk, Gamma Goliath");
    let c = hand(&mut g, 0, "Repulsor Blast");
    teamwork(&mut g, c, &[tapper], pick(vec![obj(hulk)]));
    assert_eq!(zone(&g, hulk), Zone::Graveyard);
    assert_eq!(life(&g)[1], 38);
}

#[test]
fn go_nuts_does_both_with_teamwork() {
    let mut g = game_with(2, 1);
    let tapper = put(&mut g, 0, "Volcanic Villain");
    let mine = put(&mut g, 0, "Hulk, Gamma Goliath");
    let theirs = put(&mut g, 1, "Brave Brawler");
    let c = hand(&mut g, 0, "Go Nuts!");
    teamwork(&mut g, c, &[tapper], pick(vec![obj(mine), obj(theirs)]));
    assert_eq!(counters(&g, mine), 1);
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
}

#[test]
fn crossover_collaboration_makes_a_treasure_with_teamwork() {
    let mut g = game_with(2, 1);
    let tapper = put(&mut g, 0, "Volcanic Villain");
    let c = hand(&mut g, 0, "Crossover Collaboration");
    let exiled = g.objects.iter().filter(|o| o.zone == Zone::Exile).count();
    teamwork(&mut g, c, &[tapper], first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    assert_eq!(
        g.objects.iter().filter(|o| o.zone == Zone::Exile).count(),
        exiled + 2
    );
}

// ---- support, guard ----

#[test]
fn every_lane_w5_std1_card_is_supported() {
    for name in bolt_cards::scripts::W5_STD1_SCRIPTED {
        supported(name);
    }
    // Still parked (each needs more than these pieces):
    // Prismatic Ending: [needs:branch] (core-meta2's) — converge is W3cACount::W5cStd1(ConvergeSource); a
    //   target filter or resolution check against it is what's missing.
    // Sundering Archaic: [needs:count] target filter "mana value less than or equal to" the converge count.
    // Transcendent Archaic: [needs:branch] "If you draw one or more cards this way, discard two cards."
    // Archaic's Agony: [needs:other] excess damage exiles cards to play.
    // Fractal Tender: [needs:counters] "if you put a counter on this creature this turn".
    // Stature, Size Shifter: [needs:other] "can't be blocked if her power is 1 or less".
    // Kang the Conqueror: [needs:other] no power-up activations during the extra turn.
    // Thanos, the Mad Titan: [needs:choice] choose odd or even, destroy by mana value parity.
    // Nick Fury, Agent of S.H.I.E.L.D.: [needs:other] look at seven, put a Hero/Equipment/Vehicle, transform.
    // Loki Laufeyson: [needs:copy] delayed copy of the next small instant or sorcery.
    // White Tiger, Ava Ayala: [needs:token=The Tiger God, legendary 4/4 green Cat God creature token with "The Tiger God can't be blocked by more than one creature."]
    // Gamma Grotesque: [needs:count] "each creature you control with a counter on it" (any kind).
    // Earth's Mightiest Heroes: [needs:other] reveal eight, put one / any number of creature cards.
    // Murdock's Crusade: [needs:other] no "toughness 4 or greater" target filter.
    // Atlantis Attacks: [needs:token=6/5 blue Leviathan creature token with hexproof] "one or two" targets.
    // Agent Maria Hill: [needs:keyword-trigger] "becomes tapped to pay a teamwork cost".
}

/// Only this lane's cards use core lane std1's pieces (converge counts, tokens with counters,
/// power-up, teamwork, `W5cStd1Ext`).
#[test]
fn only_lane_w5_std1_cards_use_the_std1_pieces() {
    let cmd = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W5_STD1_SCRIPTED;
    for d in cmd.defs.iter() {
        let faces: Vec<&CardDef> = std::iter::once(d).chain(d.back.as_deref()).collect();
        let uses = faces.iter().any(|f| {
            f.lp_pb.w5c_std1 != Default::default() || f.activated.iter().any(|a| a.w5c_power_up) || {
                let s = format!(
                    "{:?}{:?}{:?}{:?}{:?}{:?}",
                    f.spell, f.kicked_spell, f.modes, f.triggers, f.activated, f.statics
                );
                s.contains("LaneW5cStd1") || s.contains("W5cStd1(")
            }
        });
        if uses {
            assert!(
                mine.contains(&d.name.as_str())
                    || [
                        "Deekah, Fractal Theorist",
                        "Zaxara, the Exemplary",
                        "Recursive Recruitment",
                        "Sundering Archaic",
                        "Transcendent Archaic"
                    ]
                    .contains(&d.name.as_str()), // w5_cnt1
                "{} uses lane std1's pieces",
                d.name
            );
        }
    }
}
