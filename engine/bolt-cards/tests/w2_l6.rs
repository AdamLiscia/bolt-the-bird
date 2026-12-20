//! Cards push 2, lane L6. Scripts in src/scripts/w2_l6.rs. Helpers copied from tests/nl_na.rs.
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
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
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

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => g.legal_actions()[0],
    };
    act(g, a);
}

/// Seat 0 attacks seat 1 with `attackers` (no blocks), through combat damage.
fn attack_with(g: &mut Game, attackers: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(g);
    }
}

fn lib(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

#[test]
fn every_lane_w2_l6_card_is_supported() {
    // Parked: see the list at the end of this file.
    for name in bolt_cards::scripts::W2_L6_SCRIPTED {
        supported(name);
    }
}

#[test]
fn razorgrass_ambush_needs_a_creature_in_combat_and_backs_onto_a_pay_life_land() {
    let mut g = game2();
    put(&mut g, 1, "Grizzly Bears");
    let a = hand(&mut g, 0, "Razorgrass Ambush // Razorgrass Field");
    let legal = g.legal_actions();
    assert!(!legal.contains(&Action::Cast(a)), "no creature in combat");
    assert!(legal.contains(&Action::PlayLand(a)));
    let before = life(&g)[0];
    act(&mut g, Action::PlayLand(a));
    run(&mut g, yes_or_first);
    assert_eq!(life(&g)[0], before - 3);
    assert!(!g.obj(a).tapped, "paid 3 life");
}

#[test]
fn stormkeld_vanguard_evades_small_blockers_and_bears_down_on_an_artifact() {
    let def = &game2().defs[cid("Stormkeld Vanguard // Bear Down")];
    assert_eq!(def.not_blocked_by_power_at_most, Some(2));
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let v = hand(&mut g, 0, "Stormkeld Vanguard // Bear Down");
    act(&mut g, Action::CastOmen(v));
    run(&mut g, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.obj(v).zone, Zone::Exile, "on an adventure");
}

#[test]
fn rummaging_goblin_discards_to_draw() {
    let mut g = game2();
    let r = put(&mut g, 0, "Rummaging Goblin");
    let card = hand(&mut g, 0, "Plains");
    let (h, l) = (g.players[0].hand.len(), lib(&g, 0));
    act(&mut g, Action::ActivateWith(r, 0, card));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), h);
    assert_eq!(lib(&g, 0), l - 1);
    assert_eq!(g.obj(card).zone, Zone::Graveyard);
    assert!(g.obj(r).tapped);
}

#[test]
fn one_with_the_wind_gives_two_two_and_flying() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let o = hand(&mut g, 0, "One With the Wind");
    cast_with(&mut g, o, pick(vec![Target::Object(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (4, 4));
    assert!(g.keywords(b).has(Keywords::FLYING));
}

#[test]
fn goldhound_sacrifices_for_any_color() {
    let mut g = game2();
    let h = put(&mut g, 0, "Goldhound");
    act(&mut g, Action::Activate(h, 0));
    settle(&mut g);
    assert_eq!(g.obj(h).zone, Zone::Graveyard);
    assert_eq!(g.players[0].pool.len(), 1);
}

#[test]
fn emblem_of_the_warmind_gives_your_creatures_haste() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let fresh = g.add_card(0, cid("Grizzly Bears"), Zone::Battlefield);
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let e = hand(&mut g, 0, "Emblem of the Warmind");
    act(&mut g, Action::Cast(e));
    assert!(
        !object_targets(&g).contains(&theirs),
        "enchant creature you control"
    );
    run(&mut g, pick(vec![Target::Object(b)]));
    assert!(g.keywords(fresh).has(Keywords::HASTE));
    assert!(!g.keywords(theirs).has(Keywords::HASTE));
}

#[test]
fn incubation_finds_a_creature_and_incongruity_leaves_a_frog_lizard() {
    let mut g = game2();
    g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let i = hand(&mut g, 0, "Incubation // Incongruity");
    let h = g.players[0].hand.len();
    cast_with(&mut g, i, yes_or_first);
    assert_eq!(g.players[0].hand.len(), h, "-1 cast, +1 Bears");
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let i = hand(&mut g, 0, "Incubation // Incongruity");
    act(&mut g, Action::CastOmen(i));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).zone, Zone::Exile);
    assert_eq!(tokens(&g, 1, "Frog Lizard").len(), 1);
}

