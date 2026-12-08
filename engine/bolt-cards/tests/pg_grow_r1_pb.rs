//! pool-grow round 1, pb half. Scripts in src/scripts/pg_grow_r1_pb.rs.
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

fn through_end(g: &mut Game) {
    while g.step != Step::Cleanup {
        step(g);
    }
}

/// Puts a new `name` card on top of seat `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Library);
    let lib = &mut g.players[p].library;
    lib.retain(|&x| x != c);
    lib.push(c);
    c
}

fn attach(g: &mut Game, gear: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[gear.0 as usize].attached_to = Some((to, zcc));
}

/// Seat 0 attacks seat `q` with `attacker` (no blocks), through combat damage, answering every
/// choice with `answer` (None: the first legal one).
fn attack(g: &mut Game, attacker: ObjId, q: usize, mut answer: impl FnMut(&Game) -> Option<Action>) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    if g.multi_combat {
        act(g, Action::AttackPlayer(attacker, q));
    } else {
        act(g, Action::Attack(attacker));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        match g.pending {
            Pending::Decide(_) | Pending::ChooseTarget(_) => {
                let a = answer(g).unwrap_or_else(|| g.legal_actions()[0]);
                act(g, a);
            }
            _ => step(g),
        }
    }
}

const GROWN: &[&str] = &["Snow-Covered Mountain", "Snow-Covered Swamp"];

#[test]
fn every_grown_pb_card_is_supported_and_numbered_after_the_base() {
    let set = set("CMD").unwrap();
    for &name in bolt_cards::scripts::PG_GROW_R1_PB_SCRIPTED.iter().chain(GROWN) {
        let c = cid(name);
        assert!(c >= 4108, "{name} is grown: {c}");
        assert!(set.supported[c], "{name}");
    }
}

#[test]
fn snow_covered_basics_tap_for_their_color() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let m = put(&mut g, 0, "Snow-Covered Mountain");
        assert!(
            g.types_of(m).land && g.types_of(m).basic && g.types_of(m).snow,
            "{seats} seats"
        );
        assert!(g.def_of(m).mana.is_some());
    }
}

#[test]
fn pawpatch_formation_three_modes() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let angel = put(&mut g, 1, "Serra Angel");
        let bears = put(&mut g, 1, "Grizzly Bears");
        let paw = hand(&mut g, 0, "Pawpatch Formation");
        act(&mut g, Action::CastModal(paw, 0));
        assert!(
            !g.legal_actions().contains(&Action::Target(Target::Object(bears))),
            "{seats} seats: only a creature with flying"
        );
        act(&mut g, Action::Target(Target::Object(angel)));
        settle(&mut g);
        assert_eq!(g.obj(angel).zone, Zone::Graveyard);
        let paw = hand(&mut g, 0, "Pawpatch Formation");
        let before = g.players[0].hand.len();
        play(&mut g, Action::CastModal(paw, 2), &[]);
        assert_eq!(g.players[0].hand.len(), before, "cast one, drew one");
        assert_eq!(named(&g, 0, "Food"), 1);
    }
}

#[test]
fn pongify_gives_its_controller_an_ape() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let q = seats - 1;
        let bears = put(&mut g, q, "Grizzly Bears");
        let pong = hand(&mut g, 0, "Pongify");
        play(&mut g, Action::Cast(pong), &[Target::Object(bears)]);
        assert_eq!(g.obj(bears).zone, Zone::Graveyard, "{seats} seats");
        let ape = find(&g, q, "Ape");
        assert_eq!((g.power(ape), g.toughness(ape)), (3, 3));
        assert_eq!(named(&g, 0, "Ape"), 0);
    }
}

#[test]
fn quietus_spike_halves_the_damaged_players_life_rounded_up() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let elf = ready(&mut g, 0, "Llanowar Elves");
        let spike = put(&mut g, 0, "Quietus Spike");
        attach(&mut g, spike, elf);
        assert!(g.keywords(elf).has(Keywords::DEATHTOUCH));
        let q = 1;
        attack(&mut g, elf, q, |_| None);
        // 40 - 1 = 39, then half of 39 rounded up (20).
        assert_eq!(g.players[q].life, 19, "{seats} seats");
        assert_eq!(g.players[0].life, 40);
        if seats == 4 {
            assert_eq!(
                (g.players[2].life, g.players[3].life),
                (40, 40),
                "only that player"
            );
        }
    }
}

