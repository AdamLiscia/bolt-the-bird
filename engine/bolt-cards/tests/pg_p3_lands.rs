//! Part 3 land families (lane PD): check, slow, fast and conditional lands; cycling lands.
//! Scripts in scripts/pg_p3_lands.rs.
//!
//! Cycling family: all 30 scripted.
//!
//! Other utility lands: 22 scripted here (Contested War Zone is in scripts/pg_lp_pd.rs). Parked:
//! Eclipsed Realms, Heap Gate, Baldur's Gate, Mirrex, Maze's End, Gond Gate, The Seedcore, Plaza
//! of Harmony.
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

// ---- other utility lands ----

const GUILDGATES: [&str; 10] = [
    "Golgari Guildgate",
    "Simic Guildgate",
    "Boros Guildgate",
    "Dimir Guildgate",
    "Selesnya Guildgate",
    "Izzet Guildgate",
    "Azorius Guildgate",
    "Rakdos Guildgate",
    "Orzhov Guildgate",
    "Gruul Guildgate",
];

#[test]
fn guildgates_and_the_thriving_gates_enter_tapped_as_gates() {
    for land in GUILDGATES.iter().chain(&["Crumbling Necropolis"]) {
        assert!(enters_tapped(land, &FIVE), "{land}");
        assert!(set("CMD").unwrap().defs[cid(land)].mana.is_some(), "{land}");
    }
    assert!(!enters_tapped("Tree of Tales", &FIVE));
    for land in [
        "Manor Gate",
        "Sea Gate",
        "Cliffgate",
        "Citadel Gate",
        "Black Dragon Gate",
    ] {
        let mut g = bare(&FIVE);
        let c = g.add_card(0, cid(land), Zone::Hand);
        act(&mut g, Action::PlayLand(c));
        settle(&mut g);
        assert!(g.obj(c).tapped, "{land}");
        assert!(g.obj(c).chosen_color.is_some(), "{land}");
        assert!(g.has_subtype(c, "Gate"), "{land}");
    }
}

#[test]
fn gateway_plaza_is_sacrificed_unless_you_pay_one() {
    for pay in [true, false] {
        let mut g = bare(&FIVE);
        let c = g.add_card(0, cid("Gateway Plaza"), Zone::Hand);
        act(&mut g, Action::PlayLand(c));
        for _ in 0..50 {
            if g.items.is_empty() && g.triggered.is_empty() && !matches!(g.pending, Pending::Decide(_)) {
                break;
            }
            let a = match (&g.pending, &g.decision) {
                (_, Some(Decision::PayUpkeep { .. })) => {
                    if pay {
                        Action::Yes
                    } else {
                        Action::No
                    }
                }
                (Pending::Priority(_), _) => Action::PassPriority,
                _ => *g.legal_actions().first().unwrap(),
            };
            act(&mut g, a);
        }
        let zone = if pay { Zone::Battlefield } else { Zone::Graveyard };
        assert_eq!(g.obj(c).zone, zone, "paid: {pay}");
        assert!(!pay || g.obj(c).tapped);
    }
}

#[test]
fn basilisk_gate_pumps_by_the_number_of_gates() {
    let mut g = bare(&["Basilisk Gate", "Dimir Guildgate", "Sea Gate", "Plains", "Plains"]);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let gate = g
        .permanents(0)
        .find(|&x| g.def_of(x).name == "Basilisk Gate")
        .unwrap();
    act(&mut g, Action::Activate(gate, 0));
    act(&mut g, Action::Target(Target::Object(bear)));
    settle(&mut g);
    assert_eq!((g.power(bear), g.toughness(bear)), (5, 5), "three Gates");
}

#[test]
fn riptide_laboratory_bounces_a_wizard_and_hall_tops_an_enchantment() {
    let mut g = bare(&[
        "Riptide Laboratory",
        "Hall of Heliod's Generosity",
        "Island",
        "Plains",
        "Plains",
        "Plains",
    ]);
    let wiz = put(&mut g, 0, "Thought Courier");
    let rogue = put(&mut g, 0, "Merfolk Looter");
    let study = g.add_card(0, cid("Rhystic Study"), Zone::Graveyard);
    let find = |g: &Game, n: &str| g.permanents(0).find(|&x| g.def_of(x).name == n).unwrap();
    let lab = find(&g, "Riptide Laboratory");
    let hall = find(&g, "Hall of Heliod's Generosity");
    act(&mut g, Action::Activate(lab, 0));
    assert!(!g.legal_actions().contains(&Action::Target(Target::Object(rogue))));
    act(&mut g, Action::Target(Target::Object(wiz)));
    settle(&mut g);
    assert_eq!(g.obj(wiz).zone, Zone::Hand);
    for l in g.permanents(0).collect::<Vec<_>>() {
        g.objects[l.0 as usize].tapped = false; // the lab's {1} may have come from the Hall
    }
    act(&mut g, Action::Activate(hall, 0));
    act(&mut g, Action::Target(Target::Object(study)));
    settle(&mut g);
    assert_eq!(g.players[0].library.last(), Some(&study));
}

#[test]
fn maestros_theater_sacrifices_itself_for_a_tapped_island_swamp_or_mountain() {
    let mut g = bare(&[]);
    let island = g.add_card(0, cid("Island"), Zone::Library);
    let life = g.players[0].life;
    let c = g.add_card(0, cid("Maestros Theater"), Zone::Hand);
    act(&mut g, Action::PlayLand(c));
    for _ in 0..50 {
        if g.items.is_empty()
            && g.triggered.is_empty()
            && !matches!(g.pending, Pending::Decide(_) | Pending::ChooseTarget(_))
        {
            break;
        }
        let l = g.legal_actions();
        let a = if l.contains(&Action::Pick(island)) {
            Action::Pick(island)
        } else if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            l[0]
        };
        act(&mut g, a);
    }
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(g.obj(island).zone, Zone::Battlefield);
    assert!(g.obj(island).tapped);
    assert_eq!(g.players[0].life, life + 1);
}