#[test]
fn diligent_excavator_mills_on_a_historic_spell() {
    let mut g = game2();
    put(&mut g, 0, "Diligent Excavator");
    let ring = hand(&mut g, 0, "Sol Ring");
    let l = lib(&g, 1);
    cast_with(&mut g, ring, pick(vec![Target::Player(1)]));
    assert_eq!(lib(&g, 1), l - 2);
}

#[test]
fn glimmer_of_genius_scries_draws_and_gets_energy() {
    let mut g = game2();
    let gl = hand(&mut g, 0, "Glimmer of Genius");
    let h = g.players[0].hand.len();
    cast_with(&mut g, gl, first);
    assert_eq!(g.players[0].hand.len(), h + 1);
    assert_eq!(g.players[0].energy, 2);
}

#[test]
fn garruk_wildspeaker_untaps_two_lands_makes_a_beast_and_overruns() {
    let mut g = game2();
    let gk = put(&mut g, 0, "Garruk Wildspeaker");
    g.objects[gk.0 as usize].loyalty = 3;
    let lands: Vec<ObjId> = named(&g, 0, "Forest").into_iter().take(2).collect();
    for &l in &lands {
        g.objects[l.0 as usize].tapped = true;
    }
    act(&mut g, Action::Loyalty(gk, 0));
    let first_land = lands[0];
    act(&mut g, Action::Target(Target::Object(first_land)));
    assert!(!object_targets(&g).contains(&first_land), "two different lands");
    run(&mut g, pick(vec![Target::Object(lands[1])]));
    assert!(lands.iter().all(|&l| !g.obj(l).tapped));
    assert_eq!(g.obj(gk).loyalty, 4);

    let mut g = game2();
    let gk = put(&mut g, 0, "Garruk Wildspeaker");
    g.objects[gk.0 as usize].loyalty = 5;
    act(&mut g, Action::Loyalty(gk, 1));
    settle(&mut g);
    let beast = tokens(&g, 0, "Beast");
    assert_eq!(beast.len(), 1);
    assert_eq!((g.power(beast[0]), g.toughness(beast[0])), (3, 3));
    g.start_turn(5, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Loyalty(gk, 2));
    settle(&mut g);
    assert_eq!((g.power(beast[0]), g.toughness(beast[0])), (6, 6));
    assert!(g.keywords(beast[0]).has(Keywords::TRAMPLE));
}

#[test]
fn canyon_jerboa_pumps_your_team_on_landfall() {
    let mut g = game2();
    put(&mut g, 0, "Canyon Jerboa");
    let b = put(&mut g, 0, "Grizzly Bears");
    let f = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(f));
    settle(&mut g);
    assert_eq!((g.power(b), g.toughness(b)), (3, 3));
}

#[test]
fn timber_protector_pumps_treefolk_and_shields_treefolk_and_forests() {
    let mut g = game2();
    let tp = put(&mut g, 0, "Timber Protector");
    let other = put(&mut g, 0, "Deadwood Treefolk");
    let forest = named(&g, 0, "Forest")[0];
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert_eq!((g.power(other), g.toughness(other)), (4, 7));
    assert_eq!((g.power(tp), g.toughness(tp)), (4, 6), "other");
    assert!(g.keywords(other).has(Keywords::INDESTRUCTIBLE));
    assert!(g.keywords(forest).has(Keywords::INDESTRUCTIBLE));
    assert!(!g.keywords(bear).has(Keywords::INDESTRUCTIBLE));
    assert!(!g.keywords(tp).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn alpine_meadow_enters_tapped_for_red_or_white() {
    let mut g = game2();
    let m = hand(&mut g, 0, "Alpine Meadow");
    act(&mut g, Action::PlayLand(m));
    settle(&mut g);
    assert!(g.obj(m).tapped);
    let def = &g.defs[cid("Alpine Meadow")];
    assert!(def.types.snow);
    let mana = def.mana.unwrap();
    assert!(mana.colors[3] && mana.colors[0] && !mana.colors[1]);
}

#[test]
fn kyren_negotiations_taps_a_creature_to_ping_a_player() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kyren Negotiations");
    let b = put(&mut g, 0, "Grizzly Bears");
    let before = life(&g)[1];
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::ActivateWith(x, 0, y) if *x == k && *y == b))
        .or_else(|| {
            g.legal_actions()
                .into_iter()
                .find(|a| matches!(a, Action::Activate(x, 0) if *x == k))
        })
        .expect("activatable");
    act(&mut g, a);
    run(&mut g, pick(vec![Target::Player(1), Target::Object(b)]));
    assert_eq!(life(&g)[1], before - 1);
    assert!(g.obj(b).tapped);
}

