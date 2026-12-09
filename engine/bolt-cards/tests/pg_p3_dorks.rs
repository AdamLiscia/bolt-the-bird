//! Part 3, family "Mana dorks" (lane PB): each dork's mana as the payer sees it (`mana_sources`), a
//! spell paid with it, and its other abilities. Scripts in src/scripts/pg_p3_dorks.rs.
#![allow(dead_code, unused_imports, clippy::needless_range_loop)]

// Parked (reasons in the part-3 report): Vedalken Engineer, Nardole, Alena, Zhur-Taa Druid, Orochi
// Merge-Keeper, Toxicrene, Nexos, Scaled Nurturer, Gilanra, Scuttlemutt, Overgrown Zealot.

mod common;

use bolt_cards::set;
use bolt_core::{
    Action, CommanderOptions, Decision, Game, Keywords, ManaSource, ObjId, Pending, Step, Target, Zone,
};
use common::{act, obj};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

#[test]
fn every_lane_lp_pb_card_is_supported() {
    for &name in bolt_cards::scripts::PG_LP_PB_SCRIPTED {
        assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
    }
}

/// A Commander game on the CMD pool (99 Plains each, 40 life) with `seats` seats, at seat 0's
/// first main phase on turn 3. Every seat has 5 of each basic land.
fn game_lands(seats: usize, lands: bool) -> Game {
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
        if !lands {
            continue;
        }
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..5 {
                put(&mut g, p, land);
            }
        }
    }
    to_main1(&mut g, 3, 0);
    g
}

fn game(seats: usize) -> Game {
    game_lands(seats, true)
}

