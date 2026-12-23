//! Lane PB: mana-shaped parks (restricted multi-mana, spend triggers). Scripts in src/scripts/pg_p3_mana.rs.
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

fn tap_lands(g: &mut Game, p: usize, keep: &[&str]) {
    let mut keep: Vec<&str> = keep.to_vec();
    for x in g.permanents(p).collect::<Vec<_>>() {
        if !g.types_of(x).land {
            continue;
        }
        let name = g.def_of(x).name.clone();
        if let Some(i) = keep.iter().position(|k| *k == name) {
            keep.remove(i);
            continue;
        }
        g.objects[x.0 as usize].tapped = true;
    }
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

#[test]
fn every_mana_card_is_supported() {
    for &name in bolt_cards::scripts::PG_P3_MANA_SCRIPTED {
        assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
    }
}

#[test]
fn vedalken_engineer_pays_two_for_artifacts_only() {
    for seats in [2, 4] {
        let mut g = game(seats);
        tap_lands(&mut g, 0, &[]);
        ready(&mut g, 0, "Vedalken Engineer");
        let boots = hand(&mut g, 0, "Swiftfoot Boots");
        let hawk = hand(&mut g, 0, "Healer's Hawk");
        assert!(!can(&g, Action::Cast(hawk)), "not a creature spell");
        assert!(can(&g, Action::Cast(boots)), "two mana for an artifact");
        play(&mut g, Action::Cast(boots), &[]);
        assert_eq!(g.obj(boots).zone, Zone::Battlefield);
    }
}

#[test]
fn nardole_makes_blue_per_counter_for_noncreature_spells() {
    for seats in [2, 4] {
        let mut g = game(seats);
        tap_lands(&mut g, 0, &[]);
        let nardole = ready(&mut g, 0, "Nardole, Resourceful Cyborg");
        let boots = hand(&mut g, 0, "Swiftfoot Boots");
        let strix = hand(&mut g, 0, "Strix Lookout");
        assert!(!can(&g, Action::Cast(boots)), "no counters, no mana");
        g.objects[nardole.0 as usize].counters = 2;
        assert!(!can(&g, Action::Cast(strix)), "not for a creature spell");
        assert!(can(&g, Action::Cast(boots)), "two counters, two mana");
        play(&mut g, Action::Cast(boots), &[]);
        assert_eq!(g.obj(boots).zone, Zone::Battlefield);
    }
}

#[test]
fn overgrown_zealot_makes_two_only_to_turn_face_up() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let mystic = hand(&mut g, 0, "Rattleclaw Mystic");
        play(&mut g, Action::CastAlternative(mystic), &[]);
        assert!(g.obj(mystic).face_down);
        tap_lands(&mut g, 0, &[]);
        let zealot = ready(&mut g, 0, "Overgrown Zealot");
        let strix = hand(&mut g, 0, "Strix Lookout");
        let hawk = hand(&mut g, 0, "Healer's Hawk");
        assert!(can(&g, Action::Cast(hawk)), "one mana of any color");
        assert!(!can(&g, Action::Cast(strix)), "two only to turn face up");
        assert!(can(&g, Action::Activate(mystic, 0)), "morph {{2}}");
        act(&mut g, Action::Activate(mystic, 0));
        assert!(!g.obj(mystic).face_down);
        assert!(g.obj(zealot).tapped);
    }
}

#[test]
fn primal_beyond_reveals_an_elemental_and_makes_any_color_for_elementals() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let tapped = hand(&mut g, 0, "Primal Beyond");
        play(&mut g, Action::PlayLand(tapped), &[]);
        assert!(g.obj(tapped).tapped, "no Elemental to reveal");
        let mut g = game(seats);
        let hound = hand(&mut g, 0, "Floodhound");
        let beyond = hand(&mut g, 0, "Primal Beyond");
        play(&mut g, Action::PlayLand(beyond), &[]);
        assert!(!g.obj(beyond).tapped, "Floodhound revealed");
        tap_lands(&mut g, 0, &["Primal Beyond"]);
        let hawk = hand(&mut g, 0, "Healer's Hawk");
        assert!(!can(&g, Action::Cast(hawk)), "{{W}} only for an Elemental");
        assert!(can(&g, Action::Cast(hound)), "{{U}} for an Elemental");
        play(&mut g, Action::Cast(hound), &[]);
        assert_eq!(g.obj(hound).zone, Zone::Battlefield);
    }
}