#[test]
fn soul_manipulation_counters_a_creature_spell_and_returns_a_creature_card() {
    let mut g = game2();
    let dead = graveyard(&mut g, 0, "Grizzly Bears");
    let bear = hand(&mut g, 1, "Grizzly Bears");
    let sm = hand(&mut g, 0, "Soul Manipulation");
    // Seat 1 casts a creature; seat 0 answers with both modes.
    g.start_turn(4, 1);
    advance(&mut g, |g| {
        g.step == Step::Main1 && g.pending == Pending::Priority(1)
    });
    act(&mut g, Action::Cast(bear));
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(0));
    act(&mut g, Action::CastModal(sm, 2));
    let mut answers = vec![
        Action::Target(Target::Object(bear)),
        Action::Target(Target::Object(dead)),
    ]
    .into_iter();
    run(&mut g, move |g| {
        let l = g.legal_actions();
        answers.next().filter(|a| l.contains(a)).unwrap_or(l[0])
    });
    assert_eq!(g.obj(bear).zone, Zone::Graveyard, "countered");
    assert_eq!(g.obj(dead).zone, Zone::Hand);
}

#[test]
fn song_of_the_worldsoul_populates_on_each_spell() {
    let mut g = game2();
    put(&mut g, 0, "Song of the Worldsoul");
    let b = hand(&mut g, 0, "Grizzly Bears");
    // A token to copy: Beast Within's Beast.
    let mine = put(&mut g, 0, "Sol Ring");
    let bw = hand(&mut g, 0, "Beast Within");
    cast_with(&mut g, bw, pick(vec![Target::Object(mine)]));
    assert_eq!(
        tokens(&g, 0, "Beast").len(),
        1,
        "no token to copy on cast; then the Beast"
    );
    cast_with(&mut g, b, first);
    assert_eq!(tokens(&g, 0, "Beast").len(), 2, "populated");
}

#[test]
fn cathodion_adds_three_colorless_when_it_dies() {
    let mut g = game2();
    let c = put(&mut g, 0, "Cathodion");
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![Target::Object(c)]));
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(g.players[0].pool.len(), 3);
}

#[test]
fn lilianas_devotee_pumps_zombies_and_pays_for_a_zombie_after_a_death() {
    let mut g = game2();
    put(&mut g, 0, "Liliana's Devotee");
    let z = put(&mut g, 0, "Llanowar Dead");
    assert_eq!((g.power(z), g.toughness(z)), (3, 2));
    let b = put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![Target::Object(b)]));
    advance(&mut g, |g| {
        g.step == Step::End && matches!(g.pending, Pending::Decide(_))
    });
    act(&mut g, Action::Yes);
    run(&mut g, yes_or_first);
    let zs = tokens(&g, 0, "Zombie");
    assert_eq!(zs.len(), 1);
    assert_eq!(g.power(zs[0]), 3);
}