#[test]
fn sword_of_fire_and_ice_protection_damage_and_draw() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let elf = ready(&mut g, 0, "Llanowar Elves");
        let sword = put(&mut g, 0, "Sword of Fire and Ice");
        attach(&mut g, sword, elf);
        assert_eq!(g.power(elf), 3);
        let bolt = hand(&mut g, 1, "Lightning Bolt");
        let _ = bolt;
        let bears = put(&mut g, 1, "Grizzly Bears");
        let hand0 = g.players[0].hand.len();
        attack(&mut g, elf, 1, |g| {
            g.legal_actions()
                .contains(&Action::Target(Target::Object(bears)))
                .then_some(Action::Target(Target::Object(bears)))
        });
        assert_eq!(g.players[1].life, 37, "{seats} seats: 3 combat damage");
        assert_eq!(g.obj(bears).zone, Zone::Graveyard, "2 damage to the Bears");
        assert_eq!(g.players[0].hand.len(), hand0 + 1, "and a card");
    }
    // Protection from red: a red spell can't target it.
    let mut g = game(2);
    let elf = ready(&mut g, 0, "Llanowar Elves");
    let sword = put(&mut g, 0, "Sword of Fire and Ice");
    attach(&mut g, sword, elf);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    assert!(!g.legal_actions().contains(&Action::Target(Target::Object(elf))));
}

#[test]
fn razorkin_needlehead_pings_drawing_opponents_and_strikes_first_on_your_turn() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let r = ready(&mut g, 0, "Razorkin Needlehead");
        assert!(
            g.keywords(r).has(Keywords::FIRST_STRIKE),
            "{seats} seats: your turn"
        );
        through_end(&mut g);
        to_main1(&mut g, 4, 1);
        assert_eq!(g.players[1].life, 39, "{seats} seats: seat 1 drew for its turn");
        assert!(!g.keywords(r).has(Keywords::FIRST_STRIKE), "not their turn");
        assert_eq!(g.players[0].life, 40);
    }
}

#[test]
fn retreat_to_kazandu_landfall_modes() {
    for seats in [2, 4] {
        for (mode, life, counters) in [(0u8, 40, 1), (1, 42, 0)] {
            let mut g = game(seats);
            put(&mut g, 0, "Retreat to Kazandu");
            let elf = put(&mut g, 0, "Llanowar Elves");
            let land = hand(&mut g, 0, "Forest");
            act(&mut g, Action::PlayLand(land));
            settle_with(&mut g, |g, _| match g.decision {
                Some(Decision::ChooseMode) => Some(Action::Mode(mode)),
                _ => g
                    .legal_actions()
                    .contains(&Action::Target(Target::Object(elf)))
                    .then_some(Action::Target(Target::Object(elf))),
            });
            assert_eq!(g.players[0].life, life, "{seats} seats, mode {mode}");
            assert_eq!(g.obj(elf).counters, counters);
        }
    }
}

#[test]
fn rograkh_costs_nothing() {
    for seats in [2, 4] {
        let mut g = game(seats);
        tap_lands(&mut g, 0, &[]);
        let r = hand(&mut g, 0, "Rograkh, Son of Rohgahh");
        play(&mut g, Action::Cast(r), &[]);
        assert_eq!(g.obj(r).zone, Zone::Battlefield, "{seats} seats");
        let k = g.keywords(r);
        assert!(k.has(Keywords::FIRST_STRIKE) && k.has(Keywords::MENACE) && k.has(Keywords::TRAMPLE));
    }
}