/// No lands: only the permanents a test puts in make mana.
fn bare(seats: usize) -> Game {
    game_lands(seats, false)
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
fn every_p3_dork_is_supported() {
    for &name in bolt_cards::scripts::PG_P3_DORKS_SCRIPTED {
        assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
    }
}

/// The mana `id` offers the payer: one entry per mana.
fn mana_of(g: &Game, id: ObjId) -> Vec<ManaSource> {
    g.mana_sources(g.obj(id).controller)
        .into_iter()
        .filter(|&(x, _)| x == id)
        .map(|(_, m)| m)
        .collect()
}

fn of(colors: &[usize]) -> ManaSource {
    let mut m = ManaSource::default();
    for &c in colors {
        m.colors[c] = true;
    }
    m
}

const W: usize = 0;
const U: usize = 1;
const B: usize = 2;
const R: usize = 3;
const G: usize = 4;
const C: ManaSource = ManaSource {
    colors: [false; 5],
    colorless: true,
};
const ANY: ManaSource = ManaSource {
    colors: [true; 5],
    colorless: false,
};

#[test]
fn fixed_and_choice_dorks_make_their_mana() {
    let cases: &[(&str, Vec<ManaSource>)] = &[
        ("Iron Myr", vec![of(&[R])]),
        ("Silver Myr", vec![of(&[U])]),
        ("Gold Myr", vec![of(&[W])]),
        ("Llanowar Dead", vec![of(&[B])]),
        ("Wirewood Elf", vec![of(&[G])]),
        ("Goobbue Gardener", vec![of(&[G])]),
        ("Vine Trellis", vec![of(&[G])]),
        ("Noxious Newt", vec![of(&[G])]),
        ("Llanowar Visionary", vec![of(&[G])]),
        ("Greenhouse Propagator", vec![of(&[G])]),
        ("Fyndhorn Elder", vec![of(&[G]); 2]),
        ("Greenweaver Druid", vec![of(&[G]); 2]),
        ("Llanowar Tribe", vec![of(&[G]); 3]),
        ("Canopy Tactician", vec![of(&[G]); 3]),
        ("Elvish Aberration", vec![of(&[G]); 3]),
        ("Hedron Crawler", vec![C]),
        ("Manakin", vec![C]),
        ("Plague Myr", vec![C]),
        ("Urborg Elf", vec![of(&[U, B, G])]),
        ("Maraleaf Pixie", vec![of(&[U, G])]),
        (
            "Nightshade Dryad",
            vec![ManaSource {
                colors: [true; 5],
                colorless: true,
            }],
        ),
        ("Three Tree Rootweaver", vec![ANY]),
        ("Deathbloom Gardener", vec![ANY]),
        ("Leyline Prowler", vec![ANY]),
        ("Oasis Gardener", vec![ANY]),
        ("Poison Dart Frog", vec![ANY]),
        ("Frog Butler", vec![ANY]),
        ("Humble Naturalist", vec![ANY]),
    ];
    for (name, want) in cases {
        let mut g = bare(2);
        let d = ready(&mut g, 0, name);
        assert_eq!(&mana_of(&g, d), want, "{name}");
    }
}

#[test]
fn a_dork_pays_for_a_spell() {
    let mut g = bare(2);
    ready(&mut g, 0, "Iron Myr");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let before = g.players[1].life;
    play(&mut g, Action::Cast(bolt), &[player(1)]);
    assert_eq!(g.players[1].life, before - 3);
    let shock = hand(&mut g, 0, "Shock");
    assert!(
        !g.legal_actions().contains(&Action::Cast(shock)),
        "the Myr is tapped"
    );
}

#[test]
fn keyword_lines_and_infect() {
    let mut g = bare(2);
    for (name, k) in [
        ("Vine Trellis", Keywords::DEFENDER),
        ("Noxious Newt", Keywords::DEATHTOUCH),
        ("Maraleaf Pixie", Keywords::FLYING),
        ("Leyline Prowler", Keywords::LIFELINK),
        ("Poison Dart Frog", Keywords::REACH),
        ("Frog Butler", Keywords::DEATHTOUCH),
    ] {
        let c = put(&mut g, 0, name);
        assert!(g.keywords(c).has(k), "{name}");
    }
    let myr = ready(&mut g, 0, "Plague Myr");
    assert!(g.def_of(myr).infect);
}

#[test]
fn frogs_buy_a_keyword_until_end_of_turn() {
    let mut g = game(2);
    let frog = put(&mut g, 0, "Poison Dart Frog");
    let butler = put(&mut g, 0, "Frog Butler");
    play(&mut g, Action::Activate(frog, 0), &[]);
    play(&mut g, Action::Activate(butler, 0), &[]);
    assert!(g.keywords(frog).has(Keywords::DEATHTOUCH));
    assert!(g.keywords(butler).has(Keywords::REACH));
    let turn = g.turn;
    while g.turn == turn {
        step(&mut g);
    }
    assert!(!g.keywords(frog).has(Keywords::DEATHTOUCH));
    assert!(!g.keywords(butler).has(Keywords::REACH));
}

#[test]
fn canopy_tactician_pumps_other_elves() {
    let mut g = bare(2);
    let t = put(&mut g, 0, "Canopy Tactician");
    let elf = put(&mut g, 0, "Wirewood Elf");
    let theirs = put(&mut g, 1, "Wirewood Elf");
    assert_eq!((g.power(elf), g.toughness(elf)), (2, 3));
    assert_eq!(g.power(t), 3);
    assert_eq!(g.power(theirs), 1);
}

#[test]
fn enters_triggers_draw_and_gain() {
    let mut g = game(2);
    let h = g.players[0].hand.len();
    let v = hand(&mut g, 0, "Llanowar Visionary");
    play(&mut g, Action::Cast(v), &[]);
    assert_eq!(g.players[0].hand.len(), h + 1, "cast it, drew one");
    let life = g.players[0].life;
    let o = hand(&mut g, 0, "Oasis Gardener");
    play(&mut g, Action::Cast(o), &[]);
    assert_eq!(g.players[0].life, life + 2);
    put(&mut g, 0, "Greenhouse Propagator");
    let life = g.players[0].life;
    let bear = hand(&mut g, 0, "Grizzly Bears");
    play(&mut g, Action::Cast(bear), &[]);
    assert_eq!(g.players[0].life, life + 1);
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let _ = theirs;
    settle(&mut g);
    assert_eq!(g.players[0].life, life + 1, "only creatures you control");
}

#[test]
fn elvish_aberration_forestcycles() {
    let mut g = game(2);
    g.add_card(0, cid("Forest"), Zone::Library);
    let a = hand(&mut g, 0, "Elvish Aberration");
    let h = g.players[0].hand.len();
    play(&mut g, Action::Activate(a, 0), &[]);
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), h);
    let last = *g.players[0].hand.last().unwrap();
    assert_eq!(g.def_of(last).name, "Forest");
}