#[test]
fn tribute_mage_finds_a_two_drop_artifact() {
    let mut g = game2();
    let ring = g.add_card(0, cid("Sol Ring"), Zone::Library);
    let two = g.add_card(0, cid("Mind Stone"), Zone::Library);
    let m = hand(&mut g, 0, "Tribute Mage");
    act(&mut g, Action::Cast(m));
    let mut offered_ring = false;
    run(&mut g, |g| {
        let l = g.legal_actions();
        offered_ring |= l.contains(&Action::Pick(ring));
        if l.contains(&Action::Pick(two)) {
            Action::Pick(two)
        } else {
            yes_or_first(g)
        }
    });
    assert!(!offered_ring, "mana value 1");
    assert_eq!(g.obj(two).zone, Zone::Hand);
}

#[test]
fn ulvenwald_hydra_counts_lands_and_fetches_one_tapped() {
    let mut g = game2();
    let land = g.add_card(0, cid("Forest"), Zone::Library);
    let h = hand(&mut g, 0, "Ulvenwald Hydra");
    let lands = g.permanents(0).filter(|&x| g.def_of(x).types.land).count() as i32;
    cast_with(&mut g, h, |g| {
        if g.legal_actions().contains(&Action::Pick(land)) {
            Action::Pick(land)
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(land).zone, Zone::Battlefield);
    assert!(g.obj(land).tapped);
    assert_eq!((g.power(h), g.toughness(h)), (lands + 1, lands + 1));
}

#[test]
fn stolen_identity_copies_an_artifact_and_encodes() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let ring = put(&mut g, 1, "Sol Ring");
    let si = hand(&mut g, 0, "Stolen Identity");
    act(&mut g, Action::Cast(si));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(ring))) {
            Action::Target(Target::Object(ring))
        } else if l.contains(&Action::Pick(elf)) {
            Action::Pick(elf)
        } else {
            l[0]
        }
    });
    assert_eq!(tokens(&g, 0, "Sol Ring").len(), 1);
    assert_eq!(g.obj(si).zone, Zone::Exile, "encoded");
}

#[test]
fn dormant_volcano_bounces_an_untapped_mountain_or_is_sacrificed() {
    let mut g = game2();
    let mountain = named(&g, 0, "Mountain")[0];
    let v = hand(&mut g, 0, "Dormant Volcano");
    act(&mut g, Action::PlayLand(v));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(mountain)) {
            Action::Pick(mountain)
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(v).zone, Zone::Battlefield);
    assert!(g.obj(v).tapped);
    assert_eq!(g.obj(mountain).zone, Zone::Hand);
}

#[test]
fn pashalik_mons_pings_when_a_goblin_dies_and_makes_goblins() {
    let mut g = game2();
    let p = put(&mut g, 0, "Pashalik Mons");
    let before = life(&g)[1];
    act(&mut g, Action::ActivateWith(p, 0, p));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(g.obj(p).zone, Zone::Graveyard, "sacrificed itself");
    assert_eq!(tokens(&g, 0, "Goblin").len(), 2);
    assert_eq!(life(&g)[1], before - 1, "its own death trigger");
}

#[test]
fn captivating_crew_steals_untaps_and_hastes_at_sorcery_speed() {
    let mut g = game2();
    let c = put(&mut g, 0, "Captivating Crew");
    let b = put(&mut g, 1, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).controller, 0);
    assert!(!g.obj(b).tapped);
    assert!(g.keywords(b).has(Keywords::HASTE));
}

#[test]
fn prognostic_sphinx_discards_for_hexproof_and_taps() {
    let mut g = game2();
    let sp = put(&mut g, 0, "Prognostic Sphinx");
    let card = hand(&mut g, 0, "Plains");
    act(&mut g, Action::ActivateWith(sp, 0, card));
    settle(&mut g);
    assert_eq!(g.obj(card).zone, Zone::Graveyard);
    assert!(g.keywords(sp).has(Keywords::HEXPROOF));
    assert!(g.obj(sp).tapped);
}

#[test]
fn lazotep_plating_amasses_and_gives_you_and_yours_hexproof() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let lp = hand(&mut g, 0, "Lazotep Plating");
    cast_with(&mut g, lp, first);
    let army = tokens(&g, 0, "Zombie Army");
    assert_eq!(army.len(), 1);
    assert_eq!(g.obj(army[0]).counters, 1);
    assert!(g.keywords(b).has(Keywords::HEXPROOF));
}