#[test]
fn scaled_nurturer_gains_two_when_its_mana_casts_a_dragon() {
    for seats in [2, 4] {
        let mut g = game(seats);
        tap_lands(&mut g, 0, &["Mountain", "Mountain"]);
        ready(&mut g, 0, "Scaled Nurturer");
        let whelp = hand(&mut g, 0, "Firespitter Whelp");
        play(&mut g, Action::Cast(whelp), &[]);
        assert_eq!(g.obj(whelp).zone, Zone::Battlefield);
        assert_eq!(life(&g)[0], 42, "{seats} seats");
        // Not a Dragon: no life.
        let mut g = game(seats);
        tap_lands(&mut g, 0, &["Mountain", "Mountain"]);
        ready(&mut g, 0, "Scaled Nurturer");
        let hydra = hand(&mut g, 0, "Mossborn Hydra");
        play(&mut g, Action::Cast(hydra), &[]);
        assert_eq!(g.obj(hydra).zone, Zone::Battlefield);
        assert_eq!(life(&g)[0], 40);
    }
}

#[test]
fn gilanra_draws_when_its_mana_casts_a_big_spell() {
    for seats in [2, 4] {
        let mut g = game(seats);
        tap_lands(&mut g, 0, &["Forest", "Plains", "Plains", "Plains", "Plains"]);
        ready(&mut g, 0, "Gilanra, Caller of Wirewood");
        let stomper = hand(&mut g, 0, "Apothecary Stomper");
        let h = hands(&g)[0];
        play(&mut g, Action::Cast(stomper), &[]);
        assert_eq!(g.obj(stomper).zone, Zone::Battlefield);
        assert_eq!(hands(&g)[0], h, "cast one, drew one ({seats} seats)");
        let mut g = game(seats);
        tap_lands(&mut g, 0, &["Plains", "Plains"]);
        ready(&mut g, 0, "Gilanra, Caller of Wirewood");
        let hydra = hand(&mut g, 0, "Mossborn Hydra");
        let h = hands(&g)[0];
        play(&mut g, Action::Cast(hydra), &[]);
        assert_eq!(g.obj(hydra).zone, Zone::Battlefield);
        assert_eq!(hands(&g)[0], h - 1, "mana value 3: no card");
    }
}

#[test]
fn chocobo_camp_counters_the_next_bird_and_makes_landfall_birds() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let camp = hand(&mut g, 0, "Chocobo Camp");
        play(&mut g, Action::PlayLand(camp), &[]);
        assert!(g.obj(camp).tapped, "no legendary creature");
        let mut g = game(seats);
        ready(&mut g, 0, "Kediss, Emberclaw Familiar");
        let camp = hand(&mut g, 0, "Chocobo Camp");
        play(&mut g, Action::PlayLand(camp), &[]);
        assert!(!g.obj(camp).tapped, "a legendary creature");
        tap_lands(&mut g, 0, &["Chocobo Camp", "Island"]);
        let strix = hand(&mut g, 0, "Strix Lookout");
        let (p0, t0) = (g.def_of(strix).power, g.def_of(strix).toughness);
        play(&mut g, Action::Cast(strix), &[]);
        assert!(g.obj(camp).tapped);
        assert_eq!(
            (g.power(strix), g.toughness(strix)),
            (p0 + 1, t0 + 1),
            "an extra counter"
        );
        // The next Bird gets none.
        tap_lands(&mut g, 0, &[]);
        for x in g.permanents(0).collect::<Vec<_>>() {
            if g.def_of(x).name == "Plains" {
                g.objects[x.0 as usize].tapped = false;
            }
        }
        let hawk = hand(&mut g, 0, "Healer's Hawk");
        play(&mut g, Action::Cast(hawk), &[]);
        assert_eq!(g.power(hawk), g.def_of(hawk).power);
    }
    for seats in [2, 4] {
        let mut g = game(seats);
        let camp = ready(&mut g, 0, "Chocobo Camp");
        play(&mut g, Action::Activate(camp, 0), &[]);
        let bird = g
            .permanents(0)
            .find(|&x| g.def_of(x).name == "Bird")
            .expect("a Bird token");
        assert_eq!((g.power(bird), g.toughness(bird)), (2, 2));
        let forest = hand(&mut g, 0, "Forest");
        play(&mut g, Action::PlayLand(forest), &[]);
        assert_eq!(g.power(bird), 3, "landfall +1/+0");
    }
}