#[test]
fn humble_naturalist_pays_only_for_creature_spells() {
    let mut g = bare(2);
    ready(&mut g, 0, "Humble Naturalist");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    assert!(!g.legal_actions().contains(&Action::Cast(bolt)));
    let elf = hand(&mut g, 0, "Llanowar Elves");
    assert!(g.legal_actions().contains(&Action::Cast(elf)));
}

#[test]
fn explorers_make_the_colors_of_any_opponents_lands_at_four_seats() {
    let mut g = bare(4);
    let s = ready(&mut g, 0, "Sylvok Explorer");
    let q = ready(&mut g, 0, "Quirion Explorer");
    assert!(mana_of(&g, s).is_empty(), "no opponent lands: no mana");
    put(&mut g, 2, "Mountain");
    put(&mut g, 3, "Island");
    put(&mut g, 0, "Plains"); // yours doesn't count
    assert_eq!(mana_of(&g, s), vec![of(&[U, R])]);
    assert_eq!(mana_of(&g, q), vec![of(&[U, R])]);
}

#[test]
fn joiner_adept_gives_your_lands_any_color() {
    let mut g = bare(2);
    put(&mut g, 0, "Joiner Adept");
    let p = put(&mut g, 0, "Plains");
    let theirs = put(&mut g, 1, "Plains");
    assert_eq!(mana_of(&g, p), vec![ANY]);
    assert_eq!(mana_of(&g, theirs), vec![of(&[W])]);
}

// ---- chunk 2 ----

#[test]
fn chunk_two_fixed_mana() {
    let cases: &[(&str, Vec<ManaSource>)] = &[
        ("Skull Prophet", vec![of(&[B, G])]),
        ("Snapping Voidcraw", vec![C; 2]),
        ("Werebear", vec![of(&[G])]),
        ("Wose Pathfinder", vec![ANY]),
        ("Zookeeper Mechan", vec![of(&[R])]),
        ("Draconic Disciple", vec![ANY]),
        ("Atzocan Seer", vec![ANY]),
        ("Rift Sower", vec![ANY]),
        ("Undercellar Myconid", vec![ANY]),
        ("Drumhunter", vec![C]),
        ("Bugenhagen, Wise Elder", vec![ANY]),
        ("Radha, Heir to Keld", vec![of(&[G])]),
        ("Hardbristle Bandit", vec![ANY]),
        ("Whisperer of the Wilds", vec![of(&[G])]),
        ("Raucous Audience", vec![of(&[G])]),
        ("Leafkin Druid", vec![of(&[G])]),
        ("Ilysian Caryatid", vec![ANY]),
    ];
    for (name, want) in cases {
        let mut g = bare(2);
        let d = ready(&mut g, 0, name);
        assert_eq!(&mana_of(&g, d), want, "{name}");
    }
    let mut g = bare(2);
    let v = put(&mut g, 0, "Snapping Voidcraw");
    assert_eq!(g.colors_of(v), [false; 5], "devoid");
}

/// Activates `id`'s ability `n` and returns the mana it added to the pool.
fn tap_for(g: &mut Game, id: ObjId, n: usize) -> Vec<ManaSource> {
    let p = g.obj(id).controller;
    let before = g.players[p].pool.len();
    act(g, Action::Activate(id, n));
    settle(g);
    g.players[p].pool[before..].to_vec()
}

#[test]
fn ferocious_and_four_creature_dorks_make_more() {
    let mut g = bare(2);
    let w = ready(&mut g, 0, "Whisperer of the Wilds");
    let r = ready(&mut g, 0, "Raucous Audience");
    put(&mut g, 0, "Serra Angel"); // power 4
    assert_eq!(mana_of(&g, w), vec![of(&[G]); 2]);
    assert_eq!(mana_of(&g, r), vec![of(&[G]); 2]);
    let mut g = bare(2);
    let l = ready(&mut g, 0, "Leafkin Druid");
    assert!(
        !g.legal_actions().contains(&Action::Activate(l, 0)),
        "three creatures or fewer"
    );
    for _ in 0..3 {
        put(&mut g, 0, "Grizzly Bears");
    }
    assert_eq!(tap_for(&mut g, l, 0), vec![of(&[G]); 2]);
}