#[test]
fn sarevok_drains_the_player_whose_end_step_it_is_unless_a_permanent_left() {
    for seats in [2, 4] {
        for leave in [false, true] {
            let mut g = game(seats);
            let s = put(&mut g, 0, "Sarevok, Deathbringer");
            let x = g.power(s);
            if leave {
                let elf = put(&mut g, 1, "Llanowar Elves");
                let bolt = hand(&mut g, 0, "Lightning Bolt");
                play(&mut g, Action::Cast(bolt), &[Target::Object(elf)]);
            }
            through_end(&mut g);
            let want = if leave { 40 } else { 40 - x };
            assert_eq!(
                g.players[0].life, want,
                "{seats} seats, a permanent left: {leave}"
            );
            // The next player's end step: that player loses it.
            to_main1(&mut g, 4, 1);
            through_end(&mut g);
            assert_eq!(g.players[1].life, 40 - x, "{seats} seats: seat 1's end step");
        }
    }
}

#[test]
fn sazhs_chocobo_grows_on_landfall() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let c = put(&mut g, 0, "Sazh's Chocobo");
        let land = hand(&mut g, 0, "Forest");
        act(&mut g, Action::PlayLand(land));
        settle(&mut g);
        assert_eq!(g.obj(c).counters, 1, "{seats} seats");
    }
}

#[test]
fn squirrel_sanctuary_makes_a_squirrel_and_returns_for_one() {
    for seats in [2, 4] {
        for pay in [true, false] {
            let mut g = game(seats);
            let sanc = hand(&mut g, 0, "Squirrel Sanctuary");
            play(&mut g, Action::Cast(sanc), &[]);
            assert_eq!(named(&g, 0, "Squirrel"), 1, "{seats} seats");
            let elf = put(&mut g, 0, "Llanowar Elves");
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            act(&mut g, Action::Cast(bolt));
            act(&mut g, Action::Target(Target::Object(elf)));
            settle_with(&mut g, |g, _| {
                matches!(g.decision, Some(Decision::May) | Some(Decision::MayPay { .. })).then_some(if pay {
                    Action::Yes
                } else {
                    Action::No
                })
            });
            let want = if pay { Zone::Hand } else { Zone::Battlefield };
            assert_eq!(g.obj(sanc).zone, want, "{seats} seats, pay {pay}");
        }
    }
}

#[test]
fn stormfist_crusader_each_player_draws_and_loses_one() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Stormfist Crusader");
        through_end(&mut g);
        let n = g.n_players();
        let before = hands(&g);
        // Seat 0's next turn: its upkeep.
        let mut g2 = g.clone();
        g2.start_turn(5, 0);
        while g2.step != Step::Draw {
            step(&mut g2);
        }
        let after = hands(&g2);
        for q in 0..n {
            // Seat 0 also drew for its draw step.
            let drew = if q == 0 { 2 } else { 1 };
            assert_eq!(after[q], before[q] + drew, "{seats} seats: seat {q} drew");
            assert_eq!(g2.players[q].life, 39, "seat {q} lost 1");
        }
    }
}

#[test]
fn sunblast_angel_destroys_tapped_creatures_only() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let tapped = put(&mut g, 1, "Grizzly Bears");
        g.objects[tapped.0 as usize].tapped = true;
        let untapped = put(&mut g, 1, "Llanowar Elves");
        let angel = hand(&mut g, 0, "Sunblast Angel");
        play(&mut g, Action::Cast(angel), &[]);
        assert_eq!(g.obj(tapped).zone, Zone::Graveyard, "{seats} seats");
        assert_eq!(g.obj(untapped).zone, Zone::Battlefield);
        assert_eq!(g.obj(angel).zone, Zone::Battlefield, "untapped itself");
    }
}

#[test]
fn thalias_lancers_finds_a_legendary_card() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let krenko = g.add_card(0, cid("Krenko, Mob Boss"), Zone::Library);
        let lancers = hand(&mut g, 0, "Thalia's Lancers");
        act(&mut g, Action::Cast(lancers));
        let mut offered = vec![];
        settle_with(&mut g, |g, _| match g.decision {
            Some(Decision::Search { .. }) => {
                offered = g.legal_actions();
                Some(Action::Pick(krenko))
            }
            Some(Decision::May) => Some(Action::Yes),
            _ => None,
        });
        assert!(offered.contains(&Action::Pick(krenko)), "{seats} seats");
        assert!(
            !offered
                .iter()
                .any(|a| matches!(a, Action::Pick(c) if g.def_of(*c).name == "Plains")),
            "only legendary cards"
        );
        assert_eq!(g.obj(krenko).zone, Zone::Hand);
    }
}