#[test]
fn goblin_wardriver_battle_cries_the_other_attackers() {
    let mut g = game2();
    let w = put(&mut g, 0, "Goblin Wardriver");
    let b = put(&mut g, 0, "Grizzly Bears");
    let before = life(&g)[1];
    attack_with(&mut g, &[w, b]);
    assert_eq!(life(&g)[1], before - 5, "2 + (2 + 1)");
}

#[test]
fn gaeas_gift_counters_and_protects() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let gg = hand(&mut g, 0, "Gaea's Gift");
    cast_with(&mut g, gg, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).counters, 1);
    let k = g.keywords(b);
    assert!(k.has(Keywords::REACH) && k.has(Keywords::TRAMPLE));
    assert!(k.has(Keywords::HEXPROOF) && k.has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn squee_returns_from_the_graveyard_at_your_upkeep() {
    let mut g = game2();
    let sq = graveyard(&mut g, 0, "Squee, Goblin Nabob");
    g.start_turn(5, 0);
    advance(&mut g, |g| {
        g.obj(sq).zone != Zone::Graveyard || g.step == Step::Main1
    });
    assert_eq!(g.obj(sq).zone, Zone::Hand);
}

#[test]
fn necrogoyf_counts_creature_cards_and_makes_each_player_discard() {
    let mut g = game2();
    let n = put(&mut g, 0, "Necrogoyf");
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 1, "Llanowar Elves");
    graveyard(&mut g, 1, "Sol Ring");
    assert_eq!((g.power(n), g.toughness(n)), (2, 4));
    hand(&mut g, 1, "Plains");
    let h = g.players[1].hand.len();
    g.start_turn(4, 1);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(g.players[1].hand.len(), h, "-1 discard, +1 draw");
    assert!(g.defs[cid("Necrogoyf")].mana_ext.madness.is_some());
}

#[test]
fn general_kreat_makes_an_attacking_goblin_and_pings_on_entries() {
    let mut g = game2();
    let k = put(&mut g, 0, "General Kreat, the Boltbringer");
    let before = life(&g)[1];
    attack_with(&mut g, &[k]);
    let goblins = tokens(&g, 0, "Goblin");
    assert_eq!(goblins.len(), 1);
    // 2 (Kreat) + 1 (the Goblin) + 1 (the Goblin entering).
    assert_eq!(life(&g)[1], before - 4);
}

#[test]
fn sonic_screwdriver_untaps_scries_and_makes_unblockable() {
    let mut g = game2();
    let sc = put(&mut g, 0, "Sonic Screwdriver");
    let ring = put(&mut g, 0, "Sol Ring");
    g.objects[ring.0 as usize].tapped = true;
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(sc, 0));
    run(&mut g, pick(vec![Target::Object(ring)]));
    assert!(!g.obj(ring).tapped);
    g.objects[sc.0 as usize].tapped = false;
    act(&mut g, Action::Activate(sc, 2));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert!(g.keywords(b).has(Keywords::UNBLOCKABLE));
}

#[test]
fn south_pole_voyager_gains_and_draws_on_the_second_ally() {
    let mut g = game2();
    let v = hand(&mut g, 0, "South Pole Voyager");
    let ally = hand(&mut g, 0, "South Pole Voyager");
    let l0 = life(&g)[0];
    cast_with(&mut g, v, first);
    assert_eq!(life(&g)[0], l0 + 1);
    let h = g.players[0].hand.len();
    cast_with(&mut g, ally, first);
    // The first Voyager's second resolution draws; the second's own first doesn't.
    assert_eq!(life(&g)[0], l0 + 3);
    assert_eq!(g.players[0].hand.len(), h - 1 + 1);
}

#[test]
fn triumphant_adventurer_has_first_strike_on_your_turn_and_ventures() {
    let mut g = game2();
    let t = put(&mut g, 0, "Triumphant Adventurer");
    assert!(g.keywords(t).has(Keywords::FIRST_STRIKE));
    attack_with(&mut g, &[t]);
    assert!(g.venture[0].is_some());
    g.start_turn(4, 1);
    assert!(!g.keywords(t).has(Keywords::FIRST_STRIKE));
}