#[test]
fn ilysian_caryatid_two_of_one_color_with_a_big_creature() {
    let mut g = bare(2);
    let c = ready(&mut g, 0, "Ilysian Caryatid");
    assert!(!g.legal_actions().contains(&Action::Activate(c, 3)));
    put(&mut g, 0, "Serra Angel");
    assert_eq!(tap_for(&mut g, c, 3), vec![of(&[R]); 2], "ability 3 is red");
}

#[test]
fn transdimensional_bovine_two_of_one_color() {
    let mut g = bare(2);
    let b = ready(&mut g, 0, "Transdimensional Bovine");
    assert!(g.keywords(b).has(Keywords::FLYING));
    assert_eq!(tap_for(&mut g, b, 1), vec![of(&[U]); 2]);
}

#[test]
fn counted_dorks() {
    let mut g = bare(2);
    let ch = ready(&mut g, 0, "Wirewood Channeler");
    put(&mut g, 0, "Elvish Archdruid");
    put(&mut g, 1, "Elvish Archdruid"); // on the battlefield: anyone's
    assert_eq!(tap_for(&mut g, ch, 2), vec![of(&[B]); 3]);
    let h = ready(&mut g, 0, "Harabaz Druid");
    put(&mut g, 0, "Zulaport Cutthroat");
    put(&mut g, 1, "Zulaport Cutthroat"); // yours only
    assert_eq!(
        tap_for(&mut g, h, 4),
        vec![of(&[G]); 2],
        "itself and one more Ally"
    );
    let m = ready(&mut g, 0, "Mona Lisa, Science Geek");
    assert_eq!(tap_for(&mut g, m, 0), vec![of(&[W])]);
    let k = ready(&mut g, 0, "Karametra's Acolyte");
    // Devotion to green: Channeler, Harabaz, Mona Lisa, Acolyte, Archdruid ({G}{G}).
    assert_eq!(tap_for(&mut g, k, 0).len(), 1 + 1 + 1 + 1 + 2);
}

#[test]
fn apprentice_wizard_turns_blue_into_three_colorless() {
    let mut g = bare(2);
    let w = ready(&mut g, 0, "Apprentice Wizard");
    assert!(
        !g.legal_actions().contains(&Action::Activate(w, 0)),
        "needs {{U}}"
    );
    put(&mut g, 0, "Island");
    let got = tap_for(&mut g, w, 0);
    assert_eq!(got.iter().filter(|&&m| m == C).count(), 3);
}

#[test]
fn skull_prophet_mills_two_and_werebear_has_threshold() {
    let mut g = game(2);
    let sp = ready(&mut g, 0, "Skull Prophet");
    let gy = g.players[0].graveyard.len();
    play(&mut g, Action::Activate(sp, 0), &[]);
    assert_eq!(g.players[0].graveyard.len(), gy + 2);
    let wb = put(&mut g, 0, "Werebear");
    assert_eq!(g.power(wb), 1);
    for _ in 0..7 {
        g.add_card(0, cid("Plains"), Zone::Graveyard);
    }
    assert_eq!((g.power(wb), g.toughness(wb)), (4, 4));
}

#[test]
fn voidcraw_draws_with_colorless_mana() {
    let mut g = game(2);
    let v = ready(&mut g, 0, "Snapping Voidcraw");
    assert!(
        !g.legal_actions().contains(&Action::Activate(v, 0)),
        "{{C}} from Plains etc.? no"
    );
    put(&mut g, 0, "Sol Ring");
    let h = g.players[0].hand.len();
    play(&mut g, Action::Activate(v, 0), &[]);
    assert_eq!(g.players[0].hand.len(), h + 1);
}

#[test]
fn pump_abilities() {
    let mut g = game(2);
    let w = ready(&mut g, 0, "Wose Pathfinder");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(w, 0));
    assert!(
        !g.legal_actions().contains(&Action::Target(obj(w))),
        "another creature"
    );
    act(&mut g, Action::Target(obj(bear)));
    settle(&mut g);
    assert_eq!(g.power(bear), 5);
    assert!(g.keywords(bear).has(Keywords::TRAMPLE));
    let z = put(&mut g, 0, "Zookeeper Mechan");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(z, 0));
    assert!(
        !g.legal_actions().contains(&Action::Target(obj(theirs))),
        "you control"
    );
    act(&mut g, Action::Target(obj(bear)));
    settle(&mut g);
    assert_eq!(g.power(bear), 9);
}

