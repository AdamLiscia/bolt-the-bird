//! Part 3 land families (lane PD): check, slow, fast and conditional lands; cycling lands.
//! Scripts in scripts/pg_p3_lands.rs.
//!
//! Cycling family: all 30 scripted.
//!
//! Parked (check family, see phase2/progress_pd.md): Arena of Glory, Rivendell, Barad-dûr,
//! Archway of Innovation, Monumental Henge, Fire Nation Palace, Ba Sing Se, Mines of Moria,
//! Chocobo Camp, Realm of Koh, The Lonely Mountain.
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    if g.types_of(id).planeswalker {
        g.objects[id.0 as usize].loyalty = 5;
    }
    id
}

/// A two-player Commander game at player 0's first main phase on turn 3, player 0 controlling
/// only `mine`.
fn bare(mine: &[&str]) -> Game {
    let plains = vec![cid("Plains"); 99];
    let mut g = Game::new_commander(
        set("CMD").unwrap().defs.clone(),
        [&plains, &plains],
        [cid("Bello, Bard of the Brambles"), cid("Ms. Bumbleflower")],
        7,
        0,
    );
    g.auto_pass = false;
    for n in mine {
        put(&mut g, 0, n);
    }
    g.start_turn(3, 0);
    for _ in 0..100 {
        if g.step == Step::Main1 && g.pending == Pending::Priority(0) {
            break;
        }
        let a = *g.legal_actions().first().unwrap();
        act(&mut g, a);
    }
    g
}

/// Plays `land` from player 0's hand with `mine` on the battlefield: whether it entered tapped.
fn enters_tapped(land: &str, mine: &[&str]) -> bool {
    let mut g = bare(mine);
    let c = g.add_card(0, cid(land), Zone::Hand);
    act(&mut g, Action::PlayLand(c));
    assert_eq!(g.obj(c).zone, Zone::Battlefield, "{land}");
    g.obj(c).tapped
}

fn settle(g: &mut Game) {
    for _ in 0..200 {
        let asking = matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_));
        if g.items.is_empty() && g.triggered.is_empty() && !asking {
            return;
        }
        let a = if asking {
            *g.legal_actions().first().unwrap()
        } else {
            Action::PassPriority
        };
        act(g, a);
    }
    panic!("didn't settle");
}

fn supported(name: &str) {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
}

#[test]
fn every_part3_land_is_supported() {
    for &name in bolt_cards::scripts::PG_P3_LANDS_SCRIPTED {
        supported(name);
    }
}

// ---- check / slow / fast / conditional ----

#[test]
fn slow_lands_need_two_basics_and_have_their_basic_types() {
    for (land, types) in [
        ("Radiant Summit", ["Mountain", "Plains"]),
        ("Sodden Verdure", ["Forest", "Island"]),
        ("Scorched Geyser", ["Island", "Mountain"]),
        ("Eclipsed Steppe", ["Plains", "Swamp"]),
    ] {
        assert!(
            enters_tapped(land, &["Plains", "Sodden Verdure"]),
            "{land}: one basic"
        );
        assert!(!enters_tapped(land, &["Plains", "Island"]), "{land}: two basics");
        let mut g = bare(&[]);
        let c = put(&mut g, 0, land);
        for t in types {
            assert!(g.has_subtype(c, t), "{land} is a {t}");
        }
        assert!(!g.types_of(c).basic);
    }
}

#[test]
fn fast_lands_need_two_or_fewer_other_lands() {
    for land in ["Blackcleave Cliffs", "Blooming Marsh", "Concealed Courtyard"] {
        assert!(!enters_tapped(land, &[]), "{land}");
        assert!(!enters_tapped(land, &["Plains", "Island"]), "{land}: two others");
        assert!(
            enters_tapped(land, &["Plains", "Island", "Swamp"]),
            "{land}: three others"
        );
    }
}

#[test]
fn annexes_and_commons_need_a_planeswalker() {
    for land in [
        "Vigorbloom Annex",
        "Transformative Commons",
        "Theorix Annex",
        "Meticulous Commons",
        "Konstrari Annex",
        "Innovative Commons",
        "Formidable Commons",
        "Fatehold Annex",
        "Dedicated Commons",
    ] {
        assert!(enters_tapped(land, &["Plains"]), "{land}");
        assert!(
            !enters_tapped(land, &["Ashiok, Nightmare Muse"]),
            "{land}: a planeswalker"
        );
    }
}

#[test]
fn castles_need_their_basic_type_and_activate() {
    assert!(enters_tapped("Castle Vantress", &["Plains"]));
    assert!(
        !enters_tapped("Castle Vantress", &["Sodden Verdure"]),
        "an Island, not necessarily basic"
    );
    assert!(enters_tapped("Castle Embereth", &["Island"]));
    assert!(!enters_tapped("Castle Embereth", &["Mountain"]));

    let mut g = bare(&["Island", "Island", "Island", "Island"]);
    let v = put(&mut g, 0, "Castle Vantress");
    act(&mut g, Action::Activate(v, 0));
    for _ in 0..20 {
        if matches!(g.decision, Some(Decision::Scry { .. })) {
            break;
        }
        act(&mut g, Action::PassPriority);
    }
    assert!(
        matches!(g.decision, Some(Decision::Scry { .. })),
        "{:?}",
        g.decision
    );

    let mut g = bare(&["Mountain", "Mountain", "Mountain"]);
    let e = put(&mut g, 0, "Castle Embereth");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(e, 0));
    settle(&mut g);
    assert_eq!(g.power(bears), 3);
}