#[test]
fn thrasios_puts_a_land_in_tapped_else_draws() {
    for seats in [2, 4] {
        for land in [true, false] {
            let mut g = game(seats);
            let t = ready(&mut g, 0, "Thrasios, Triton Hero");
            let top = on_top(&mut g, 0, if land { "Forest" } else { "Grizzly Bears" });
            act(&mut g, Action::Activate(t, 0));
            settle_with(&mut g, |g, _| match g.decision {
                Some(Decision::Scry { .. }) => Some(Action::No), // keep it on top (Yes: bottom)
                _ => None,
            });
            if land {
                assert_eq!(g.obj(top).zone, Zone::Battlefield, "{seats} seats");
                assert!(g.obj(top).tapped);
            } else {
                assert_eq!(g.obj(top).zone, Zone::Hand, "{seats} seats: drawn");
            }
        }
    }
}

#[test]
fn valley_mightcaller_grows_for_each_kin() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let v = put(&mut g, 0, "Valley Mightcaller");
        let sanc = hand(&mut g, 0, "Squirrel Sanctuary");
        play(&mut g, Action::Cast(sanc), &[]); // a Squirrel token enters
        assert_eq!(g.obj(v).counters, 1, "{seats} seats");
        let elf = hand(&mut g, 0, "Llanowar Elves");
        play(&mut g, Action::Cast(elf), &[]);
        assert_eq!(g.obj(v).counters, 1, "an Elf isn't kin");
    }
}

#[test]
fn ziatora_sacrifices_for_damage_and_treasures() {
    for seats in [2, 4] {
        for sac in [true, false] {
            let mut g = game(seats);
            put(&mut g, 0, "Ziatora, the Incinerator");
            let fodder = put(&mut g, 0, "Craterhoof Behemoth");
            let p = g.power(fodder);
            settle_with(&mut g, |_, _| None);
            while g.step != Step::Cleanup {
                match g.pending {
                    Pending::Decide(_) | Pending::ChooseTarget(_) => {
                        let a = if matches!(g.decision, Some(Decision::SacrificeAnother { .. })) {
                            if sac {
                                Action::Pick(fodder)
                            } else {
                                Action::No
                            }
                        } else if g.legal_actions().contains(&Action::Target(player(1))) {
                            Action::Target(player(1))
                        } else {
                            g.legal_actions()[0]
                        };
                        act(&mut g, a);
                    }
                    _ => step(&mut g),
                }
            }
            if sac {
                assert_eq!(g.players[1].life, 40 - p, "{seats} seats");
                assert_eq!(named(&g, 0, "Treasure"), 3);
                assert_eq!(g.obj(fodder).zone, Zone::Graveyard);
            } else {
                assert_eq!(g.players[1].life, 40, "{seats} seats");
                assert_eq!(named(&g, 0, "Treasure"), 0);
            }
        }
    }
}

#[test]
fn winter_draws_two_each_and_delirium_shrinks_opponents_hands() {
    for seats in [2, 4] {
        for delirium in [true, false] {
            let mut g = game(seats);
            let w = put(&mut g, 0, "Winter, Misanthropic Guide");
            assert!(g.def_of(w).ward.is_some(), "{seats} seats: ward");
            let kinds: &[&str] = if delirium {
                &["Forest", "Grizzly Bears", "Lightning Bolt", "Ponder"]
            } else {
                &["Forest", "Grizzly Bears", "Lightning Bolt"]
            };
            for &k in kinds {
                g.add_card(0, cid(k), Zone::Graveyard);
            }
            // Seat 1's turn: its cleanup discards to its maximum hand size.
            through_end(&mut g);
            to_main1(&mut g, 4, 1);
            for _ in 0..10 {
                hand(&mut g, 1, "Plains");
            }
            through_end(&mut g);
            while g.step == Step::Cleanup || matches!(g.pending, Pending::Decide(_)) {
                step(&mut g);
                if g.active != 1 {
                    break;
                }
            }
            let want = if delirium { 3 } else { 7 };
            assert_eq!(
                g.players[1].hand.len(),
                want,
                "{seats} seats, delirium {delirium}"
            );
            if delirium {
                // Seat 0's upkeep: each player draws two.
                let mut g2 = game(seats);
                put(&mut g2, 0, "Winter, Misanthropic Guide");
                let before = hands(&g2);
                g2.start_turn(5, 0);
                while g2.step != Step::Draw {
                    step(&mut g2);
                }
                let after = hands(&g2);
                for q in 1..g2.n_players() {
                    assert_eq!(after[q], before[q] + 2, "{seats} seats: seat {q} drew two");
                }
                assert_eq!(after[0], before[0] + 3, "two, and the draw step's card");
            }
        }
    }
}