#[test]
fn disciple_makes_a_dragon_and_seer_returns_a_dinosaur() {
    let mut g = game(2);
    let d = ready(&mut g, 0, "Draconic Disciple");
    put(&mut g, 0, "Sol Ring");
    put(&mut g, 0, "Sol Ring");
    play(&mut g, Action::Activate(d, 0), &[]);
    assert_eq!(g.obj(d).zone, Zone::Graveyard);
    let dragon = g
        .creatures(0)
        .find(|&c| g.def_of(c).name == "Dragon")
        .expect("a Dragon");
    assert_eq!((g.power(dragon), g.colors_of(dragon)[R]), (5, true));
    let dino = g.add_card(0, cid("Armasaur Guide"), Zone::Graveyard);
    let bear = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
    let seer = put(&mut g, 0, "Atzocan Seer");
    act(&mut g, Action::Activate(seer, 0));
    assert!(!g.legal_actions().contains(&Action::Target(obj(bear))));
    act(&mut g, Action::Target(obj(dino)));
    settle(&mut g);
    assert_eq!(g.obj(dino).zone, Zone::Hand);
    assert_eq!(g.obj(seer).zone, Zone::Graveyard);
}

#[test]
fn rift_sower_suspends_and_myconid_makes_saprolings() {
    let mut g = game(2);
    let rs = hand(&mut g, 0, "Rift Sower");
    play(&mut g, Action::Activate(rs, 0), &[]);
    assert_eq!((g.obj(rs).zone, g.obj(rs).time_counters), (Zone::Exile, 2));
    let m = hand(&mut g, 0, "Undercellar Myconid");
    play(&mut g, Action::Cast(m), &[]);
    assert_eq!(named(&g, 0, "Saproling"), 1);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    play(&mut g, Action::Cast(bolt), &[obj(m)]);
    assert_eq!(named(&g, 0, "Saproling"), 2, "and when it dies");
}

#[test]
fn drumhunter_and_bugenhagen_check_power_on_trigger() {
    let mut g = game(2);
    put(&mut g, 0, "Drumhunter");
    put(&mut g, 0, "Bugenhagen, Wise Elder");
    let lib = |g: &Game| g.players[0].library.len();
    let h = lib(&g);
    let mut asked = 0;
    while g.step != Step::End || !g.items.is_empty() || !g.triggered.is_empty() {
        step(&mut g);
    }
    assert_eq!(lib(&g), h, "no big creature: no trigger");
    put(&mut g, 0, "Avacyn, Angel of Hope"); // 8/8
    to_main1(&mut g, 5, 0);
    assert_eq!(lib(&g), h - 2, "Bugenhagen's upkeep draw and the draw step");
    while g.active == 0 {
        if let (Pending::Decide(0), Some(Decision::May)) = (&g.pending, &g.decision) {
            asked += 1;
            act(&mut g, Action::Yes);
        } else {
            step(&mut g);
        }
    }
    assert_eq!(asked, 1, "Drumhunter: you may draw");
    assert_eq!(lib(&g), h - 3);
}

#[test]
fn radha_may_add_red_on_attack() {
    let mut g = bare(2);
    let r = ready(&mut g, 0, "Radha, Heir to Keld");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Attack(r));
    act(&mut g, Action::FinishAttacks);
    while !matches!(g.pending, Pending::Decide(0)) {
        step(&mut g);
    }
    act(&mut g, Action::Yes);
    assert_eq!(g.players[0].pool, vec![of(&[R]); 2]);
}

#[test]
fn hardbristle_bandit_untaps_once_a_turn_when_you_commit_a_crime() {
    let mut g = game(2);
    let b = ready(&mut g, 0, "Hardbristle Bandit");
    g.objects[b.0 as usize].tapped = true;
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    play(&mut g, Action::Cast(bolt), &[player(1)]);
    assert!(!g.obj(b).tapped);
    g.objects[b.0 as usize].tapped = true;
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    play(&mut g, Action::Cast(bolt), &[player(1)]);
    assert!(g.obj(b).tapped, "only once each turn");
}

// ---- chunk 3: restricted mana ----

/// Whether seat 0 can cast `name` now, its hand given that card.
fn castable(g: &mut Game, name: &str) -> bool {
    let c = hand(g, 0, name);
    g.legal_actions().contains(&Action::Cast(c))
}