#[test]
fn cut_your_losses_mills_half_and_casualty_copies() {
    let mut g = game2();
    for _ in 0..10 {
        g.add_card(1, cid("Plains"), Zone::Library);
    }
    let l = lib(&g, 1);
    let c = hand(&mut g, 0, "Cut Your Losses");
    cast_with(&mut g, c, pick(vec![Target::Player(1)]));
    assert_eq!(lib(&g, 1), l - l / 2);
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let tiny = put(&mut g, 0, "Llanowar Elves");
    let c = hand(&mut g, 0, "Cut Your Losses");
    let legal = g.legal_actions();
    assert!(!legal.contains(&Action::CastWith(c, tiny)), "power 2 or greater");
    let l = lib(&g, 1);
    act(&mut g, Action::CastWith(c, bears));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Player(1))) {
            Action::Target(Target::Player(1))
        } else {
            no_or_first(g)
        }
    });
    let once = l - l / 2;
    assert_eq!(lib(&g, 1), once - once / 2, "the copy mills half again");
}

#[test]
fn sledge_class_seedship_stations_to_a_flier_that_puts_in_creatures() {
    let mut g = game2();
    let sh = put(&mut g, 0, "Sledge-Class Seedship");
    assert!(!g.types_of(sh).creature);
    g.objects[sh.0 as usize].kind_counters = 7;
    assert!(g.types_of(sh).creature);
    assert!(g.keywords(sh).has(Keywords::FLYING));
    let b = hand(&mut g, 0, "Grizzly Bears");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(sh));
    act(&mut g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(b)) {
            act(&mut g, Action::Pick(b));
        } else if l.contains(&Action::Yes) {
            act(&mut g, Action::Yes);
        } else {
            step(&mut g);
        }
    }
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
}

// ---- Second shift: cards that waited on a token (grown in this worktree) ----

#[test]
fn call_the_skybreaker_makes_a_flying_elemental_and_retraces() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Call the Skybreaker");
    cast_with(&mut g, c, first);
    let e = tokens(&g, 0, "Elemental");
    assert_eq!(e.len(), 1);
    assert_eq!((g.power(e[0]), g.toughness(e[0])), (5, 5));
    assert!(g.keywords(e[0]).has(Keywords::FLYING));
    assert_eq!(
        g.def_of(e[0]).colors,
        [false, true, false, true, false],
        "blue and red"
    );
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    let land = hand(&mut g, 0, "Mountain");
    act(&mut g, Action::CastWith(c, land));
    settle(&mut g);
    assert_eq!(g.obj(land).zone, Zone::Graveyard, "discarded for retrace");
    assert_eq!(tokens(&g, 0, "Elemental").len(), 2);
}

#[test]
fn hunted_dragon_gives_an_opponent_three_first_strike_knights() {
    let mut g = game2();
    let d = hand(&mut g, 0, "Hunted Dragon");
    cast_with(&mut g, d, pick(vec![Target::Player(1)]));
    assert!(g.keywords(d).has(Keywords::FLYING) && g.keywords(d).has(Keywords::HASTE));
    let k = tokens(&g, 1, "Knight");
    assert_eq!(k.len(), 3, "the opponent's");
    assert!(tokens(&g, 0, "Knight").is_empty());
    assert_eq!((g.power(k[0]), g.toughness(k[0])), (2, 2));
    assert!(g.keywords(k[0]).has(Keywords::FIRST_STRIKE));
    assert_eq!(g.def_of(k[0]).colors, [true, false, false, false, false]);
}