#[test]
fn winter_moon_untaps_one_nonbasic_land_chosen_by_its_player() {
    for seats in [2, 4] {
        for two in [true, false] {
            let mut g = game(seats);
            put(&mut g, seats - 1, "Winter Moon"); // anyone's
            let tower = put(&mut g, 0, "Command Tower");
            let orchard = put(&mut g, 0, "Exotic Orchard");
            g.objects[tower.0 as usize].tapped = true;
            g.objects[orchard.0 as usize].tapped = two;
            let forest = find(&g, 0, "Forest");
            g.objects[forest.0 as usize].tapped = true;
            through_end(&mut g);
            g.start_turn(5, 0);
            if two {
                assert!(
                    matches!(g.decision, Some(Decision::GrowUntapOneNonbasic { .. })),
                    "{seats} seats: {:?} {:?}",
                    g.pending,
                    g.decision
                );
                let legal = g.legal_actions();
                assert_eq!(legal.len(), 2, "one of the two, no passing");
                assert!(legal.contains(&Action::Pick(tower)) && legal.contains(&Action::Pick(orchard)));
                act(&mut g, Action::Pick(orchard));
                assert!(g.obj(tower).tapped && !g.obj(orchard).tapped, "{seats} seats");
                assert_eq!(g.step, Step::Upkeep, "the turn goes on");
            } else {
                assert!(g.decision.is_none(), "{seats} seats: no real choice, no prompt");
                assert!(!g.obj(tower).tapped, "the one untaps");
            }
            assert!(!g.obj(forest).tapped, "basics untap as usual");
        }
    }
}

#[test]
fn winter_moon_off_untaps_everything() {
    let mut g = game(2);
    let tower = put(&mut g, 0, "Command Tower");
    let orchard = put(&mut g, 0, "Exotic Orchard");
    g.objects[tower.0 as usize].tapped = true;
    g.objects[orchard.0 as usize].tapped = true;
    through_end(&mut g);
    g.start_turn(5, 0);
    assert!(g.decision.is_none());
    assert!(!g.obj(tower).tapped && !g.obj(orchard).tapped);
}

#[test]
fn ruthless_technomancer_treasures_then_sacrifices_x_artifacts_to_reanimate() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let tech = hand(&mut g, 0, "Ruthless Technomancer");
        act(&mut g, Action::Cast(tech));
        settle_with(&mut g, |g, _| match g.decision {
            Some(Decision::SacrificeAnother { .. }) => Some(Action::Pick(bears)),
            _ => None,
        });
        assert_eq!(g.obj(bears).zone, Zone::Graveyard, "{seats} seats");
        assert_eq!(named(&g, 0, "Treasure"), 2, "power 2: two Treasures");
        let hoof = g.add_card(0, cid("Craterhoof Behemoth"), Zone::Graveyard);
        let xs: Vec<u8> = g
            .legal_actions()
            .iter()
            .filter_map(|a| match *a {
                Action::ActivateX { id, x, .. } if id == tech => Some(x),
                _ => None,
            })
            .collect();
        assert_eq!(
            xs,
            vec![2],
            "X is 1..artifacts (2), only with a target of power X or less"
        );
        act(
            &mut g,
            Action::ActivateX {
                id: tech,
                n: 0,
                victim: None,
                x: 2,
            },
        );
        assert!(matches!(
            g.decision,
            Some(Decision::GrowSacrificeArtifactsForCost { .. })
        ));
        assert!(g.legal_actions().contains(&Action::No), "may cancel");
        let a = g.legal_actions()[0];
        act(&mut g, a);
        let a = g.legal_actions()[0];
        act(&mut g, a);
        assert_eq!(named(&g, 0, "Treasure"), 0, "both sacrificed");
        assert!(
            !g.legal_actions().contains(&Action::Target(Target::Object(hoof))),
            "power 5 > X"
        );
        play(&mut g, Action::Target(Target::Object(bears)), &[]);
        assert_eq!(g.obj(bears).zone, Zone::Battlefield, "{seats} seats");
        assert_eq!(g.obj(hoof).zone, Zone::Graveyard);
    }
}