#[test]
fn agna_qela_and_air_temple_need_a_basic_land_and_activate() {
    assert!(enters_tapped("Agna Qel'a", &[]));
    assert!(enters_tapped("Agna Qel'a", &["Sodden Verdure"]), "not basic");
    assert!(!enters_tapped("Agna Qel'a", &["Island"]));
    assert!(!enters_tapped("Abandoned Air Temple", &["Plains"]));

    let mut g = bare(&["Island", "Island", "Island"]);
    let a = put(&mut g, 0, "Agna Qel'a");
    let hand = g.players[0].hand.len();
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), hand, "drew one, discarded one");

    let mut g = bare(&["Plains", "Plains", "Plains", "Plains"]);
    let t = put(&mut g, 0, "Abandoned Air Temple");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!(g.obj(bears).counters, 1);
}

// ---- cycling lands ----

const CYCLERS: &[(&str, &str)] = &[
    ("Canyon Slough", "Swamp Mountain"),
    ("Fetid Pools", "Island Swamp"),
    ("Irrigated Farmland", "Plains Island"),
    ("Festering Thicket", "Swamp Forest"),
    ("Rain-Slicked Copse", "Forest Island"),
    ("Coastal Peak", "Island Mountain"),
    ("Glittering Massif", "Mountain Plains"),
    ("Umbral Expanse", "Plains Swamp"),
    ("Secluded Steppe", ""),
    ("Lonely Sandbar", ""),
    ("Smoldering Crater", ""),
    ("Polluted Mire", ""),
    ("Drifting Meadow", ""),
    ("Slippery Karst", ""),
    ("Remote Isle", ""),
    ("Desert of the Mindful", "Desert"),
    ("Desert of the Glorified", "Desert"),
    ("Desert of the True", "Desert"),
    ("Desert of the Fervent", "Desert"),
    ("Desert of the Indomitable", "Desert"),
    ("Night Market", ""),
];

const LANDSCAPES: &[(&str, [&str; 3])] = &[
    ("Foreboding Landscape", ["Swamp", "Forest", "Island"]),
    ("Twisted Landscape", ["Swamp", "Mountain", "Forest"]),
    ("Perilous Landscape", ["Island", "Mountain", "Plains"]),
    ("Tranquil Landscape", ["Forest", "Plains", "Island"]),
    ("Shattered Landscape", ["Mountain", "Plains", "Swamp"]),
    ("Deceptive Landscape", ["Plains", "Swamp", "Forest"]),
    ("Contaminated Landscape", ["Plains", "Island", "Swamp"]),
    ("Bountiful Landscape", ["Forest", "Island", "Mountain"]),
    ("Seething Landscape", ["Island", "Swamp", "Mountain"]),
];

const FIVE: [&str; 15] = [
    "Plains", "Plains", "Plains", "Island", "Island", "Island", "Swamp", "Swamp", "Swamp", "Mountain",
    "Mountain", "Mountain", "Forest", "Forest", "Forest",
];

#[test]
fn cycling_lands_enter_tapped_cycle_and_keep_their_types() {
    for &(land, types) in CYCLERS {
        let night = land == "Night Market";
        if !night {
            assert!(enters_tapped(land, &FIVE), "{land}");
        }
        let mut g = bare(&FIVE);
        let c = put(&mut g, 0, land);
        for t in types.split_whitespace() {
            assert!(g.has_subtype(c, t), "{land} is a {t}");
        }
        // Cycling from hand: discard it, draw a card.
        let mut g = bare(&FIVE);
        let c = g.add_card(0, cid(land), Zone::Hand);
        let hand = g.players[0].hand.len();
        let n = g
            .def_of(c)
            .activated
            .iter()
            .position(|a| a.from_hand_discard)
            .expect("cycling");
        act(&mut g, Action::Activate(c, n));
        settle(&mut g);
        assert_eq!(g.obj(c).zone, Zone::Graveyard, "{land}");
        assert_eq!(g.players[0].hand.len(), hand, "{land}: discarded, drew one");
    }
    // Night Market: enters tapped after its color is chosen.
    let mut g = bare(&FIVE);
    let c = g.add_card(0, cid("Night Market"), Zone::Hand);
    act(&mut g, Action::PlayLand(c));
    settle(&mut g);
    assert!(g.obj(c).tapped);
    assert!(g.obj(c).chosen_color.is_some());
}

#[test]
fn landscapes_fetch_one_of_their_three_basics_tapped() {
    for &(land, types) in LANDSCAPES {
        let mut g = bare(&[]);
        let l = put(&mut g, 0, land);
        let mut lib = Vec::new();
        for b in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            lib.push((b, g.add_card(0, cid(b), Zone::Library)));
        }
        act(&mut g, Action::Activate(l, 0));
        let mut offered = Vec::new();
        for _ in 0..50 {
            if let Some(Decision::Search { .. }) = g.decision {
                offered = g.legal_actions();
                break;
            }
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(g.obj(l).zone, Zone::Graveyard, "{land}: sacrificed");
        for &(b, id) in &lib {
            assert_eq!(
                offered.contains(&Action::Pick(id)),
                types.contains(&b),
                "{land}: {b}"
            );
        }
        let pick = lib.iter().find(|e| e.0 == types[0]).unwrap().1;
        act(&mut g, Action::Pick(pick));
        settle(&mut g);
        assert_eq!(g.obj(pick).zone, Zone::Battlefield);
        assert!(g.obj(pick).tapped, "{land}");
        // Cycling {X}{Y}{Z}.
        assert!(
            g.def_of(l).activated.iter().any(|a| a.from_hand_discard),
            "{land}"
        );
    }
}