#[test]
fn retrofitter_foundry_climbs_servo_thopter_construct() {
    let mut g = game2();
    let f = put(&mut g, 0, "Retrofitter Foundry");
    act(&mut g, Action::Activate(f, 1));
    settle(&mut g);
    let servo = tokens(&g, 0, "Servo");
    assert_eq!(servo.len(), 1);
    assert!(g.obj(f).tapped);
    act(&mut g, Action::Activate(f, 0));
    settle(&mut g);
    assert!(!g.obj(f).tapped, "{{3}}: untap");
    act(&mut g, Action::ActivateWith(f, 2, servo[0]));
    settle(&mut g);
    assert!(tokens(&g, 0, "Servo").is_empty(), "the Servo sacrificed");
    let thopter = tokens(&g, 0, "Thopter");
    assert_eq!(thopter.len(), 1);
    act(&mut g, Action::Activate(f, 0));
    settle(&mut g);
    act(&mut g, Action::ActivateWith(f, 3, thopter[0]));
    settle(&mut g);
    assert!(tokens(&g, 0, "Thopter").is_empty(), "the Thopter sacrificed");
    let c = tokens(&g, 0, "Construct");
    assert_eq!(c.len(), 1);
    assert_eq!((g.power(c[0]), g.toughness(c[0])), (4, 4));
    assert!(g.types_of(c[0]).artifact && g.types_of(c[0]).creature);
}

#[test]
fn virtue_of_loyalty_knights_on_the_adventure_then_grows_and_untaps_at_your_end_step() {
    let mut g = game2();
    let v = hand(&mut g, 0, "Virtue of Loyalty // Ardenvale Fealty");
    act(&mut g, Action::CastOmen(v));
    settle(&mut g);
    let k = tokens(&g, 0, "Knight");
    assert_eq!(k.len(), 1);
    assert!(g.keywords(k[0]).has(Keywords::VIGILANCE));
    assert_eq!(g.obj(v).zone, Zone::Exile, "on an adventure");
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    put(&mut g, 0, "Virtue of Loyalty // Ardenvale Fealty");
    advance(&mut g, |g| g.obj(b).counters == 1 && g.items.is_empty());
    assert!(!g.obj(b).tapped, "untapped");
    assert_eq!(g.obj(k[0]).counters, 1);
    assert_eq!(g.step, Step::End);
}

#[test]
fn three_blind_mice_makes_a_mouse_then_copies_it() {
    let mut g = game2();
    let m = hand(&mut g, 0, "Three Blind Mice");
    cast_with(&mut g, m, first);
    let mice = tokens(&g, 0, "Mouse");
    assert_eq!(mice.len(), 1, "chapter I");
    assert_eq!((g.power(mice[0]), g.toughness(mice[0])), (1, 1));
    assert_eq!(g.def_of(mice[0]).colors, [true, false, false, false, false]);
    turn_of(&mut g, 5, 0);
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Mouse").len(), 2, "chapter II copies the Mouse");
}

#[test]
fn wake_the_dragon_steals_an_artifact_on_combat_damage_and_has_flashback() {
    let mut g = game2();
    let w = hand(&mut g, 0, "Wake the Dragon");
    cast_with(&mut g, w, first);
    let d = tokens(&g, 0, "Dragon");
    assert_eq!(d.len(), 1);
    assert_eq!((g.power(d[0]), g.toughness(d[0])), (6, 6));
    assert!(g.keywords(d[0]).has(Keywords::FLYING) && g.keywords(d[0]).has(Keywords::MENACE));
    assert_eq!(g.def_of(d[0]).colors, [false, false, true, true, false]);
    assert!(g.legal_actions().contains(&Action::CastFlashback(w)));
    g.objects[d[0].0 as usize].since_turn = 0;
    let a = put(&mut g, 1, "Retrofitter Foundry");
    let before = life(&g)[1];
    attack_with(&mut g, &[d[0]]);
    assert_eq!(life(&g)[1], before - 6);
    assert_eq!(g.obj(a).controller, 0, "gained control of the artifact");
}