#[test]
fn artifact_only_mana() {
    for dork in ["Hargilde, Kindly Runechanter", "Oaken Siren", "Hydraulic Helper"] {
        let mut g = bare(2);
        ready(&mut g, 0, dork);
        if dork.starts_with("Hargilde") {
            assert!(castable(&mut g, "Swiftfoot Boots"), "{dork}: {{2}} artifact");
            put(&mut g, 0, "Forest");
            assert!(!castable(&mut g, "Grizzly Bears"), "{dork}: not the Bears' {{1}}");
        } else {
            assert!(castable(&mut g, "Sol Ring"), "{dork}");
            assert!(!castable(&mut g, "Brainstorm"), "{dork}");
        }
    }
}

#[test]
fn artifact_mana_pays_an_artifacts_ability() {
    for dork in ["Hargilde, Kindly Runechanter", "Oaken Siren", "Hydraulic Helper"] {
        let mut g = bare(2);
        ready(&mut g, 0, dork);
        put(&mut g, 0, "Grizzly Bears");
        let boots = put(&mut g, 0, "Swiftfoot Boots");
        let equip = g
            .legal_actions()
            .into_iter()
            .any(|a| matches!(a, Action::Activate(x, _) if x == boots));
        assert!(equip, "{dork}: Equip {{1}}");
    }
}

#[test]
fn subtype_only_mana() {
    for dork in ["Smokebraider", "Flamebraider"] {
        let mut g = bare(2);
        ready(&mut g, 0, dork);
        assert!(castable(&mut g, "Fleeting Effigy"), "{dork}");
        assert!(!castable(&mut g, "Lightning Bolt"), "{dork}");
    }
    let mut g = bare(2);
    ready(&mut g, 0, "Ixalli's Lorekeeper");
    for _ in 0..4 {
        put(&mut g, 0, "Plains");
    }
    assert!(castable(&mut g, "Armasaur Guide"), "a Dinosaur");
    assert!(!castable(&mut g, "Serra Angel"));
}

#[test]
fn chandras_embercat_elementals_and_chandras() {
    let mut g = bare(2);
    ready(&mut g, 0, "Chandra's Embercat");
    assert!(castable(&mut g, "Fleeting Effigy"));
    assert!(!castable(&mut g, "Lightning Bolt"));
    put(&mut g, 0, "Mountain");
    // {1}{R}: one Mountain and the Embercat's red can't pay it (that mana is for Elementals and
    // Chandras only); Lightning Strike is scripted since lane PD's burn (21da94a7).
    assert!(
        !castable(&mut g, "Lightning Strike"),
        "the Embercat's mana can't pay for Lightning Strike"
    );
    put(&mut g, 0, "Mountain");
    assert!(castable(&mut g, "Chandra, Dressed to Kill"));
    assert!(
        castable(&mut g, "Lightning Strike"),
        "{{1}}{{R}} from the Mountains only"
    );
}

#[test]
fn quirion_elves_add_green_or_the_chosen_color() {
    let mut g = game(2);
    let q = hand(&mut g, 0, "Quirion Elves");
    act(&mut g, Action::Cast(q));
    let asked = settle_with(&mut g, |g, _| {
        g.legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::Mode(1)))
    });
    assert_eq!(asked, vec![0]);
    g.objects[q.0 as usize].since_turn = 0;
    assert_eq!(mana_of(&g, q), vec![of(&[U, G])]);
}

// ---- S-batch ----

#[test]
fn deathbloom_ritualist_counts_creature_cards_in_your_graveyard() {
    let mut g = bare(2);
    let d = ready(&mut g, 0, "Deathbloom Ritualist");
    for _ in 0..3 {
        g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
    }
    g.add_card(0, cid("Lightning Bolt"), Zone::Graveyard);
    g.add_card(1, cid("Grizzly Bears"), Zone::Graveyard);
    assert_eq!(tap_for(&mut g, d, 1), vec![of(&[U]); 3]);
}

#[test]
fn defender_dorks_count_your_defenders() {
    let mut g = bare(2);
    let b = ready(&mut g, 0, "Overgrown Battlement");
    let a = ready(&mut g, 0, "Axebane Guardian");
    put(&mut g, 0, "Vine Trellis");
    put(&mut g, 1, "Vine Trellis");
    put(&mut g, 0, "Grizzly Bears");
    assert_eq!(tap_for(&mut g, b, 0), vec![of(&[G]); 3]);
    assert_eq!(tap_for(&mut g, a, 0), vec![ANY; 3]);
}