fn why(g: &Game) -> String {
    match &g.decision {
        Some(Decision::LpPbAsk { why, .. }) => format!("{why:?}"),
        _ => String::new(),
    }
}

/// Answers a target choice with seat `q` when that's legal.
fn target_seat(g: &Game, q: usize) -> Option<Action> {
    let a = Action::Target(player(q));
    g.legal_actions().contains(&a).then_some(a)
}

#[test]
fn scavengers_talent_food_once_each_turn_mill_on_sacrifice_and_level_three_return() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let talent = put(&mut g, 0, "Scavenger's Talent");
        put(&mut g, 0, "Grizzly Bears");
        put(&mut g, 0, "Llanowar Elves");
        let wrath = hand(&mut g, 0, "Wrath of God");
        play(&mut g, Action::Cast(wrath), &[]);
        assert_eq!(
            named(&g, 0, "Food"),
            1,
            "{seats} seats: two died at once, one Food"
        );
        let bears = put(&mut g, 0, "Grizzly Bears");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        play(&mut g, Action::Cast(bolt), &[Target::Object(bears)]);
        assert_eq!(g.obj(bears).zone, Zone::Graveyard);
        assert_eq!(named(&g, 0, "Food"), 1, "only once each turn");

        // Level 2: sacrificing the Food mills the target player two.
        play(&mut g, Action::Activate(talent, 0), &[]);
        let food = find(&g, 0, "Food");
        let milled = g.players[1].graveyard.len();
        act(&mut g, Action::Activate(food, 0));
        settle_with(&mut g, |g, _| target_seat(g, 1));
        assert_eq!(g.players[1].graveyard.len(), milled + 2, "{seats} seats");

        // Level 3: at the end step, three other nonland permanents for a creature card back.
        play(&mut g, Action::Activate(talent, 1), &[]);
        let stones: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Mind Stone")).collect();
        while why(&g) != "GrowTalentSacrifice" {
            step(&mut g);
        }
        assert_eq!(g.step, Step::End);
        let legal = g.legal_actions();
        assert!(legal.contains(&Action::No), "may decline");
        assert!(!legal.contains(&Action::Pick(talent)), "other permanents only");
        for &s in &stones {
            act(&mut g, Action::Pick(s));
        }
        assert_eq!(
            why(&g),
            "GrowTalentReturn",
            "three creature cards: the player picks"
        );
        assert!(g.legal_actions().contains(&Action::Pick(bears)));
        act(&mut g, Action::Pick(bears));
        assert_eq!(g.obj(bears).zone, Zone::Battlefield, "{seats} seats");
        assert!(g.obj(bears).finality, "with a finality counter");
        assert!(stones.iter().all(|&s| g.obj(s).zone == Zone::Graveyard));
        settle_with(&mut g, |g, _| target_seat(g, 1)); // three mill triggers
        assert_eq!(g.players[1].graveyard.len(), milled + 8, "{seats} seats");
    }
}

#[test]
fn scavengers_talent_level_three_may_decline() {
    let mut g = game(2);
    let talent = put(&mut g, 0, "Scavenger's Talent");
    play(&mut g, Action::Activate(talent, 0), &[]);
    play(&mut g, Action::Activate(talent, 1), &[]);
    let stones: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Mind Stone")).collect();
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
    while why(&g) != "GrowTalentSacrifice" {
        step(&mut g);
    }
    act(&mut g, Action::No);
    assert!(stones.iter().all(|&s| g.obj(s).zone == Zone::Battlefield));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
}