#[test]
fn nexos_basics_make_two_colorless_for_x_costs_only() {
    for seats in [2, 4] {
        for nexos in [false, true] {
            let mut g = game(seats);
            tap_lands(&mut g, 0, &["Forest", "Forest"]);
            let hydra = hand(&mut g, 0, "Hungering Hydra");
            let mossborn = hand(&mut g, 0, "Mossborn Hydra");
            if nexos {
                ready(&mut g, 0, "Nexos");
            }
            assert!(!can(&g, Action::Cast(mossborn)), "no {{X}} in its cost");
            assert_eq!(can(&g, Action::CastX(hydra, 3)), nexos, "{seats} seats");
            if nexos {
                play(&mut g, Action::CastX(hydra, 3), &[]);
                assert_eq!(g.obj(hydra).zone, Zone::Battlefield);
                assert_eq!(g.obj(hydra).counters, 3);
            }
        }
    }
}

fn attack_to_blockers(g: &mut Game, c: ObjId, q: usize, turn: u32) {
    to_main1(g, turn, 0);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    if g.multi_combat {
        act(g, Action::AttackPlayer(c, q));
    } else {
        act(g, Action::Attack(c));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::DeclareBlockers || g.pending != Pending::Priority(0) || !g.items.is_empty() {
        step(g);
    }
}

#[test]
fn splinters_technique_sneaks_in_returning_an_unblocked_attacker() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let elf = ready(&mut g, 0, "Llanowar Elves");
        let tech = hand(&mut g, 0, "Splinter's Technique");
        assert!(
            !can(&g, Action::CastWith(tech, elf)),
            "only in the declare blockers step"
        );
        attack_to_blockers(&mut g, elf, 1, 5);
        assert!(
            can(&g, Action::CastWith(tech, elf)),
            "{seats} seats: {:?}",
            g.legal_actions()
        );
        assert!(!can(&g, Action::Cast(tech)), "a sorcery otherwise");
        let lands = untapped_lands(&g, 0);
        let h = hands(&g)[0];
        let life0 = g.players[0].life;
        play(&mut g, Action::CastWith(tech, elf), &[]);
        assert_eq!(g.players[0].life, life0, "sneak costs no life");
        assert_eq!(g.obj(elf).zone, Zone::Hand, "the attacker returned");
        assert_eq!(g.obj(tech).zone, Zone::Graveyard);
        assert_eq!(untapped_lands(&g, 0), lands - 2, "paid {{1}}{{B}}");
        // -tech +elf +tutored card
        assert_eq!(hands(&g)[0], h + 1);
    }
}

#[test]
fn new_generations_technique_sneaks_two_basics_tapped() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let elf = ready(&mut g, 0, "Llanowar Elves");
        let tech = hand(&mut g, 0, "New Generation's Technique");
        attack_to_blockers(&mut g, elf, 1, 5);
        let lands = g.permanents(0).filter(|&x| g.types_of(x).land).count();
        play(&mut g, Action::CastWith(tech, elf), &[]);
        assert_eq!(g.obj(elf).zone, Zone::Hand);
        assert_eq!(
            g.permanents(0).filter(|&x| g.types_of(x).land).count(),
            lands + 2,
            "{seats} seats"
        );
    }
}

#[test]
fn sneak_needs_an_unblocked_attacker_and_your_turn() {
    let mut g = game(4);
    let elf = ready(&mut g, 1, "Llanowar Elves");
    let tech = hand(&mut g, 0, "Splinter's Technique");
    let mine = ready(&mut g, 0, "Llanowar Elves");
    attack_to_blockers(&mut g, mine, 2, 5);
    assert!(
        !can(&g, Action::CastWith(tech, elf)),
        "not another player's creature"
    );
    assert!(can(&g, Action::CastWith(tech, mine)));
}