#[test]
fn kydele_counts_cards_drawn_this_turn() {
    let mut g = game(2);
    let k = ready(&mut g, 0, "Kydele, Chosen of Kruphix");
    let bs = hand(&mut g, 0, "Brainstorm");
    play(&mut g, Action::Cast(bs), &[]);
    let n = g.draws_this_turn[0] as usize;
    assert_eq!(n, 4, "the draw step and Brainstorm's three");
    assert_eq!(tap_for(&mut g, k, 0), vec![C; n]);
}

#[test]
fn spider_manifestation_untaps_for_big_spells() {
    let mut g = game(2);
    let s = ready(&mut g, 0, "Spider Manifestation");
    g.objects[s.0 as usize].tapped = true;
    let bears = hand(&mut g, 0, "Grizzly Bears");
    play(&mut g, Action::Cast(bears), &[]);
    assert!(g.obj(s).tapped, "mana value 2");
    let angel = hand(&mut g, 0, "Serra Angel");
    play(&mut g, Action::Cast(angel), &[]);
    assert!(!g.obj(s).tapped, "mana value 5");
}

#[test]
fn lullmages_familiar_gains_on_kicked_spells() {
    let mut g = game(2);
    put(&mut g, 0, "Lullmage's Familiar");
    let life = g.players[0].life;
    let b = hand(&mut g, 0, "Burst Lightning");
    play(&mut g, Action::Cast(b), &[player(1)]);
    assert_eq!(g.players[0].life, life);
    let b = hand(&mut g, 0, "Burst Lightning");
    play(&mut g, Action::CastKicked(b), &[player(1)]);
    assert_eq!(g.players[0].life, life + 2);
}

#[test]
fn drover_and_deathcap_conditions() {
    let mut g = bare(2);
    let d = put(&mut g, 0, "Drover of the Mighty");
    assert_eq!(g.power(d), 1);
    put(&mut g, 1, "Armasaur Guide");
    assert_eq!(g.power(d), 1, "an opponent's Dinosaur");
    put(&mut g, 0, "Armasaur Guide");
    assert_eq!((g.power(d), g.toughness(d)), (3, 3));
    let c = put(&mut g, 0, "Deathcap Cultivator");
    for card in ["Grizzly Bears", "Forest", "Lightning Bolt"] {
        g.add_card(0, cid(card), Zone::Graveyard);
    }
    assert!(!g.keywords(c).has(Keywords::DEATHTOUCH), "three card types");
    g.add_card(0, cid("Sol Ring"), Zone::Graveyard);
    assert!(g.keywords(c).has(Keywords::DEATHTOUCH));
}

#[test]
fn granted_mana_abilities() {
    let mut g = bare(2);
    put(&mut g, 0, "Citanul Hierophants");
    let mine = ready(&mut g, 0, "Grizzly Bears");
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    assert_eq!(mana_of(&g, mine), vec![of(&[G])]);
    assert!(mana_of(&g, theirs).is_empty());
    let mut g = bare(2);
    let mw = ready(&mut g, 0, "Manaweft Sliver");
    let their_mw = ready(&mut g, 1, "Manaweft Sliver");
    assert_eq!(mana_of(&g, mw), vec![ANY]);
    assert_eq!(mana_of(&g, their_mw), vec![ANY], "their own Manaweft");
    let bears = ready(&mut g, 0, "Grizzly Bears");
    assert!(mana_of(&g, bears).is_empty(), "not a Sliver");
    let mut g = bare(2);
    put(&mut g, 0, "Gemhide Sliver");
    let theirs = ready(&mut g, 1, "Gemhide Sliver");
    assert_eq!(mana_of(&g, theirs), vec![ANY], "all Slivers, anyone's");
}

#[test]
fn great_divide_guide_lands_and_allies() {
    let mut g = bare(2);
    put(&mut g, 0, "Great Divide Guide");
    let plains = put(&mut g, 0, "Plains");
    let ally = ready(&mut g, 0, "Zulaport Cutthroat");
    let theirs = put(&mut g, 1, "Plains");
    assert_eq!(mana_of(&g, plains), vec![ANY]);
    assert_eq!(mana_of(&g, ally), vec![ANY]);
    assert_eq!(mana_of(&g, theirs), vec![of(&[W])]);
}