#[test]
fn season_of_gathering_modes_choose_as_it_resolves() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let bears = put(&mut g, 0, "Grizzly Bears");
        put(&mut g, 0, "Colossal Dreadmaw");
        let stone = put(&mut g, seats - 1, "Mind Stone");
        let arena = put(&mut g, seats - 1, "Phyrexian Arena");
        // Mode 6: {P} once and {P}{P} once.
        let season = hand(&mut g, 0, "Season of Gathering");
        act(&mut g, Action::CastModal(season, 6));
        settle_with(&mut g, |g, _| match why(g).as_str() {
            "GrowCounterOnto" => Some(Action::Pick(bears)),
            "GrowArtifactOrEnchantment" => Some(Action::No), // enchantments
            _ => None,
        });
        assert_eq!(g.power(bears), 3, "{seats} seats: the counter");
        let k = g.keywords(bears);
        assert!(k.has(Keywords::VIGILANCE) && k.has(Keywords::TRAMPLE));
        assert_eq!(g.obj(arena).zone, Zone::Graveyard, "enchantments destroyed");
        assert_eq!(g.obj(stone).zone, Zone::Battlefield, "artifacts stay");
        // Mode 11: {P}{P}{P} alone: draw the greatest power (Colossal Dreadmaw's 6).
        let season = hand(&mut g, 0, "Season of Gathering");
        let before = g.players[0].hand.len();
        play(&mut g, Action::CastModal(season, 11), &[]);
        assert_eq!(g.players[0].hand.len(), before - 1 + 6, "{seats} seats");
    }
}

#[test]
fn tifa_melee_and_power_seven_hits_untap_and_add_a_combat() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let tifa = ready(&mut g, 0, "Tifa, Martial Artist");
        let ghalta = ready(&mut g, 0, "Ghalta, Primal Hunger");
        while !matches!(g.pending, Pending::DeclareAttackers(_)) {
            step(&mut g);
        }
        for a in [tifa, ghalta] {
            if g.multi_combat {
                act(&mut g, Action::AttackPlayer(a, 1));
            } else {
                act(&mut g, Action::Attack(a));
            }
        }
        act(&mut g, Action::FinishAttacks);
        settle(&mut g);
        assert_eq!(g.power(tifa), 5, "{seats} seats: melee, one opponent attacked");
        let life = g.players[1].life;
        while g.players[1].life == life {
            step(&mut g);
        }
        settle(&mut g);
        assert!(
            !g.obj(ghalta).tapped && !g.obj(tifa).tapped,
            "{seats} seats: untapped"
        );
        while !matches!(g.pending, Pending::DeclareAttackers(_)) {
            assert_ne!(g.step, Step::Main2, "{seats} seats: an additional combat first");
            step(&mut g);
        }
    }
}

#[test]
fn tifa_needs_power_seven() {
    let mut g = game(2);
    let tifa = ready(&mut g, 0, "Tifa, Martial Artist");
    attack(&mut g, tifa, 1, |_| None);
    assert!(g.obj(tifa).tapped, "power 5: no untap");
    assert_eq!(g.step, Step::Main2);
}

#[test]
fn wedding_ring_copies_for_an_opponent_and_mirrors_their_draws_and_life_gain() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let ring = hand(&mut g, 0, "Wedding Ring");
        act(&mut g, Action::Cast(ring));
        settle_with(&mut g, |g, _| target_seat(g, 1));
        assert_eq!(
            named(&g, 1, "Wedding Ring"),
            1,
            "{seats} seats: a copy for the opponent"
        );
        assert_eq!(named(&g, 0, "Wedding Ring"), 1, "the copy wasn't cast: no more");
        let b1 = put(&mut g, 1, "Grizzly Bears");
        through_end(&mut g);
        let h0 = g.players[0].hand.len();
        g.start_turn(4, 1);
        while g.step != Step::Main1 || !matches!(g.pending, Pending::Priority(_)) || !g.items.is_empty() {
            step(&mut g);
        }
        assert_eq!(
            g.players[0].hand.len(),
            h0 + 1,
            "{seats} seats: seat 1 drew in their turn"
        );
        let life0 = g.players[0].life;
        let stp = hand(&mut g, 1, "Swords to Plowshares");
        play(&mut g, Action::Cast(stp), &[Target::Object(b1)]);
        assert_eq!(g.players[0].life, life0 + 2, "{seats} seats: seat 1 gained 2");
    }
}