// Parked (each needs a bolt-core piece or a new token):
// Together Forever (support + delayed return-on-death), Daretti Scrap Savant (discard-up-to-N then
// draw that many; artifact emblem), Hour of Revelation (cost reduction by nonland permanent
// count), Bosh (damage = sacrificed artifact's mana value), Increasing Devotion (no "five, or ten
// if cast from a graveyard"), Surge to Victory, Zombie Apocalypse (mass Zombie reanimate + destroy
// all Humans), Spirit of the Labyrinth (draw limit is opponents-only), Sidar Kondo (flanking),
// Xolatoyac (flood counters), Omnath Locus of the Void (unspent mana), Wildfire Devils, Kalemne's
// Captain (fixed Monstrosity N + exile all artifacts and enchantments), Master Warcraft, Access
// Denied (X Thopters = countered spell's mana value), Ancient Cellarspawn, Leadership Vacuum (no
// commanders-to-command-zone effect), Lathiel (distribute counters), Multiclass Baldric, Den of
// the Bugbear (enters tapped IF two or more other lands; manland with attack token), Galactus,
// Tempt with Reflections, Ravenous Rotbelly, Esix, Timothar, Loaming Shaman (any number of target
// cards), Audacious Reshapers, Hungry Lynx (no "Cats you control have protection from Rats" grant;
// only an Aura grants protection from a subtype), Grist, Workshop Elders, Reign of the Pit (no X =
// total power of the creatures each player sacrificed), Battle Screech (flashback by tapping three
// white creatures), Commander's Insight, Replicating Ring (no "then if it has eight or more night
// counters, remove all of them" check mid-resolution), Melek, Riders of Gavony, Silkguard,
// Avacyn's Judgment, Twinning Staff, Svogthos (animated P/T from graveyard count), Deadwood
// Treefolk (vanishing), Siege Behemoth, Druidic Satchel, Broadside Bombardiers (boast), Cleansing
// Beam (radiance), Curse of the Nightly Hunt, Wing Shards (no "sacrifices an attacking creature"),
// Turntimber Sower (sacrifice-three-creatures cost: the engine picks two), Lightning Runner,
// Psychic Paper, Green Sun's Twilight, Solitary Confinement (shroud for you,
// sacrifice-unless-discard), Muraganda Raceway (speed), Agent of Treachery (permanent control
// change; "permanents you don't own"), Mikey & Leo (only "a counter is put", not "you put"), Daxos
// (toughness = devotion), Rug of Smothering, Clive, Skitterbeam Battalion (prototype), Tori
// D'Avenant, Chaotic Transformation, Gate to the Aether, Druid's Familiar (paired +2/+2),
// Vastlands Scavenger (prepared), Alexios, Flowering of the White Tree (legendary +2/+1 and ward
// grant), Day of Destiny (legendary anthem is power-only), Shroofus Sproutsire, Arcbound Ravager
// (modular), Banishment, Clockwork Dragon, Soulbright Flamekin (third resolution), Norin, Sword of
// Wealth and Power, Scout the City, Thranduil, Selfless Safewright, Old Fat Spider Can't See Me,
// Waterlogged Teachings (no "instant or a card with flash" search), Raid Bombardment
// (power-2-or-less attacker trigger), Whiskervale Forerunner (valiant), Dewdrop Cure, Armix,
// Tasigur, Shiko and Narset, Promise of Aclazotz, Kopala, Bess, Infantry Shield, Gylwain (Roles),
// Tamiyo's Logbook (activation discount per artifact), Orator of Ojutai, Wrathful Raptors,
// Skyhunter Strike Force (lieutenant melee grant), Fiend of the Shadows, Cacophony Unleashed,
// Okaun / Krark's Thumb / Stitch in Time (coin flips), Faldorn, Bonecrusher Giant (no "that
// spell's controller" recipient), Polluted Cistern, Demolisher Spawn (no delirium trigger
// condition), Nissa Leyline Tamer, Memnarch (draw per artifact), Jhoira, Grima, Summons of
// Saruman, Barbarian Class, Oni-Cult Anvil, Stuffy Doll, Dissipation Field, Mass of Mysteries,
// Subterfuge, Horde of Notions, Curator Beastie, Landroval, Bilbo, Infested Thrinax, Otharri,
// Reunion of the House, Tip the Scales, Betor, Tayam, Soulflayer, Perrie, Mezzio Mugger, Grime
// Gorger. Winged Coatl needs no script (keywords only; already supported).