/// CR 614.12: a land that chooses a color "as it enters" chooses however it enters, here moved
/// onto the battlefield by an effect, before anyone gets priority again; and only once when played.
#[test]
fn a_chosen_color_land_put_onto_the_battlefield_still_chooses() {
    let mut g = bare(&FIVE);
    let c = g.add_card(0, cid("Night Market"), Zone::Library);
    g.move_card(c, Zone::Battlefield);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.decision, Some(Decision::ChooseColor { card: c }));
    let m = g.legal_actions()[0];
    act(&mut g, m);
    assert!(g.obj(c).chosen_color.is_some());
    // Played: asked once (the land-play path), not again before priority.
    let mut g = bare(&FIVE);
    let c = g.add_card(0, cid("Night Market"), Zone::Hand);
    act(&mut g, Action::PlayLand(c));
    let m = g.legal_actions()[0];
    act(&mut g, m);
    assert!(g.obj(c).chosen_color.is_some());
    assert!(matches!(g.pending, Pending::Priority(_)), "{:?}", g.decision);
}

// ---- Rivendell, Barad-dûr, Archway of Innovation ----

fn ability_legal(g: &Game, id: ObjId, n: usize) -> bool {
    g.legal_actions().iter().any(|a| match *a {
        Action::Activate(x, k) => x == id && k == n,
        Action::ActivateX { id: x, n: k, .. } => x == id && k == n,
        _ => false,
    })
}

/// The index of `id`'s activated ability that isn't its mana ability (the only one these have).
fn non_mana(g: &Game, id: ObjId) -> usize {
    g.def_of(id)
        .activated
        .iter()
        .position(|a| !a.ability.effects.is_empty())
        .unwrap()
}

#[test]
fn rivendell_scries_only_with_a_legendary_creature() {
    assert!(enters_tapped("Rivendell", &[]));
    assert!(!enters_tapped("Rivendell", &["Ragavan, Nimble Pilferer"]));
    let mut g = bare(&["Island", "Island"]);
    let r = put(&mut g, 0, "Rivendell");
    let n = non_mana(&g, r);
    assert!(!ability_legal(&g, r, n), "no legendary creature");
    put(&mut g, 0, "Ragavan, Nimble Pilferer");
    assert!(ability_legal(&g, r, n));
    act(&mut g, Action::Activate(r, n));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert!(
        matches!(g.decision, Some(Decision::Scry { .. })),
        "{:?}",
        g.decision
    );
}

#[test]
fn barad_dur_amasses_orcs_x_only_after_a_creature_died() {
    assert!(enters_tapped("Barad-dûr", &[]));
    let mut g = bare(&["Swamp", "Swamp", "Swamp", "Swamp", "Swamp"]);
    let b = put(&mut g, 0, "Barad-dûr");
    let n = non_mana(&g, b);
    assert!(!ability_legal(&g, b, n), "nothing died");
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.move_card(bears, Zone::Graveyard);
    assert!(ability_legal(&g, b, n));
    act(
        &mut g,
        Action::ActivateX {
            id: b,
            n,
            victim: None,
            x: 2,
        },
    );
    settle(&mut g);
    let army: Vec<ObjId> = g.permanents(0).filter(|&x| g.has_subtype(x, "Army")).collect();
    assert_eq!(army.len(), 1);
    assert!(g.has_subtype(army[0], "Orc"));
    assert_eq!(g.obj(army[0]).counters, 2, "X = 2");
}

#[test]
fn archway_gives_the_next_spell_improvise() {
    assert!(enters_tapped("Archway of Innovation", &[]));
    assert!(!enters_tapped("Archway of Innovation", &["Island"]));
    let mut g = bare(&["Island", "Island", "Ornithopter", "Ornithopter"]);
    let a = put(&mut g, 0, "Archway of Innovation");
    let div = g.add_card(0, cid("Divination"), Zone::Hand);
    let opt = g.add_card(0, cid("Opt"), Zone::Hand);
    let castable = |g: &Game, c| g.legal_actions().contains(&Action::Cast(c));
    // Three lands, Divination costs three: the Archway's mana is part of it.
    assert!(castable(&g, div));
    let n = non_mana(&g, a);
    act(&mut g, Action::Activate(a, n));
    settle(&mut g);
    // One Island left: Divination only with improvise (the two Ornithopters).
    assert!(castable(&g, div));
    act(&mut g, Action::Cast(div));
    settle(&mut g);
    assert_eq!(g.obj(div).zone, Zone::Graveyard, "cast and resolved");
    // Used up: with an Island and both Ornithopters untapped again, a second Divination would
    // need improvise, and it no longer has it.
    let div2 = g.add_card(0, cid("Divination"), Zone::Hand);
    let island = g.permanents(0).find(|&x| g.def_of(x).name == "Island").unwrap();
    for x in g.permanents(0).collect::<Vec<_>>() {
        if g.def_of(x).name == "Ornithopter" || x == island {
            g.objects[x.0 as usize].tapped = false;
        }
    }
    assert!(!castable(&g, div2));
    assert!(castable(&g, opt), "one Island still casts a one-mana spell");
}
