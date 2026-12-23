//! Cards push 4, core lane mana: mana that only pays for certain things, and extra mana from tapped lands. Scripts in
//! src/scripts/w4_c_mana.rs, engine piece in bolt-core's game/w4c_mana.rs.
#![allow(dead_code, unused_imports, clippy::needless_range_loop)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

fn supported(name: &str) {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
}

// ---- no existing card pays differently -------------------------------------------------------
//
// `BASE_PAYMENTS` was recorded on cca87159, the commit this lane branched from, with no engine
// change of this lane in place. To repeat it: check out cca87159, copy this file there up to the
// line "the lane's cards", empty the table, run it and compare the lines it prints.
// A difference here means an existing card's payment changed: fix the engine, never the table.
// Since the merge of a3fa55aa (push 3) the engine itself pays differently from cca87159: lane P has the
// player pick what convoke taps and delve exiles, and these rows cast such spells. So the lines to
// compare with are the ones this file prints on a3fa55aa; the table waits for that run. The tests
// `..._with_this_lanes_hooks_running` below need no recorded values.

/// Existing nonland cards of every kind of cost: colored, generic, {X}, hybrid, {2/C}, Phyrexian,
/// convoke, improvise, delve, mana makers, doublers, taxes and reductions.
const SPELLS: &[&str] = &[
    "Lightning Bolt",
    "Counterspell",
    "Cultivate",
    "Shivan Dragon",
    "Llanowar Elves",
    "Birds of Paradise",
    "Torment of Hailfire",
    "Finale of Devastation",
    "Walking Ballista",
    "Hangarback Walker",
    "Hydroid Krasis",
    "Boros Reckoner",
    "Deathrite Shaman",
    "Kitchen Finks",
    "Beseech the Queen",
    "Spectral Procession",
    "Dismember",
    "Gitaxian Probe",
    "Phyrexian Metamorph",
    "Birthing Pod",
    "Gut Shot",
    "Chord of Calling",
    "Stoke the Flames",
    "March of the Multitudes",
    "Hour of Reckoning",
    "Conclave Tribunal",
    "Treasure Cruise",
    "Dig Through Time",
    "Whir of Invention",
    "Inspiring Statuary",
    "Sol Ring",
    "Mana Crypt",
    "Arcane Signet",
    "Boros Signet",
    "Dimir Signet",
    "Golgari Signet",
    "Fellwar Stone",
    "Mind Stone",
    "Thran Dynamo",
    "Gilded Lotus",
    "Basalt Monolith",
    "Delighted Halfling",
    "Somberwald Sage",
    "Food Chain",
    "Klauth, Unrivaled Ancient",
    "K'rrik, Son of Yawgmoth",
    "Wild Growth",
    "Fertile Ground",
    "Utopia Sprawl",
    "Mirari's Wake",
    "Nyxbloom Ancient",
    "Zendikar Resurgent",
    "Crypt Ghast",
    "Caged Sun",
    "Gauntlet of Power",
    "Extraplanar Lens",
    "High Tide",
    "Vorinclex, Voice of Hunger",
    "Kinnan, Bonder Prodigy",
    "Leyline of Abundance",
    "Nissa, Who Shakes the World",
    "Dictate of Karametra",
    "Bloom Tender",
    "Faeburrow Elder",
    "Priest of Titania",
    "Elvish Archdruid",
    "Selvala, Heart of the Wilds",
    "Devoted Druid",
    "Ashnod's Altar",
    "Phyrexian Altar",
    "Dockside Extortionist",
    "Smothering Tithe",
    "Goldspan Dragon",
    "Savage Ventmaw",
    "Omnath, Locus of Mana",
    "Kruphix, God of Horizons",
    "Helga, Skittish Seer",
    "Rivaz of the Claw",
    "Smokebraider",
    "Codsworth, Handy Helper",
    "Throne of Eldraine",
    "Great Divide Guide",
    "Overgrown Zealot",
    "Chromatic Lantern",
    "Lightning Greaves",
    "Swiftfoot Boots",
    "Sword of Feast and Famine",
    "Zirda, the Dawnwaker",
    "Training Grounds",
    "Thalia, Guardian of Thraben",
    "Propaganda",
    "Goblin Electromancer",
    "Ruby Medallion",
    "Foundry Inspector",
    "Urza's Incubator",
    "Rampant Growth",
    "Rhystic Study",
    "Mystic Remora",
    "Esper Sentinel",
    "Relic of Legends",
    "Lotus Petal",
    "Lion's Eye Diamond",
    "Dark Ritual",
    "Everflowing Chalice",
    "Coalition Relic",
    "Blood Moon",
    "Dryad of the Ilysian Grove",
    "Titans' Nest",
    "Forsaken Monument",
    "Regal Behemoth",
];

const LANDS: &[&str] = &[
    "Command Tower",
    "City of Brass",
    "Mana Confluence",
    "Reflecting Pool",
    "Exotic Orchard",
    "Cavern of Souls",
    "Ancient Ziggurat",
    "Haven of the Spirit Dragon",
    "Crucible of the Spirit Dragon",
    "Maelstrom of the Spirit Dragon",
    "Secluded Courtyard",
    "Unclaimed Territory",
    "Plaza of Heroes",
    "Cabal Coffers",
    "Gaea's Cradle",
    "Nykthos, Shrine to Nyx",
    "Urza's Saga",
    "Ancient Tomb",
    "Temple of the False God",
    "Battlefield Forge",
    "Adarkar Wastes",
    "Karplusan Forest",
    "Grove of the Burnwillows",
    "Spire of Industry",
    "Tendo Ice Bridge",
    "Mystic Gate",
    "Rugged Prairie",
    "Cascade Bluffs",
    "Flooded Grove",
    "Steam Vents",
    "Breeding Pool",
    "Bloodfell Caves",
    "Eldrazi Temple",
    "Shrine of the Forsaken Gods",
    "Primal Beyond",
    "Boseiju, Who Shelters All",
    "Hall of the Bandit Lord",
    "Forbidden Orchard",
    "Urborg, Tomb of Yawgmoth",
    "Yavimaya, Cradle of Growth",
    "Castle Garenbrig",
    "Pit of Offerings",
    "Mage-Ring Network",
];

const BASICS: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];

/// FNV-1a over text, and a small generator for the choices: both fixed here for good.
struct Trace {
    h: u64,
    rng: u64,
    lines: u64,
}

impl Trace {
    fn new(seed: u64) -> Trace {
        Trace {
            h: 0xcbf2_9ce4_8422_2325,
            rng: seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1,
            lines: 0,
        }
    }
    fn add(&mut self, s: &str) {
        for b in s.bytes().chain([b'\n']) {
            self.h = (self.h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
        self.lines += 1;
    }
    fn next(&mut self, n: usize) -> usize {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        ((self.rng >> 11) % n as u64) as usize
    }
}

/// What paying leaves behind: every seat's life, floating mana, tapped permanents and zone sizes.
fn left_behind(g: &Game) -> String {
    let mut s = format!("t{} {:?} {:?} stack{}", g.turn, g.step, g.pending, g.items.len());
    for p in 0..g.n_players() {
        let pl = &g.players[p];
        let tapped: Vec<u32> = g
            .permanents(p)
            .filter(|&x| g.obj(x).tapped)
            .map(|x| x.0)
            .collect();
        let all = g.permanents(p).count();
        s += &format!(
            " |{p} life{} pool{:?} tapped{tapped:?} of{all} hand{} gy{} lib{}",
            pl.life,
            pl.pool,
            pl.hand.len(),
            pl.graveyard.len(),
            pl.library.len()
        );
    }
    s
}

/// `act`, or `None` if the engine refuses or panics (part of the trace too, so it's compared like the rest).
fn try_act(g: &mut Game, a: Action) -> Option<Vec<bolt_core::Event>> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| g.apply(a)))
        .ok()?
        .ok()
}

fn commander_game(seats: usize, seed: u64, decks: &[Vec<usize>]) -> Game {
    let names = [
        "Kinnan, Bonder Prodigy",
        "K'rrik, Son of Yawgmoth",
        "Zirda, the Dawnwaker",
        "Klauth, Unrivaled Ancient",
    ];
    let cmd: Vec<Vec<usize>> = (0..seats).map(|p| vec![cid(names[p])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let decks: Vec<&[usize]> = decks.iter().map(|d| d.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, seed, 0)
}

/// One whole game played by seeded choices: every step's offered actions, the one taken, its events
/// and what it left behind.
fn played_game(k: u64, prepare: fn(&mut Game)) -> (String, String) {
    let seats = [2, 4][k as usize % 2];
    let mut t = Trace::new(1000 + k);
    let decks: Vec<Vec<usize>> = (0..seats)
        .map(|_| {
            let mut d: Vec<usize> = (0..40).map(|_| cid(SPELLS[t.next(SPELLS.len())])).collect();
            d.extend((0..22).map(|_| cid(LANDS[t.next(LANDS.len())])));
            d.extend((0..37).map(|i| cid(BASICS[i % 5])));
            d
        })
        .collect();
    let mut g = commander_game(seats, 50 + k, &decks);
    prepare(&mut g);
    g.auto_pass = false;
    g.multi_combat = seats > 2;
    g.smart_pay = k % 4 >= 2;
    g.manual_mana = [k % 3 == 1; MAX_SEATS];
    let mut steps = 0;
    while steps < 700 && !g.is_over() {
        let legal = g.legal_actions();
        // Mostly do something rather than pass; mana moves are kept to a few in a row.
        let busy: Vec<Action> = legal
            .iter()
            .copied()
            .filter(|a| !matches!(a, Action::PassPriority | Action::Mulligan))
            .collect();
        let casts: Vec<Action> = busy
            .iter()
            .copied()
            .filter(|a| {
                !matches!(
                    a,
                    Action::TapForMana(..) | Action::Activate(..) | Action::ResetBlocks
                )
            })
            .collect();
        let roll = t.next(100);
        let a = if !casts.is_empty() && roll < 70 {
            casts[t.next(casts.len())]
        } else if !busy.is_empty() && roll < 88 {
            busy[t.next(busy.len())]
        } else {
            legal[t.next(legal.len())]
        };
        t.add(&format!("{legal:?}"));
        t.add(&format!("{a:?}"));
        let Some(ev) = try_act(&mut g, a) else {
            return (
                format!("game {k}"),
                format!("steps {steps} stopped at {a:?} {:016x}", t.h),
            );
        };
        t.add(&format!("{ev:?}"));
        t.add(&left_behind(&g));
        steps += 1;
    }
    let lives: Vec<i32> = (0..seats).map(|p| g.players[p].life).collect();
    (
        format!("game {k}"),
        format!("steps {steps} turn {} lives {lives:?} {:016x}", g.turn, t.h),
    )
}

const BOARDS: &[(&str, &[&str])] = &[
    (
        "basics",
        &[
            "Plains", "Plains", "Island", "Island", "Swamp", "Swamp", "Mountain", "Mountain", "Forest",
            "Forest",
        ],
    ),
    (
        "signets and filters",
        &[
            "Plains",
            "Island",
            "Swamp",
            "Boros Signet",
            "Dimir Signet",
            "Golgari Signet",
            "Mystic Gate",
            "Rugged Prairie",
            "Sol Ring",
        ],
    ),
    (
        "pain and life",
        &[
            "Battlefield Forge",
            "Adarkar Wastes",
            "Karplusan Forest",
            "City of Brass",
            "Mana Confluence",
            "Ancient Tomb",
            "Grove of the Burnwillows",
            "Spire of Industry",
            "Sol Ring",
            "Tendo Ice Bridge",
        ],
    ),
    (
        "restricted",
        &[
            "Cavern of Souls",
            "Haven of the Spirit Dragon",
            "Maelstrom of the Spirit Dragon",
            "Secluded Courtyard",
            "Plaza of Heroes",
            "Delighted Halfling",
            "Ancient Ziggurat",
            "Smokebraider",
            "Somberwald Sage",
            "Boseiju, Who Shelters All",
            "Hall of the Bandit Lord",
            "Codsworth, Handy Helper",
            "Primal Beyond",
            "Rivaz of the Claw",
            "Mountain",
            "Forest",
        ],
    ),
    (
        "extra mana",
        &[
            "Forest",
            "Forest",
            "Island",
            "Swamp",
            "Swamp",
            "Wild Growth",
            "Fertile Ground",
            "Mirari's Wake",
            "Nissa, Who Shakes the World",
            "Crypt Ghast",
            "Kinnan, Bonder Prodigy",
            "Sol Ring",
        ],
    ),
    (
        "tripled",
        &[
            "Steam Vents",
            "Breeding Pool",
            "Command Tower",
            "Nyxbloom Ancient",
            "Bloom Tender",
            "Faeburrow Elder",
            "Forsaken Monument",
            "Thran Dynamo",
            "Dimir Signet",
        ],
    ),
    (
        "life for black",
        &[
            "Swamp",
            "Swamp",
            "Forest",
            "Plains",
            "K'rrik, Son of Yawgmoth",
            "Food Chain",
            "Inspiring Statuary",
            "Llanowar Elves",
            "Goblin Electromancer",
            "Lotus Petal",
            "Crypt Ghast",
        ],
    ),
    (
        "big mana",
        &[
            "Cabal Coffers",
            "Gaea's Cradle",
            "Nykthos, Shrine to Nyx",
            "Swamp",
            "Swamp",
            "Island",
            "Phyrexian Altar",
            "Ashnod's Altar",
            "Gilded Lotus",
            "Basalt Monolith",
            "Devoted Druid",
            "Priest of Titania",
            "Chromatic Lantern",
            "Castle Garenbrig",
        ],
    ),
    (
        "equipment",
        &[
            "Plains",
            "Mountain",
            "Lightning Greaves",
            "Swiftfoot Boots",
            "Sword of Feast and Famine",
            "Zirda, the Dawnwaker",
            "Codsworth, Handy Helper",
            "Training Grounds",
            "Mind Stone",
            "Throne of Eldraine",
        ],
    ),
];

/// Every spell cast (each way offered, up to six) and every ability activated on one board, paid
/// automatically (the plain and the smart payer), or after tapping two sources by hand.
fn board_payments(b: usize, how: usize, prepare: fn(&mut Game)) -> (String, String) {
    let (name, perms) = BOARDS[b];
    let how_name = ["auto", "smart", "by hand"][how];
    let mut t = Trace::new(1);
    let plains = vec![cid("Plains"); 99];
    let mut g = commander_game(2, 7, &[plains.clone(), plains]);
    prepare(&mut g);
    g.auto_pass = false;
    let mut last_lands: Vec<ObjId> = Vec::new();
    for n in perms {
        let x = g.add_card(0, cid(n), Zone::Battlefield);
        g.objects[x.0 as usize].since_turn = 0;
        g.objects[x.0 as usize].chosen_type = Some("Dragon".into());
        g.objects[x.0 as usize].chosen_color = Some(4);
        g.objects[x.0 as usize].kind_counters = 2;
        if g.def_of(x).aura {
            let land = last_lands.remove(0);
            let zcc = g.obj(land).zcc;
            g.objects[x.0 as usize].attached_to = Some((land, zcc));
        } else if g.types_of(x).land {
            last_lands.push(x);
        }
    }
    for n in ["Island", "Llanowar Elves", "Mountain"] {
        let x = g.add_card(1, cid(n), Zone::Battlefield);
        g.objects[x.0 as usize].since_turn = 0;
    }
    for n in [
        "Dark Ritual",
        "Lightning Bolt",
        "Llanowar Elves",
        "Cultivate",
        "High Tide",
        "Mind Stone",
    ] {
        g.add_card(0, cid(n), Zone::Graveyard);
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g.smart_pay = how == 1;
    g.manual_mana[0] = how == 2;
    let (mut paid, mut stopped) = (0, 0);
    let mut tries = |g: &Game, mine: Vec<Action>, t: &mut Trace| {
        for a in mine {
            let mut h = g.clone();
            t.add(&format!("{a:?}"));
            let Some(ev) = try_act(&mut h, a) else {
                t.add("stopped");
                stopped += 1;
                continue;
            };
            t.add(&format!("{ev:?}"));
            t.add(&left_behind(&h));
            for _ in 0..40 {
                let done =
                    h.items.is_empty() && h.triggered.is_empty() && matches!(h.pending, Pending::Priority(_));
                if done || h.is_over() {
                    break;
                }
                let l = h.legal_actions();
                t.add(&format!("{l:?}"));
                // A payment choice (a target, X, pips as life) takes a different answer each time.
                let pick = if matches!(h.pending, Pending::Priority(_)) {
                    Action::PassPriority
                } else {
                    l[t.next(l.len())]
                };
                if try_act(&mut h, pick).is_none() {
                    t.add("stopped");
                    stopped += 1;
                    break;
                }
                t.add(&left_behind(&h));
            }
            paid += 1;
        }
    };
    if how == 2 {
        for _ in 0..2 {
            let taps: Vec<Action> = g
                .legal_actions()
                .into_iter()
                .filter(|a| matches!(a, Action::TapForMana(..)))
                .collect();
            if !taps.is_empty() {
                let a = taps[t.next(taps.len())];
                act(&mut g, a);
                t.add(&left_behind(&g));
            }
        }
    }
    let legal = g.legal_actions();
    t.add(&format!("{legal:?}"));
    tries(
        &g,
        legal.into_iter().filter(|a| *a != Action::PassPriority).collect(),
        &mut t,
    );
    for n in SPELLS {
        let mut h = g.clone();
        let c = h.add_card(0, cid(n), Zone::Hand);
        let mine: Vec<Action> = h
            .legal_actions()
            .into_iter()
            .filter(|a| {
                matches!(*a, Action::Cast(x) | Action::CastKicked(x) | Action::CastWith(x, _) | Action::CastModal(x, _)
                    | Action::CastAlternative(x) | Action::CastX(x, _) | Action::CastOmen(x) if x == c)
            })
            .collect();
        t.add(&format!("{n} {mine:?}"));
        let k = mine.len().saturating_sub(6);
        tries(&h, mine.into_iter().skip(k).collect(), &mut t);
    }
    (
        format!("{name}, {how_name}"),
        format!("paid {paid} stopped {stopped} lines {} {:016x}", t.lines, t.h),
    )
}

/// Recorded on cca87159 (see above).
#[rustfmt::skip]
const BASE_PAYMENTS: &[(&str, &str)] = &[
    ("game 0", "steps 700 turn 15 lives [40, 40] e13c7d1dc90e779d"),
    ("game 1", "steps 700 turn 19 lives [40, 40, 36, 37] d7928ca49bb04479"),
    ("game 2", "steps 700 turn 12 lives [29, 28] 51e2adb4cdede4e5"),
    ("game 3", "steps 700 turn 19 lives [38, 32, 39, 36] 57eed3affc76ac6b"),
    ("game 4", "steps 700 turn 24 lives [32, 21] 300fc4dcbad198ef"),
    ("game 5", "steps 700 turn 19 lives [40, 40, 38, 34] 728f43e1ad8f2239"),
    ("game 6", "steps 691 turn 25 lives [0, 28] 64b82187e8455426"),
    ("game 7", "steps 700 turn 20 lives [36, 40, 40, 40] 801a826f42e791ce"),
    ("game 8", "steps 674 turn 29 lives [39, 0] 4d84965eaf7fb317"),
    ("game 9", "steps 700 turn 19 lives [35, 32, 40, 40] 35ffa708c703a0ce"),
    ("game 10", "steps 700 turn 27 lives [36, 38] 742fd2c818dca5a4"),
    ("game 11", "steps 700 turn 19 lives [38, 36, 40, 34] d14eeac3c07e511a"),
    ("game 12", "steps 700 turn 16 lives [40, 33] e960d6a0fc8229a9"),
    ("game 13", "steps 700 turn 19 lives [34, 34, 36, 39] a98916985df336e2"),
    ("game 14", "steps 700 turn 28 lives [9, 41] 0500cf559115066f"),
    ("game 15", "steps 700 turn 20 lives [36, 34, 40, 40] 94a04f613f56006c"),
    ("game 16", "steps 700 turn 28 lives [14, 24] b3b70519c9698009"),
    ("game 17", "steps 700 turn 19 lives [36, 28, 40, 40] fc0a2fd4ef55fc2e"),
    ("basics, by hand", "paid 162 stopped 0 lines 1375 0e84c1254467cc25"),
    ("signets and filters, by hand", "paid 143 stopped 0 lines 1226 f7e7cd0495b8c168"),
    ("pain and life, by hand", "paid 195 stopped 0 lines 1794 032d2e0dc8349121"),
    ("restricted, by hand", "paid 134 stopped 0 lines 1085 74360896b4da7016"),
    ("extra mana, by hand", "paid 166 stopped 0 lines 2375 72b8cdf5bc9998b0"),
    ("tripled, by hand", "paid 166 stopped 0 lines 1555 7f4b1c9b7181db66"),
    ("life for black, by hand", "paid 120 stopped 0 lines 1739 0830ce905a117270"),
    ("big mana, by hand", "paid 220 stopped 0 lines 1689 8096a414955c6a66"),
    ("equipment, by hand", "paid 99 stopped 0 lines 856 b4b45ac24b89d4ed"),
    ("basics, smart", "paid 154 stopped 0 lines 1349 bbb85b3ed50a687c"),
    ("signets and filters, smart", "paid 145 stopped 0 lines 1266 04ef8eaade11ab35"),
    ("pain and life, smart", "paid 168 stopped 0 lines 1675 53716e594987c334"),
    ("restricted, smart", "paid 133 stopped 0 lines 1080 1b21b0548939e399"),
    ("extra mana, smart", "paid 158 stopped 0 lines 2353 0a51cb0286a27bc3"),
    ("tripled, smart", "paid 160 stopped 0 lines 1535 fbf59b294382ddde"),
    ("life for black, smart", "paid 158 stopped 0 lines 2335 12cc31a9df720c80"),
    ("big mana, smart", "paid 184 stopped 0 lines 1583 c82a62ba14cb651f"),
    ("equipment, smart", "paid 97 stopped 0 lines 844 a0af0f9608330afc"),
    ("basics, auto", "paid 154 stopped 0 lines 1349 bbb85b3ed50a687c"),
    ("signets and filters, auto", "paid 145 stopped 0 lines 1266 04ef8eaade11ab35"),
    ("pain and life, auto", "paid 168 stopped 0 lines 1675 53716e594987c334"),
    ("restricted, auto", "paid 133 stopped 0 lines 1080 1b21b0548939e399"),
    ("extra mana, auto", "paid 158 stopped 0 lines 2353 5b54fa5d5945cecf"),
    ("tripled, auto", "paid 160 stopped 0 lines 1535 fbf59b294382ddde"),
    ("life for black, auto", "paid 158 stopped 0 lines 2335 12cc31a9df720c80"),
    ("big mana, auto", "paid 184 stopped 0 lines 1583 c82a62ba14cb651f"),
    ("equipment, auto", "paid 97 stopped 0 lines 844 a0af0f9608330afc"),
];

fn same_as_base(rows: Vec<(String, String)>) {
    let mut wrong = 0;
    for (k, v) in &rows {
        if BASE_PAYMENTS.iter().find(|e| e.0 == k).map(|e| e.1) != Some(v.as_str()) {
            wrong += 1;
        }
        println!("    ({k:?}, {v:?}),");
    }
    assert_eq!(
        wrong, 0,
        "existing cards pay differently from cca87159 (or the table is empty)"
    );
}

#[test]
fn existing_cards_pay_as_before_in_whole_games_1() {
    same_as_base((0..6).map(|k| played_game(k, |_| ())).collect());
}

#[test]
fn existing_cards_pay_as_before_in_whole_games_2() {
    same_as_base((6..12).map(|k| played_game(k, |_| ())).collect());
}

#[test]
fn existing_cards_pay_as_before_in_whole_games_3() {
    same_as_base((12..18).map(|k| played_game(k, |_| ())).collect());
}

#[test]
fn existing_cards_pay_as_before_on_boards_automatically() {
    same_as_base((0..BOARDS.len()).map(|b| board_payments(b, 0, |_| ())).collect());
}

#[test]
fn existing_cards_pay_as_before_on_boards_smart() {
    same_as_base((0..BOARDS.len()).map(|b| board_payments(b, 1, |_| ())).collect());
}

#[test]
fn existing_cards_pay_as_before_on_boards_by_hand() {
    same_as_base((0..BOARDS.len()).map(|b| board_payments(b, 2, |_| ())).collect());
}

// ---- the lane's cards ------------------------------------------------------------------------

/// `n` seats, no lands; seat 0's first main phase on turn 3. Libraries of Plains.
fn game_n(n: usize) -> Game {
    game_with(n, "Kinnan, Bonder Prodigy")
}

fn game_with(n: usize, commander: &str) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let cmd: Vec<Vec<usize>> = (0..n).map(|_| vec![cid(commander)]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    g.multi_combat = n > 2;
    g.start_turn(3, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    g
}

/// A permanent for `p`, there since before this turn.
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn puts(g: &mut Game, p: usize, names: &[&str]) -> Vec<ObjId> {
    names.iter().map(|n| put(g, p, n)).collect()
}

fn attach(g: &mut Game, p: usize, aura: &str, to: ObjId) -> ObjId {
    let a = put(g, p, aura);
    let zcc = g.obj(to).zcc;
    g.objects[a.0 as usize].attached_to = Some((to, zcc));
    a
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Whether `name`, put into seat 0's hand of a copy of this game, could be cast.
fn castable(g: &Game, name: &str) -> bool {
    let mut h = g.clone();
    let c = hand(&mut h, 0, name);
    h.legal_actions()
        .iter()
        .any(|a| matches!(*a, Action::Cast(x) | Action::CastX(x, _) | Action::CastModal(x, _) if x == c))
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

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
        let a = if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            f(g)
        };
        act(g, a);
    }
}

fn settle(g: &mut Game) {
    run(g, first);
}

fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => first(g),
    };
    act(g, a);
}

/// Plays on (no attacks or blocks; the first legal answer to anything else) until `done`.
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
        step(g);
    }
}

/// Attacks `q` with `attackers`; stops once they're declared.
fn attack(g: &mut Game, attackers: &[ObjId], q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    for &a in attackers {
        let l = g.legal_actions();
        let want = l
            .iter()
            .copied()
            .find(|x| *x == Action::AttackPlayer(a, q))
            .unwrap_or(Action::Attack(a));
        act(g, want);
    }
    act(g, Action::FinishAttacks);
}

/// Seat 0's floating mana: (ordinary, restricted or with a rider).
fn floating(g: &Game) -> (usize, usize) {
    floating_of(g, 0)
}

fn floating_of(g: &Game, p: usize) -> (usize, usize) {
    (
        g.players[p].pool.len(),
        g.w4cmana.pool.iter().filter(|u| u.player == p).count(),
    )
}

fn tapped(g: &Game, ids: &[ObjId]) -> usize {
    ids.iter().filter(|&&x| g.obj(x).tapped).count()
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
}

/// The five abilities of "one mana of any one color", by color.
const W: usize = 0;
const U: usize = 1;
const B: usize = 2;
const R: usize = 3;
const GREEN: usize = 4;

#[test]
fn every_mana_lane_card_is_supported() {
    for n in bolt_cards::scripts::W4_C_MANA_SCRIPTED {
        supported(n);
    }
    // Parked:
    // Forger's Foundry: [needs:choice] "you may exile that spell instead of putting it into its owner's graveyard as it resolves", linked to the artifact, then casting any number of those cards free
    // Castle Doom: [needs:token=doombot] a 3/3 colorless Robot Villain artifact creature token named Doombot (the land's mana is ready)
}

#[test]
fn restricted_mana_pays_only_for_its_spells_and_goes_first() {
    // Great Hall of the Citadel: two mana of any colors, only for legendary spells.
    let mut g = game_n(2);
    let hall = put(&mut g, 0, "Great Hall of the Citadel");
    let lands = puts(&mut g, 0, &["Swamp", "Forest", "Island"]);
    assert!(can(&g, Action::Activate(hall, 0)));
    act(&mut g, Action::Activate(hall, 0));
    assert_eq!(floating(&g), (0, 2));
    assert_eq!(tapped(&g, &lands), 1, "the {{1}}");
    assert!(g.items.is_empty(), "a mana ability: no stack");
    assert!(castable(&g, "Kinnan, Bonder Prodigy"));
    assert!(
        castable(&g, "Azusa, Lost but Seeking"),
        "{{2}}{{G}}: two from the Hall and a land"
    );
    assert!(
        castable(&g, "Helm of the Host"),
        "{{4}}: two from the Hall and two lands"
    );
    assert!(!castable(&g, "Terrian, World Tyrant"), "five mana");
    assert!(
        !castable(&g, "Alpine Grizzly"),
        "{{2}}{{G}} but not legendary: two lands only"
    );
    assert!(!g.obj(lands[1]).tapped);
    assert!(castable(&g, "Grizzly Bears"), "from the Forest and Island");
    let k = hand(&mut g, 0, "Kinnan, Bonder Prodigy");
    act(&mut g, Action::Cast(k));
    assert_eq!(floating(&g), (0, 0), "the Hall's mana paid both pips");
    assert_eq!(tapped(&g, &lands), 1, "no land was tapped for it");
    settle(&mut g);
    assert_eq!(g.obj(k).zone, Zone::Battlefield);
}

#[test]
fn restricted_mana_empties_with_the_step() {
    let mut g = game_n(2);
    let hall = put(&mut g, 0, "Great Hall of the Citadel");
    put(&mut g, 0, "Swamp");
    act(&mut g, Action::Activate(hall, 0));
    assert_eq!(floating(&g), (0, 2));
    advance(&mut g, |g| g.step != Step::Main1);
    assert_eq!(floating(&g), (0, 0));
}

#[test]
fn uthros_adds_blue_for_each_artifact_at_twelve_counters() {
    let mut g = game_n(2);
    let u = hand(&mut g, 0, "Uthros, Titanic Godcore");
    act(&mut g, Action::PlayLand(u));
    assert!(g.obj(u).tapped, "enters tapped");
    let island = put(&mut g, 0, "Island");
    puts(&mut g, 0, &["Memnite", "Phyrexian Walker", "Sol Ring"]);
    put(&mut g, 1, "Sol Ring");
    let big = put(&mut g, 0, "Quakestrider Ceratops"); // 12/8
    assert!(
        can(&g, Action::ActivateWith(u, 0, big)),
        "station works while it's tapped"
    );
    act(&mut g, Action::ActivateWith(u, 0, big));
    settle(&mut g);
    assert_eq!(g.obj(u).kind_counters, 12);
    assert!(!can(&g, Action::Activate(u, 1)), "it's tapped");
    g.objects[u.0 as usize].tapped = false;
    act(&mut g, Action::Activate(u, 1));
    assert_eq!(floating(&g), (3, 0), "your three artifacts");
    assert!(g.obj(island).tapped && g.obj(u).tapped);
    g.objects[u.0 as usize].tapped = false;
    g.objects[u.0 as usize].kind_counters = 11;
    assert!(!can(&g, Action::Activate(u, 1)), "12+");
}

#[test]
fn woodland_weavemaster_makes_its_power_for_elf_spells_and_abilities() {
    let mut g = game_n(2);
    let w = put(&mut g, 0, "Woodland Weavemaster");
    put(&mut g, 0, "Forest");
    let e = hand(&mut g, 0, "Elvish Warrior"); // {G}{G}
    assert!(!can(&g, Action::Cast(e)));
    act(&mut g, Action::Activate(w, GREEN));
    assert_eq!(floating(&g), (0, 1));
    assert!(!castable(&g, "Grizzly Bears"), "not an Elf");
    act(&mut g, Action::Cast(e));
    settle(&mut g);
    assert_eq!((g.power(w), g.toughness(w)), (2, 3), "another Elf entered");
    g.objects[w.0 as usize].tapped = false;
    let shaman = put(&mut g, 0, "Fauna Shaman"); // {G}, {T}, Discard a creature card
    let fodder = hand(&mut g, 0, "Grizzly Bears");
    assert!(!can(&g, Action::ActivateWith(shaman, 0, fodder)));
    act(&mut g, Action::Activate(w, GREEN));
    assert_eq!(floating(&g), (0, 2), "X is its power now");
    assert!(
        can(&g, Action::ActivateWith(shaman, 0, fodder)),
        "an Elf source's ability"
    );
    act(&mut g, Action::ActivateWith(shaman, 0, fodder));
    assert_eq!(floating(&g), (0, 1));
}

#[test]
fn mana_reflection_doubles_what_its_controller_taps() {
    let mut g = game_n(2);
    put(&mut g, 0, "Mana Reflection");
    let f = put(&mut g, 0, "Forest");
    assert!(castable(&g, "Grizzly Bears"));
    assert!(!castable(&g, "Alpine Grizzly"));
    let e = hand(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::Cast(e));
    assert!(g.obj(f).tapped);
    assert_eq!(floating(&g), (1, 0), "the second {{G}} floats");
    settle(&mut g);
    // Two multiply; the opponent's Forest isn't doubled.
    let mut g = game_n(2);
    puts(&mut g, 0, &["Mana Reflection", "Mana Reflection", "Forest"]);
    assert!(castable(&g, "Ordinary Bear"), "{{3}}{{G}} from one Forest");
    assert!(!castable(&g, "Gigantosaurus"));
    let theirs = put(&mut g, 1, "Forest");
    g.manual_mana = [true; MAX_SEATS];
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::TapForMana(theirs, 4));
    assert_eq!(floating_of(&g, 1), (1, 0));
}

#[test]
fn mana_reflection_makes_twice_as_much_of_the_same_mana() {
    let mut g = game_n(2);
    put(&mut g, 0, "Mana Reflection");
    let vents = put(&mut g, 0, "Steam Vents");
    assert!(castable(&g, "Kami of the Crescent Moon"), "{{U}}{{U}}");
    assert!(castable(&g, "Moria Marauder"), "{{R}}{{R}}");
    assert!(
        !castable(&g, "Third Path Iconoclast"),
        "never {{U}}{{R}} from one tap"
    );
    put(&mut g, 0, "Island");
    assert!(castable(&g, "Third Path Iconoclast"));
    let c = hand(&mut g, 0, "Third Path Iconoclast");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert!(g.obj(vents).tapped);
    let red = g.players[0]
        .pool
        .iter()
        .filter(|m| m.colors[R] && !m.colors[U])
        .count();
    let blue = g.players[0]
        .pool
        .iter()
        .filter(|m| m.colors[U] && !m.colors[R])
        .count();
    assert_eq!((red, blue), (1, 1), "one of each left, of what each land made");
}

#[test]
fn mana_reflection_doubles_an_activated_mana_ability() {
    let mut g = game_n(2);
    puts(&mut g, 0, &["Mana Reflection", "Swamp"]);
    let hall = put(&mut g, 0, "Great Hall of the Citadel");
    act(&mut g, Action::Activate(hall, 0));
    assert_eq!(
        floating(&g),
        (1, 4),
        "the restriction holds for all of it; a Swamp's second {{B}} floats"
    );
    // Nothing is tapped for this one: not doubled.
    let mut g = game_n(2);
    put(&mut g, 0, "Mana Reflection");
    let t = put(&mut g, 0, "Cryptic Trilobite");
    g.objects[t.0 as usize].counters = 2;
    act(&mut g, Action::Activate(t, 0));
    assert_eq!(floating(&g), (0, 2));
}

#[test]
fn turtle_lair_pays_any_color_for_ninjas_and_turtles() {
    let mut g = game_n(2);
    let lair = put(&mut g, 0, "Turtle Lair");
    assert!(castable(&g, "Aegis Turtle"), "{{U}} from the Lair");
    assert!(castable(&g, "Fang of Shigeki"), "{{G}} Ninja");
    assert!(!castable(&g, "Kraken Hatchling"));
    assert!(castable(&g, "Sol Ring"), "its {{C}} pays for anything");
    let more = puts(&mut g, 0, &["Island", "Swamp"]);
    let t = hand(&mut g, 0, "Aegis Turtle");
    act(&mut g, Action::Cast(t));
    assert!(
        g.obj(lair).tapped && tapped(&g, &more) == 0,
        "the mana that's only good for this goes first"
    );
    settle(&mut g);
    let other = put(&mut g, 1, "Grizzly Bears");
    g.objects[lair.0 as usize].tapped = false;
    put(&mut g, 0, "Plains");
    act(&mut g, Action::Activate(lair, 0));
    assert!(can(&g, Action::Target(obj(t))) && !can(&g, Action::Target(obj(other))));
    act(&mut g, Action::Target(obj(t)));
    settle(&mut g);
    assert!(g.keywords(t).has(Keywords::UNBLOCKABLE));
    advance(&mut g, |g| g.turn == 4);
    assert!(!g.keywords(t).has(Keywords::UNBLOCKABLE), "this turn only");
}

#[test]
fn jegantha_makes_one_of_each_color_never_generic() {
    let mut g = game_n(2);
    let j = put(&mut g, 0, "Jegantha, the Wellspring");
    act(&mut g, Action::Activate(j, 0));
    assert_eq!(floating(&g), (0, 5));
    assert!(castable(&g, "Fusion Elemental"), "{{W}}{{U}}{{B}}{{R}}{{G}}");
    assert!(castable(&g, "Third Path Iconoclast"));
    assert!(!castable(&g, "Moria Marauder"), "one {{R}} only");
    assert!(!castable(&g, "Sol Ring"), "generic costs");
    assert!(!castable(&g, "Grizzly Bears"));
    let plains = put(&mut g, 0, "Plains");
    assert!(castable(&g, "Grizzly Bears"), "the {{1}} from a land");
    let b = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(b));
    assert!(g.obj(plains).tapped);
    assert_eq!(floating(&g), (0, 4));
}

#[test]
fn overgrowth_gives_the_lands_controller_mana_without_the_stack() {
    // Four seats: seat 2's Overgrowth on seat 0's Mountain.
    let mut g = game_n(4);
    let m = put(&mut g, 0, "Mountain");
    attach(&mut g, 2, "Overgrowth", m);
    assert!(castable(&g, "Elvish Warrior"), "{{G}}{{G}}");
    assert!(castable(&g, "Alpine Grizzly"), "{{2}}{{G}}");
    assert!(!castable(&g, "Terrian, World Tyrant"));
    let e = hand(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::Cast(e));
    assert!(g.obj(m).tapped);
    assert_eq!(g.items.len(), 1, "only the spell: no trigger on the stack");
    assert_eq!(
        (floating(&g), floating_of(&g, 2)),
        ((2, 0), (0, 0)),
        "{{R}} and a {{G}} stay with seat 0"
    );
    settle(&mut g);
    // By hand: {R} and {G}{G}, each of its own color.
    let mut g = game_n(4);
    g.manual_mana = [true; MAX_SEATS];
    let m = put(&mut g, 0, "Mountain");
    attach(&mut g, 2, "Overgrowth", m);
    attach(&mut g, 0, "Overgrowth", m);
    act(&mut g, Action::TapForMana(m, 3));
    let of = |k: usize| g.players[0].pool.iter().filter(|p| p.colors[k]).count();
    assert_eq!((of(R), of(GREEN), g.players[0].pool.len()), (1, 4, 5));
    assert!(g.items.is_empty() && g.triggered.is_empty());
}

#[test]
fn overgrowths_mana_is_not_the_lands() {
    // On a pain land: green from the Aura hurts nobody.
    let mut g = game_n(2);
    let k = put(&mut g, 0, "Karplusan Forest");
    attach(&mut g, 0, "Overgrowth", k);
    let e = hand(&mut g, 0, "Elvish Warrior");
    act(&mut g, Action::Cast(e));
    assert_eq!(g.players[0].life, 40);
    assert_eq!(floating(&g), (1, 0));
    // On a land whose own mana is for creature spells only.
    let mut g = game_n(2);
    let z = put(&mut g, 0, "Ancient Ziggurat");
    attach(&mut g, 0, "Overgrowth", z);
    assert!(castable(&g, "Alpine Grizzly"));
    assert!(castable(&g, "Rampant Growth"), "{{1}}{{G}} from the Aura's mana");
    assert!(!castable(&g, "Cultivate"), "{{2}}{{G}} needs the land's own");
}

#[test]
fn dawns_reflection_adds_two_of_any_colors() {
    let mut g = game_n(4);
    let f = put(&mut g, 0, "Forest");
    attach(&mut g, 2, "Dawn's Reflection", f);
    for c in [
        "Third Path Iconoclast",
        "Alpine Grizzly",
        "Kalakscion, Hunger Tyrant",
        "Ancient Crab",
    ] {
        assert!(castable(&g, c), "{c}");
    }
    assert!(!castable(&g, "Fusion Elemental"));
    let c = hand(&mut g, 0, "Third Path Iconoclast");
    act(&mut g, Action::Cast(c));
    assert_eq!(floating(&g), (1, 0));
    // Enchanting a land is the spell's own target.
    let mut g = game_n(4);
    puts(&mut g, 0, &["Forest", "Forest", "Forest", "Forest"]);
    let far = put(&mut g, 2, "Island");
    let bear = put(&mut g, 2, "Grizzly Bears");
    let d = hand(&mut g, 0, "Dawn's Reflection");
    act(&mut g, Action::Cast(d));
    assert!(can(&g, Action::Target(obj(far))) && !can(&g, Action::Target(obj(bear))));
    act(&mut g, Action::Target(obj(far)));
    settle(&mut g);
    assert_eq!(g.obj(d).attached_to.map(|a| a.0), Some(far));
}

#[test]
fn voldaren_estate_pays_life_only_when_its_color_is_needed() {
    let mut g = game_n(2);
    puts(&mut g, 0, &["Voldaren Estate", "Swamp", "Swamp"]);
    let v = hand(&mut g, 0, "Vampire Nighthawk");
    act(&mut g, Action::Cast(v));
    assert_eq!(g.players[0].life, 40, "two Swamps make the {{B}}{{B}}");
    settle(&mut g);
    let mut g = game_n(2);
    puts(&mut g, 0, &["Voldaren Estate", "Plains", "Swamp"]);
    assert!(!castable(&g, "Phyrexian Arena"), "{{1}}{{B}}{{B}}, no Vampire");
    let v = hand(&mut g, 0, "Vampire Nighthawk");
    act(&mut g, Action::Cast(v));
    assert_eq!(g.players[0].life, 39);
    settle(&mut g);
    // The Blood ability costs {1} less for each Vampire.
    let mut g = game_n(2);
    let e = put(&mut g, 0, "Voldaren Estate");
    puts(&mut g, 0, &["Plains", "Plains", "Plains", "Plains"]);
    assert!(!can(&g, Action::Activate(e, 0)));
    puts(&mut g, 0, &["Vampire Nighthawk"]);
    act(&mut g, Action::Activate(e, 0));
    settle(&mut g);
    assert_eq!(named(&g, 0, "Blood").len(), 1);
}

#[test]
fn master_of_dark_rites_turns_a_creature_into_black_mana() {
    let mut g = game_n(2);
    let m = put(&mut g, 0, "Master of Dark Rites");
    assert!(
        !g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::ActivateWith(x, ..) if *x == m)),
        "another creature"
    );
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(m, 0, b));
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(floating(&g), (0, 3));
    assert!(
        castable(&g, "Vampire Nighthawk") && castable(&g, "Abyssal Harvester"),
        "Vampire, Demon"
    );
    assert!(!castable(&g, "Phyrexian Arena") && !castable(&g, "Sol Ring"));
}

#[test]
fn neheb_discards_draws_and_keeps_the_mana_until_end_of_turn() {
    let mut g = game_n(4);
    let n = put(&mut g, 0, "Neheb, Dreadhorde Champion");
    let cards: Vec<ObjId> = (0..3).map(|_| hand(&mut g, 0, "Grizzly Bears")).collect();
    attack(&mut g, &[n], 2);
    while g.decision.is_none() {
        step(&mut g);
    }
    assert_eq!(g.players[2].life, 35);
    act(&mut g, Action::Discard(cards[0]));
    act(&mut g, Action::Discard(cards[1]));
    act(&mut g, Action::No);
    assert_eq!(
        cards
            .iter()
            .filter(|&&c| g.obj(c).zone == Zone::Graveyard)
            .count(),
        2
    );
    assert_eq!(g.players[0].pool.len(), 2);
    assert!(g.players[0].pool.iter().all(|m| m.colors[R]));
    let plains = g.players[0]
        .hand
        .iter()
        .filter(|&&c| g.def_of(c).name == "Plains")
        .count();
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[0].pool.len(), 2, "kept as steps and phases end");
    assert!(plains >= 2, "drew two");
    let s = hand(&mut g, 0, "Moria Marauder");
    assert!(can(&g, Action::Cast(s)));
    advance(&mut g, |g| g.step == Step::End);
    assert_eq!(g.players[0].pool.len(), 2);
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Upkeep);
    assert_eq!(g.players[0].pool.len(), 0);
}

#[test]
fn freya_pays_for_equipment_and_equipping_only() {
    let mut g = game_n(2);
    let f = put(&mut g, 0, "Freya Crescent");
    assert!(g.keywords(f).has(Keywords::FLYING), "your turn");
    assert!(!castable(&g, "Lightning Bolt") && !castable(&g, "Sol Ring"));
    let m = put(&mut g, 0, "Mountain");
    assert!(castable(&g, "Swiftfoot Boots"), "{{2}}");
    assert!(!castable(&g, "Arcane Signet"));
    let boots = put(&mut g, 0, "Swiftfoot Boots");
    act(&mut g, Action::Activate(boots, 0));
    act(&mut g, Action::Target(obj(f)));
    assert!(g.obj(f).tapped && !g.obj(m).tapped, "her mana first");
    settle(&mut g);
    advance(&mut g, |g| g.turn == 4);
    assert!(!g.keywords(f).has(Keywords::FLYING));
}

#[test]
fn pyromancers_goggles_copy_the_red_spell_their_mana_paid_for() {
    let mut g = game_n(4);
    let go = put(&mut g, 0, "Pyromancer's Goggles");
    act(&mut g, Action::Activate(go, 0));
    assert_eq!(floating(&g), (0, 1));
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Target(Target::Player(1)));
    assert_eq!(floating(&g), (0, 0));
    assert_eq!(g.items.len(), 2, "the Bolt and the trigger");
    run(&mut g, |g| {
        if can(g, Action::Target(Target::Player(2))) {
            Action::Target(Target::Player(2))
        } else {
            first(g)
        }
    });
    assert_eq!(
        (0..4).map(|p| g.players[p].life).collect::<Vec<_>>(),
        [40, 37, 37, 40]
    );
    // On anything else it's plain red mana.
    let mut g = game_n(4);
    let go = put(&mut g, 0, "Pyromancer's Goggles");
    act(&mut g, Action::Activate(go, 0));
    let s = hand(&mut g, 0, "Sol Ring");
    act(&mut g, Action::Cast(s));
    assert_eq!((g.items.len(), floating(&g)), (1, (0, 0)));
}

#[test]
fn goggles_mana_is_spent_after_ordinary_floating_mana_when_it_does_nothing() {
    let mut g = game_n(2);
    g.manual_mana = [true; MAX_SEATS];
    let go = put(&mut g, 0, "Pyromancer's Goggles");
    let m = put(&mut g, 0, "Mountain");
    act(&mut g, Action::Activate(go, 0));
    act(&mut g, Action::TapForMana(m, 3));
    let d = hand(&mut g, 0, "Dwarven Trader");
    act(&mut g, Action::Cast(d));
    assert_eq!(
        floating(&g),
        (0, 1),
        "the Goggles' mana is still there for a red instant or sorcery"
    );
    settle(&mut g);
    // For a Bolt it goes first.
    let mut g = game_n(2);
    g.manual_mana = [true; MAX_SEATS];
    let go = put(&mut g, 0, "Pyromancer's Goggles");
    let m = put(&mut g, 0, "Mountain");
    act(&mut g, Action::Activate(go, 0));
    act(&mut g, Action::TapForMana(m, 3));
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Target(Target::Player(1)));
    assert_eq!((floating(&g), g.items.len()), ((1, 0), 2));
}

#[test]
fn two_goggles_mana_on_one_spell_copy_it_twice() {
    let mut g = game_n(2);
    let a = put(&mut g, 0, "Pyromancer's Goggles");
    put(&mut g, 0, "Mana Reflection");
    act(&mut g, Action::Activate(a, 0));
    assert_eq!(floating(&g), (0, 2));
    let s = hand(&mut g, 0, "Scorching Shot"); // {R}{R}: 5 damage to target creature
    let t = put(&mut g, 1, "Gigantosaurus"); // 10/10
    act(&mut g, Action::Cast(s));
    act(&mut g, Action::Target(obj(t)));
    assert_eq!(g.items.len(), 3, "a trigger for each mana (CR 106.6a)");
    settle(&mut g);
    assert_eq!(g.obj(t).zone, Zone::Graveyard);
}

#[test]
fn gallifrey_council_chamber_pays_for_time_lords_and_aliens() {
    let mut g = game_n(2);
    let l = hand(&mut g, 0, "Gallifrey Council Chamber");
    act(&mut g, Action::PlayLand(l));
    let mut asked = false;
    run(&mut g, |g| {
        asked = true;
        first(g)
    });
    assert!(asked, "surveil 1");
    put(&mut g, 0, "Plains");
    assert!(castable(&g, "Susan Foreman"), "{{1}}{{G}} Time Lord");
    assert!(castable(&g, "Memory Worm"), "{{1}}{{R}} Alien");
    assert!(!castable(&g, "Grizzly Bears"));
}

#[test]
fn troyan_pays_for_big_and_x_spells() {
    let mut g = game_n(2);
    let t = put(&mut g, 0, "Troyan, Gutsy Explorer");
    act(&mut g, Action::Activate(t, 0));
    assert_eq!(floating(&g), (0, 2));
    assert!(!castable(&g, "Llanowar Elves") && !castable(&g, "Grizzly Bears"));
    assert!(castable(&g, "Wildwood Scourge"), "{{X}}{{G}}");
    let x = hand(&mut g, 0, "Wildwood Scourge");
    let most = g.legal_actions().into_iter().filter_map(|a| match a {
        Action::CastX(c, n) if c == x => Some(n),
        _ => None,
    });
    assert_eq!(most.max(), Some(1), "the {{U}} into X");
    puts(&mut g, 0, &["Plains", "Plains", "Plains"]);
    assert!(!castable(&g, "Ambling Stormshell"), "{{3}}{{U}}{{U}}: one {{U}}");
    assert!(!castable(&g, "Yargle, Glutton of Urborg"));
    assert!(castable(&g, "Mulldrifter"), "{{4}}{{U}}, mana value 5");
    let mut g = game_n(2);
    let t = put(&mut g, 0, "Troyan, Gutsy Explorer");
    put(&mut g, 0, "Island");
    let (h, gy) = (g.players[0].hand.len(), g.players[0].graveyard.len());
    act(&mut g, Action::Activate(t, 1));
    settle(&mut g);
    assert_eq!(
        (g.players[0].hand.len(), g.players[0].graveyard.len()),
        (h, gy + 1)
    );
}

#[test]
fn seance_board_counts_turns_with_a_death() {
    let mut g = game_n(4);
    let s = put(&mut g, 0, "Séance Board");
    let kill = |g: &mut Game, p: usize| {
        let b = put(g, p, "Grizzly Bears");
        g.objects[b.0 as usize].damage = 5;
    };
    kill(&mut g, 2);
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
    assert_eq!(g.obj(s).kind_counters, 1);
    advance(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
    assert_eq!(g.obj(s).kind_counters, 1, "nothing died in turn 4");
    kill(&mut g, 1);
    advance(&mut g, |g| g.turn == 7 && g.step == Step::Main1);
    assert_eq!(g.obj(s).kind_counters, 2, "each end step, an opponent's too");
    assert_eq!(g.active, 0);
    act(&mut g, Action::Activate(s, U));
    assert_eq!(floating(&g), (0, 2));
    assert!(castable(&g, "Spectral Sailor"));
    assert!(castable(&g, "Erdwal Illuminator"), "a Spirit");
    assert!(!castable(&g, "Maritime Guard") && !castable(&g, "Kraken Hatchling"));
    assert!(castable(&g, "Opt"));
}

#[test]
fn untaidake_pays_two_life_for_legendary_spells() {
    let mut g = game_n(2);
    let u = hand(&mut g, 0, "Untaidake, the Cloud Keeper");
    act(&mut g, Action::PlayLand(u));
    assert!(g.obj(u).tapped);
    g.objects[u.0 as usize].tapped = false;
    put(&mut g, 0, "Forest");
    act(&mut g, Action::Activate(u, 0));
    assert_eq!((g.players[0].life, floating(&g)), (38, (0, 2)));
    assert!(castable(&g, "Azusa, Lost but Seeking") && !castable(&g, "Alpine Grizzly"));
    assert!(!castable(&g, "Kinnan, Bonder Prodigy"), "{{C}} isn't {{U}}");
}

#[test]
fn study_hall_scries_when_its_mana_casts_your_commander() {
    let scry = |g: &Game| match &g.decision {
        Some(Decision::Scry { cards, .. }) => cards.len(),
        _ => 0,
    };
    let mut g = game_n(4);
    let hall = put(&mut g, 0, "Study Hall");
    let lands = puts(&mut g, 0, &["Island", "Forest"]);
    let kinnan = *g.command.iter().find(|&&c| g.obj(c).owner == 0).unwrap();
    act(&mut g, Action::Activate(hall, 0));
    assert_eq!((floating(&g), tapped(&g, &lands)), ((0, 1), 1));
    let cast = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::Cast(c) if c == kinnan))
        .expect("the commander");
    act(&mut g, cast);
    assert_eq!(g.items.len(), 2, "the trigger");
    while g.decision.is_none() {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(scry(&g), 1, "cast once from the command zone");
    settle(&mut g);
    // Another player's spell, or yours that isn't the commander: no scry.
    let mut g = game_n(4);
    let hall = put(&mut g, 0, "Study Hall");
    put(&mut g, 0, "Island");
    act(&mut g, Action::Activate(hall, 0));
    let e = hand(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::Cast(e));
    assert_eq!((g.items.len(), floating(&g)), (1, (0, 0)));
    settle(&mut g);
    // Paid automatically, the ability is the same one.
    let mut g = game_n(4);
    puts(&mut g, 0, &["Study Hall", "Island", "Island"]);
    let kinnan = *g.command.iter().find(|&&c| g.obj(c).owner == 0).unwrap();
    g.objects[kinnan.0 as usize].command_zone_casts = 0;
    act(&mut g, Action::Cast(kinnan));
    assert_eq!(g.items.len(), 2);
    settle(&mut g);
}

#[test]
fn generator_servants_mana_gives_a_creature_haste() {
    let mut g = game_n(2);
    let s = put(&mut g, 0, "Generator Servant");
    put(&mut g, 0, "Forest");
    act(&mut g, Action::Activate(s, 0));
    assert_eq!((g.obj(s).zone, floating(&g)), (Zone::Graveyard, (0, 2)));
    let b = hand(&mut g, 0, "Alpine Grizzly");
    act(&mut g, Action::Cast(b));
    settle(&mut g);
    assert!(g.keywords(b).has(Keywords::HASTE));
    advance(&mut g, |g| g.turn == 4);
    assert!(!g.keywords(b).has(Keywords::HASTE), "until end of turn");
    let mut g = game_n(2);
    let s = put(&mut g, 0, "Generator Servant");
    act(&mut g, Action::Activate(s, 0));
    let r = hand(&mut g, 0, "Arcane Signet");
    act(&mut g, Action::Cast(r));
    settle(&mut g);
    assert_eq!(g.obj(r).zone, Zone::Battlefield, "it pays for anything");
}

#[test]
fn victory_chimes_gives_mana_to_a_player_of_your_choice() {
    let mut g = game_n(4);
    let c = put(&mut g, 0, "Victory Chimes");
    assert!(castable(&g, "Sol Ring"), "yours, automatically");
    act(&mut g, Action::Activate(c, 0));
    let l = g.legal_actions();
    assert_eq!(l.len(), 4, "any player: {l:?}");
    act(&mut g, Action::ChoosePlayer(2));
    assert_eq!((floating_of(&g, 0), floating_of(&g, 2)), ((0, 0), (1, 0)));
    assert_eq!(g.pending, Pending::Priority(0), "a mana ability");
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Upkeep);
    assert!(!g.obj(c).tapped, "untapped in another player's untap step");
}

#[test]
fn white_lotus_hideout_pays_for_shrines_and_filters() {
    let mut g = game_n(2);
    puts(&mut g, 0, &["White Lotus Hideout"]);
    put(&mut g, 0, "Plains");
    assert!(castable(&g, "Go-Shintai of Boundless Vigor"), "{{1}}{{G}} Shrine");
    assert!(!castable(&g, "Grizzly Bears"));
    assert!(castable(&g, "Llanowar Elves"), "{{1}}, {{T}}: any color");
}

#[test]
fn artifact_and_ability_restrictions() {
    // Purple Dragon Punks and Guidelight Optimizer: artifact spells, or any ability.
    for (who, land) in [
        ("Purple Dragon Punks", "Mountain"),
        ("Guidelight Optimizer", "Island"),
    ] {
        let mut g = game_n(2);
        put(&mut g, 0, who);
        put(&mut g, 0, land);
        assert!(castable(&g, "Arcane Signet"), "{who}");
        assert!(
            !castable(&g, "Moria Marauder") && !castable(&g, "Maritime Guard"),
            "{who}"
        );
        let s = put(&mut g, 0, "Afterthought Sentry"); // {2}: flying
        assert!(can(&g, Action::Activate(s, 0)), "{who}");
    }
    // Steelswarm Operator: {U} for artifact spells, {U}{U} for artifacts' abilities.
    let mut g = game_n(2);
    let op = put(&mut g, 0, "Steelswarm Operator");
    assert!(castable(&g, "Sol Ring") && !castable(&g, "Kraken Hatchling"));
    let s = put(&mut g, 0, "Afterthought Sentry");
    act(&mut g, Action::Activate(op, 0));
    assert!(can(&g, Action::Activate(s, 0)) && !castable(&g, "Arcane Signet"));
    act(&mut g, Action::Activate(s, 0));
    assert_eq!(floating(&g), (0, 0));
}

#[test]
fn obsidian_obelisk_pays_for_multicolored_spells() {
    let mut g = game_n(2);
    put(&mut g, 0, "Obsidian Obelisk");
    put(&mut g, 0, "Island");
    assert!(castable(&g, "Third Path Iconoclast"));
    assert!(!castable(&g, "Moria Marauder") && !castable(&g, "Kami of the Crescent Moon"));
    let o = hand(&mut g, 0, "Obsidian Obelisk");
    act(&mut g, Action::Cast(o));
    settle(&mut g);
    assert!(g.obj(o).tapped, "enters tapped");
}

#[test]
fn instant_and_sorcery_mana() {
    // Cormela: {1}, {T}: {U}{B}{R}; her death returns a card.
    let mut g = game_n(2);
    let c = put(&mut g, 0, "Cormela, Glamour Thief");
    put(&mut g, 0, "Plains");
    act(&mut g, Action::Activate(c, 0));
    assert_eq!(floating(&g), (0, 3));
    assert!(castable(&g, "Glacial Dragonhunt") && !castable(&g, "Third Path Iconoclast"));
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Graveyard);
    let bear = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
    g.objects[c.0 as usize].damage = 9;
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert!(can(&g, Action::Target(obj(bolt))) && !can(&g, Action::Target(obj(bear))));
    act(&mut g, Action::Target(obj(bolt)));
    settle(&mut g);
    assert_eq!(g.obj(bolt).zone, Zone::Hand);
    // Hydro-Channeler.
    let mut g = game_n(2);
    let h = put(&mut g, 0, "Hydro-Channeler");
    assert!(castable(&g, "Opt") && !castable(&g, "Kraken Hatchling"));
    put(&mut g, 0, "Plains");
    act(&mut g, Action::Activate(h, 0));
    assert!(castable(&g, "Lightning Bolt") && !castable(&g, "Dwarven Trader"));
    // Abstract Paintmage: each of your first main phases.
    let mut g = game_n(4);
    put(&mut g, 0, "Abstract Paintmage");
    advance(&mut g, |g| {
        g.turn == 4 && g.step == Step::Main1 && g.items.is_empty()
    });
    assert_eq!(
        (floating(&g), floating_of(&g, 1)),
        ((0, 0), (0, 0)),
        "not on an opponent's turn"
    );
    advance(&mut g, |g| {
        g.turn == 7 && g.step == Step::Main1 && g.items.is_empty() && !g.w4cmana.pool.is_empty()
    });
    assert_eq!(floating(&g), (0, 2));
    assert!(castable(&g, "Glacial Dragonhunt") && !castable(&g, "Third Path Iconoclast"));
}

#[test]
fn hermitic_herbalist_makes_two_for_lessons() {
    let mut g = game_n(2);
    let h = put(&mut g, 0, "Hermitic Herbalist");
    assert!(castable(&g, "Lightning Bolt"), "one of any color for anything");
    act(&mut g, Action::Activate(h, 0));
    assert_eq!(floating(&g), (0, 2));
    assert!(!castable(&g, "Lightning Bolt"));
}

#[test]
fn thieving_varmint_pays_for_spells_you_dont_own() {
    let mut g = game_n(4);
    let v = put(&mut g, 0, "Thieving Varmint");
    act(&mut g, Action::Activate(v, R));
    assert_eq!((g.players[0].life, floating(&g)), (39, (0, 2)));
    assert!(!castable(&g, "Lightning Bolt"));
    let theirs = g.add_card(2, cid("Lightning Bolt"), Zone::Exile);
    g.objects[theirs.0 as usize].playable = Some((0, g.turn));
    assert!(can(&g, Action::Cast(theirs)), "a card seat 2 owns");
}

#[test]
fn pillar_of_origins_pays_for_creatures_of_its_type() {
    let mut g = game_n(2);
    let p = put(&mut g, 0, "Pillar of Origins");
    g.objects[p.0 as usize].chosen_type = Some("Elf".into());
    assert!(castable(&g, "Llanowar Elves"));
    assert!(
        !castable(&g, "Kraken Hatchling") && !castable(&g, "Sol Ring") && !castable(&g, "Lightning Bolt")
    );
}

#[test]
fn shang_chi_pays_for_creatures_abilities_and_hastens_them() {
    let mut g = game_n(2);
    let s = put(&mut g, 0, "Shang-Chi, Master of Kung Fu");
    let new = g.add_card(0, cid("Llanowar Elves"), Zone::Battlefield);
    g.objects[new.0 as usize].since_turn = g.turn;
    assert!(!castable(&g, "Kraken Hatchling") && !castable(&g, "Dwarven Trader"));
    assert!(
        castable(&g, "Fang of Shigeki"),
        "the new Elves tap as though they had haste"
    );
    act(&mut g, Action::Activate(s, R));
    let sower = put(&mut g, 0, "Afterthought Sentry");
    assert!(can(&g, Action::Activate(sower, 0)));
    assert!(!castable(&g, "Moria Marauder"));
}

#[test]
fn cryptic_trilobite_trades_counters_for_ability_mana() {
    let mut g = game_n(2);
    puts(&mut g, 0, &["Island"; 4]);
    let t = hand(&mut g, 0, "Cryptic Trilobite");
    act(&mut g, Action::CastX(t, 2));
    settle(&mut g);
    assert_eq!(g.obj(t).counters, 2);
    let s = put(&mut g, 0, "Afterthought Sentry");
    act(&mut g, Action::Activate(t, 0));
    assert_eq!((g.obj(t).counters, floating(&g)), (1, (0, 2)));
    assert!(!castable(&g, "Sol Ring"));
    act(&mut g, Action::Activate(s, 0));
    assert_eq!(floating(&g), (0, 0));
}

#[test]
fn gideons_memorial_pays_for_planeswalkers() {
    let mut g = game_n(2);
    put(&mut g, 0, "Gideon's Memorial");
    puts(&mut g, 0, &["Forest", "Forest", "Plains", "Plains"]);
    assert!(castable(&g, "Nissa, Who Shakes the World"), "{{3}}{{G}}{{G}}");
    assert!(
        !castable(&g, "Terrian, World Tyrant"),
        "{{2}}{{G}}{{G}}{{G}} creature"
    );
    let m = hand(&mut g, 0, "Gideon's Memorial");
    assert!(
        !g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Activate(x, _) if *x == m)),
        "no attackers"
    );
    let a = put(&mut g, 0, "Savannah Lions");
    attack(&mut g, &[a], 1);
    let n = g
        .legal_actions()
        .into_iter()
        .find(|x| matches!(x, Action::Activate(y, _) if *y == m))
        .expect("from hand");
    act(&mut g, n);
    act(&mut g, Action::Target(obj(a)));
    settle(&mut g);
    assert_eq!((g.obj(m).zone, g.obj(a).zone), (Zone::Graveyard, Zone::Graveyard));
}

#[test]
fn mana_kept_until_end_of_turn_from_attacks_and_damage() {
    let mut g = game_n(4);
    let q = put(&mut g, 0, "Qo'noS Quartermaster");
    attack(&mut g, &[q], 2);
    settle(&mut g);
    assert_eq!(floating(&g), (1, 0));
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(floating(&g), (1, 0));
    assert!(castable(&g, "Llanowar Elves") && castable(&g, "Kraken Hatchling"));
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Upkeep);
    assert_eq!(floating(&g), (0, 0));
    // Colossal Plow, crewed by a 12/8.
    let mut g = game_n(4);
    let p = put(&mut g, 0, "Colossal Plow");
    put(&mut g, 0, "Quakestrider Ceratops");
    let crew = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::ActivateWith(x, 0, _) if *x == p))
        .expect("crew 6");
    act(&mut g, crew);
    settle(&mut g);
    attack(&mut g, &[p], 2);
    settle(&mut g);
    assert_eq!((floating(&g), g.players[0].life), ((3, 0), 43));
    // Raphael: that much {R}.
    let mut g = game_n(2);
    let r = put(&mut g, 0, "Raphael, Ninja Destroyer");
    put(&mut g, 0, "Mountain");
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Target(obj(r)));
    settle(&mut g);
    assert_eq!(floating(&g), (3, 0));
    assert!(g.players[0].pool.iter().all(|m| m.colors[R]));
    advance(&mut g, |g| g.step == Step::End);
    assert_eq!(floating(&g), (3, 0));
}

/// Random games full of this lane's cards: every action offered can really be taken (nothing
/// offered that can't be paid), in every state along the way.
fn all_offers_hold(k: u64) {
    let seats = [2, 4][k as usize % 2];
    let mut t = Trace::new(9000 + k);
    let mine = bolt_cards::scripts::W4_C_MANA_SCRIPTED;
    let decks: Vec<Vec<usize>> = (0..seats)
        .map(|_| {
            let mut d: Vec<usize> = (0..45).map(|_| cid(mine[t.next(mine.len())])).collect();
            d.extend((0..20).map(|_| cid(SPELLS[t.next(SPELLS.len())])));
            d.extend((0..34).map(|i| cid(BASICS[i % 5])));
            d
        })
        .collect();
    let mut g = commander_game(seats, 300 + k, &decks);
    g.auto_pass = false;
    g.multi_combat = seats > 2;
    g.smart_pay = k % 4 >= 2;
    g.manual_mana = [k % 3 == 1; MAX_SEATS];
    for p in 0..seats {
        for n in 0..4 {
            put(&mut g, p, BASICS[(n + p) % 5]);
            put(&mut g, p, mine[t.next(mine.len())]);
        }
    }
    for _ in 0..350 {
        if g.is_over() {
            break;
        }
        let legal = g.legal_actions();
        for &a in &legal {
            if matches!(a, Action::Target(_) | Action::PassPriority) {
                continue;
            }
            assert!(g.clone().apply(a).is_ok(), "offered but refused: {a:?}");
        }
        let busy: Vec<Action> = legal
            .iter()
            .copied()
            .filter(|a| !matches!(a, Action::PassPriority | Action::Mulligan))
            .collect();
        let a = if !busy.is_empty() && t.next(100) < 80 {
            busy[t.next(busy.len())]
        } else {
            legal[t.next(legal.len())]
        };
        g.apply(a).unwrap();
    }
}

#[test]
fn every_action_offered_with_these_cards_can_be_paid_1() {
    (0..5).for_each(all_offers_hold);
}

#[test]
fn every_action_offered_with_these_cards_can_be_paid_2() {
    (5..10).for_each(all_offers_hold);
}

// ---- a count of its own ----------------------------------------------------------------------

/// What one mana may pay for, for the test's own count.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Only {
    Anything,
    Subtypes(&'static [&'static str]),
    Legendary,
    Multicolored,
    NotGeneric,
}

type Unit = (usize, Only); // (0-4 a color, 5 colorless; what for)

fn may(only: Only, g: &Game, card: ObjId) -> bool {
    let d = g.def_of(card);
    match only {
        Only::Anything | Only::NotGeneric => true,
        Only::Subtypes(s) => d.subtypes.iter().any(|x| s.contains(&x.as_str())),
        Only::Legendary => d.types.legendary,
        Only::Multicolored => d.colors.iter().filter(|&&c| c).count() > 1,
    }
}

/// Whether `units` pay `pips` (a count per type) and `generic`, trying everything.
fn pays(units: &[Unit], pips: [u8; 6], generic: u8) -> bool {
    if units.len() < pips.iter().sum::<u8>() as usize + generic as usize {
        return false;
    }
    let Some((&(k, only), rest)) = units.split_first() else {
        return pips == [0; 6] && generic == 0;
    };
    if pips[k] > 0 {
        let mut p = pips;
        p[k] -= 1;
        if pays(rest, p, generic) {
            return true;
        }
    }
    (generic > 0 && only != Only::NotGeneric && pays(rest, pips, generic - 1)) || pays(rest, pips, generic)
}

/// The ways one tap of a permanent can go (each a list of mana), before Mana Reflection.
fn ways(name: &str) -> Vec<Vec<Unit>> {
    let any = |only| (0..5).map(move |k| vec![(k, only)]);
    let plain = |k| vec![(k, Only::Anything)];
    match name {
        "Turtle Lair" => any(Only::Subtypes(&["Ninja", "Turtle"]))
            .chain([plain(5)])
            .collect(),
        "Voldaren Estate" => any(Only::Subtypes(&["Vampire"])).chain([plain(5)]).collect(),
        "Obsidian Obelisk" => any(Only::Multicolored).chain([plain(5)]).collect(),
        "Steam Vents" => vec![plain(1), plain(3)],
        "Victory Chimes" => vec![plain(5)],
        basic => vec![plain(BASICS.iter().position(|b| *b == basic).expect("a basic"))],
    }
}

fn payable(
    sources: &[Vec<Vec<Unit>>],
    have: &mut Vec<Unit>,
    pips: [u8; 6],
    generic: u8,
    g: &Game,
    c: ObjId,
) -> bool {
    let Some((first, rest)) = sources.split_first() else {
        let usable: Vec<Unit> = have.iter().copied().filter(|u| may(u.1, g, c)).collect();
        return pays(&usable, pips, generic);
    };
    first.iter().any(|w| {
        let n = have.len();
        have.extend(w.iter().copied());
        let ok = payable(rest, have, pips, generic, g, c);
        have.truncate(n);
        ok
    })
}

/// Small random boards: a spell is offered exactly when the test's own count can pay for it, and
/// after it's cast every mana made is either spent or still floating.
fn offers_match_the_count(from: u64, to: u64) {
    use bolt_core::game::w4c_mana::W4cManaUnit;
    use bolt_core::{ManaSource, W4cManaUse};
    let names = [
        "Turtle Lair",
        "Voldaren Estate",
        "Obsidian Obelisk",
        "Steam Vents",
        "Victory Chimes",
        "Plains",
        "Island",
        "Swamp",
        "Mountain",
        "Forest",
    ];
    let spells = [
        "Aegis Turtle",
        "Fang of Shigeki",
        "Ninja of the Deep Hours",
        "Super Shredder",
        "Vampire Nighthawk",
        "Vampire Gourmand",
        "Marauding Blight-Priest",
        "Third Path Iconoclast",
        "Kinnan, Bonder Prodigy",
        "Balmor, Battlemage Captain",
        "Fusion Elemental",
        "Kami of the Crescent Moon",
        "Moria Marauder",
        "Grizzly Bears",
        "Alpine Grizzly",
        "Elvish Warrior",
        "Ordinary Bear",
        "Gigantosaurus",
        "Ancient Crab",
        "Kalakscion, Hunger Tyrant",
        "Terrian, World Tyrant",
        "Indomitable Ancients",
        "Sol Ring",
        "Azusa, Lost but Seeking",
        "Kraken Hatchling",
        "Savannah Lions",
        "Dwarven Trader",
        "Yargle, Glutton of Urborg",
    ];
    let (mut offered, mut refused) = (0, 0);
    for k in from..to {
        let mut t = Trace::new(40_000 + k);
        let base = game_n(2);
        let mut g = base.clone();
        g.smart_pay = t.next(2) == 1;
        let twice = [1, 1, 2][t.next(3)];
        if twice == 2 {
            put(&mut g, 0, "Mana Reflection");
        }
        let mut sources: Vec<Vec<Vec<Unit>>> = Vec::new();
        let mut ids = Vec::new();
        let mut dawns = false;
        for _ in 0..1 + t.next(3) {
            let n = names[t.next(names.len())];
            let id = put(&mut g, 0, n);
            let mut w: Vec<Vec<Unit>> = ways(n).into_iter().map(|u| u.repeat(twice)).collect();
            if g.types_of(id).land {
                match t.next(5) {
                    0 => {
                        attach(&mut g, t.next(2), "Overgrowth", id);
                        w.iter_mut().for_each(|u| u.extend([(4, Only::Anything); 2]));
                    }
                    1 if !dawns => {
                        dawns = true;
                        attach(&mut g, t.next(2), "Dawn's Reflection", id);
                        w = w
                            .iter()
                            .flat_map(|u| {
                                (0..25).map(|ab| {
                                    let mut u = u.clone();
                                    u.extend([(ab / 5, Only::Anything), (ab % 5, Only::Anything)]);
                                    u
                                })
                            })
                            .collect();
                    }
                    _ => {}
                }
            }
            sources.push(w);
            ids.push(id);
        }
        // Floating mana: Great Hall's or Jegantha's.
        let mut have: Vec<Unit> = Vec::new();
        let float = |g: &mut Game, colors: &[bolt_core::Color], use_| {
            let mana = ManaSource::of(colors);
            g.w4cmana.pool.push(W4cManaUnit {
                player: 0,
                mana,
                use_: Some(use_),
                rider: None,
                source: ids[0],
            });
        };
        let mut hall = 0;
        match t.next(4) {
            0 if !dawns => {
                hall = 2;
                (0..2).for_each(|_| float(&mut g, &bolt_core::Color::ALL, W4cManaUse::LegendarySpells));
            }
            1 => {
                for (i, c) in bolt_core::Color::ALL.into_iter().enumerate() {
                    float(&mut g, &[c], W4cManaUse::NotGeneric);
                    have.push((i, Only::NotGeneric));
                }
            }
            _ => {}
        }
        for _ in 0..hall {
            sources.push((0..5).map(|k| vec![(k, Only::Legendary)]).collect());
        }
        for n in spells {
            let mut h = g.clone();
            let c = hand(&mut h, 0, n);
            let cost = h.def_of(c).cost;
            assert_eq!((cost.hybrid, cost.twobrid, cost.x), ([0; 10], [0; 5], 0), "{n}");
            let mut pips = [0u8; 6];
            pips[..5].copy_from_slice(&cost.colored);
            pips[5] = cost.colorless;
            let want = payable(&sources, &mut have, pips, cost.generic, &h, c);
            let got = can(&h, Action::Cast(c));
            assert_eq!(
                got, want,
                "board {k}: {n} {cost:?} with {sources:?} floating {have:?}"
            );
            if !got {
                refused += 1;
                continue;
            }
            offered += 1;
            let before = floating(&h).1;
            act(&mut h, Action::Cast(c));
            let made: usize = ids
                .iter()
                .zip(&sources)
                .filter(|(&x, _)| h.obj(x).tapped)
                .map(|(_, w)| w[0].len())
                .sum();
            let (plain, mine) = floating(&h);
            assert_eq!(
                made + before,
                plain + mine + cost.mana_value() as usize,
                "board {k}: {n} loses mana, with {sources:?}"
            );
        }
    }
    println!("offered {offered}, refused {refused}");
    assert!(offered > 100 && refused > 100);
}

#[test]
fn offers_match_a_count_of_their_own_1() {
    offers_match_the_count(0, 150);
}

#[test]
fn offers_match_a_count_of_their_own_2() {
    offers_match_the_count(150, 300);
}

#[test]
fn spectral_searchlight_gives_a_player_of_your_choice_one_mana_of_any_color() {
    let mut g = game_n(4);
    let s = put(&mut g, 0, "Spectral Searchlight");
    assert!(
        castable(&g, "Kraken Hatchling") && castable(&g, "Savannah Lions"),
        "yours, automatically"
    );
    let base = g.clone();
    act(&mut g, Action::Activate(s, 0));
    let l = g.legal_actions();
    let players: Vec<Action> = (0..4).map(Action::ChoosePlayer).collect();
    assert!(
        l.len() == 4 && players.iter().all(|a| l.contains(a)),
        "any player: {l:?}"
    );
    act(&mut g, Action::ChoosePlayer(2));
    assert!(g.obj(s).tapped && g.items.is_empty());
    assert_eq!(g.pending, Pending::Priority(0), "a mana ability");
    assert_eq!(
        [0, 1, 2, 3].map(|p| floating_of(&g, p)),
        [(0, 0), (0, 0), (1, 0), (0, 0)]
    );
    assert!(!castable(&g, "Savannah Lions"), "it isn't yours");
    let m = g.players[2].pool[0];
    assert!(m.colors == [true; 5] && !m.colorless);
    // Seat 2 gets priority in the same step and spends it as the color it likes, once.
    let bolt = hand(&mut g, 2, "Lightning Bolt");
    let opt = hand(&mut g, 2, "Opt");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(2));
    for (c, other) in [(bolt, opt), (opt, bolt)] {
        let mut h = g.clone();
        assert!(can(&h, Action::Cast(c)));
        act(&mut h, Action::Cast(c));
        while matches!(h.pending, Pending::ChooseTarget(_)) {
            let a = first(&h);
            act(&mut h, a);
        }
        assert_eq!((h.items.len(), floating_of(&h, 2)), (1, (0, 0)));
        assert!(!can(&h, Action::Cast(other)), "only one mana");
    }
    // Unspent, it's gone with the step.
    advance(&mut g, |g| g.step != Step::Main1);
    assert_eq!(floating_of(&g, 2), (0, 0));
    // You may choose yourself.
    let mut g = base.clone();
    act(&mut g, Action::Activate(s, 0));
    act(&mut g, Action::ChoosePlayer(0));
    assert_eq!(floating(&g), (1, 0));
    assert!(castable(&g, "Kraken Hatchling") && castable(&g, "Savannah Lions"));
    // Your Mana Reflection doubles it (you tapped it), whoever gets it.
    let mut g = base;
    put(&mut g, 0, "Mana Reflection");
    act(&mut g, Action::Activate(s, 0));
    act(&mut g, Action::ChoosePlayer(3));
    assert_eq!((floating(&g), floating_of(&g, 3)), ((0, 0), (2, 0)));
}

/// The X offered for a spell half just cast.
fn amounts(g: &Game) -> Vec<u8> {
    let l = g.legal_actions();
    let mut v: Vec<u8> = l
        .iter()
        .filter_map(|a| match a {
            Action::Amount(n) => Some(*n),
            _ => None,
        })
        .collect();
    v.sort_unstable();
    v
}

#[test]
fn follow_him_investigates_x_times_and_james_is_cast_later() {
    const JAMES: &str = "James, Wandering Dad // Follow Him";
    for x in [0, 2] {
        let mut g = game_n(2);
        put(&mut g, 0, "Erdwal Illuminator");
        let lands = puts(&mut g, 0, &["Island"; 4]);
        let c = hand(&mut g, 0, JAMES);
        act(&mut g, Action::CastOmen(c));
        assert_eq!(amounts(&g), [0, 1, 2]);
        act(&mut g, Action::Amount(x));
        assert_eq!(tapped(&g, &lands), 2 + x as usize);
        settle(&mut g);
        // The Illuminator adds one to the first time each turn, and only to that.
        let clues = if x == 0 { 0 } else { 3 };
        assert_eq!(named(&g, 0, "Clue").len(), clues);
        let (turn, times) = g.investigated_turn[0];
        assert_eq!(
            if turn == g.turn { times } else { 0 },
            clues as u32,
            "each is an investigation"
        );
        assert_eq!(g.obj(c).zone, Zone::Exile, "on an adventure");
        // The creature, from exile, and only the creature.
        for &l in &lands {
            g.objects[l.0 as usize].tapped = false;
        }
        assert!(can(&g, Action::Cast(c)) && !can(&g, Action::CastOmen(c)));
        act(&mut g, Action::Cast(c));
        settle(&mut g);
        assert_eq!((g.obj(c).zone, tapped(&g, &lands)), (Zone::Battlefield, 3));
        assert_eq!((g.power(c), g.toughness(c)), (2, 4));
        assert_eq!(
            named(&g, 0, "Clue").len(),
            clues,
            "the creature doesn't investigate"
        );
    }
}

#[test]
fn james_mana_pays_for_abilities_only() {
    const JAMES: &str = "James, Wandering Dad // Follow Him";
    let mut g = game_n(2);
    let j = put(&mut g, 0, JAMES);
    assert!(!castable(&g, "Sol Ring"));
    act(&mut g, Action::Activate(j, 0));
    assert!(g.obj(j).tapped && g.items.is_empty());
    assert_eq!(floating(&g), (0, 2));
    assert!(!castable(&g, "Sol Ring") && !castable(&g, "Arcane Signet"));
    // Not for Follow Him's {X} either.
    let other = hand(&mut g, 0, JAMES);
    assert!(!can(&g, Action::CastOmen(other)));
    puts(&mut g, 0, &["Island", "Island"]);
    let mut h = g.clone();
    act(&mut h, Action::CastOmen(other));
    assert_eq!(amounts(&h), [0]);
    act(&mut h, Action::Amount(0));
    assert_eq!(floating(&h), (0, 2));
    // An ability takes it, before the lands.
    let s = put(&mut g, 0, "Afterthought Sentry"); // {2}: flying
    act(&mut g, Action::Activate(s, 0));
    assert_eq!(floating(&g), (0, 0));
    assert_eq!(
        named(&g, 0, "Island")
            .iter()
            .filter(|&&x| g.obj(x).tapped)
            .count(),
        0
    );
}

#[test]
fn at_the_door_makes_x_dwarves_and_the_party_is_cast_later() {
    for x in [0, 2] {
        let mut g = game_n(2);
        let lands = puts(&mut g, 0, &["Plains"; 5]);
        let c = hand(&mut g, 0, "An Unexpected Party // At the Door");
        act(&mut g, Action::CastOmen(c));
        assert_eq!(amounts(&g), [0, 1, 2]);
        act(&mut g, Action::Amount(x));
        assert_eq!(tapped(&g, &lands), 3 + x as usize);
        settle(&mut g);
        let dwarves = named(&g, 0, "Dwarf");
        assert_eq!(dwarves.len(), x as usize);
        for &d in &dwarves {
            assert_eq!((g.power(d), g.toughness(d)), (2, 2));
            assert_eq!(g.colors_of(d), [false, false, false, true, false]);
        }
        assert_eq!(g.obj(c).zone, Zone::Exile, "on an adventure");
        for &l in &lands {
            g.objects[l.0 as usize].tapped = false;
        }
        // The enchantment, naming Dwarf.
        let trader = put(&mut g, 0, "Dwarven Trader");
        let theirs = put(&mut g, 1, "Dwarven Trader");
        let bears = put(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Cast(c));
        run(&mut g, |g| match &g.decision {
            Some(Decision::ChooseCreatureType { options, .. }) => {
                Action::Mode(options.iter().position(|o| o == "Dwarf").expect("Dwarf") as u8)
            }
            _ => first(g),
        });
        assert_eq!((g.obj(c).zone, tapped(&g, &lands)), (Zone::Battlefield, 4));
        for &d in &dwarves {
            assert_eq!((g.power(d), g.toughness(d)), (4, 4));
        }
        assert_eq!((g.power(trader), g.toughness(trader)), (3, 3));
        assert_eq!((g.power(theirs), g.toughness(theirs)), (1, 1), "yours only");
        assert_eq!(
            (g.power(bears), g.toughness(bears)),
            (2, 2),
            "the chosen type only"
        );
    }
}

/// This lane's hooks all running, with none of its cards in the game.
fn hooks_on(g: &mut Game) {
    g.w4cmana.on = true;
    g.w4cmana.doubles = true;
    g.w4cmana.auras = true;
}

/// The same games and boards as `BASE_PAYMENTS`, with the hooks off (as they are without this lane's
/// cards) and on: not a line may differ.
fn same_with_the_hooks(run: impl Fn(fn(&mut Game)) -> (String, String)) {
    let off = run(|g| assert!(!g.w4cmana.on && !g.w4cmana.doubles && !g.w4cmana.auras));
    assert_eq!(off, run(hooks_on));
}

#[test]
fn existing_cards_pay_the_same_in_whole_games_with_this_lanes_hooks_running() {
    for k in 0..18 {
        same_with_the_hooks(|prepare| played_game(k, prepare));
    }
}

#[test]
fn existing_cards_pay_the_same_on_boards_with_this_lanes_hooks_running() {
    for b in 0..BOARDS.len() {
        for how in 0..3 {
            same_with_the_hooks(|prepare| board_payments(b, how, prepare));
        }
    }
}

/// Lane P's question for convoke counts this lane's floating mana.
#[test]
fn convoke_picks_count_restricted_mana() {
    use bolt_core::game::w4c_mana::W4cManaUnit;
    use bolt_core::{ManaSource, W4cManaUse};
    let mut g = game_n(2);
    let lands = puts(&mut g, 0, &["Mountain", "Mountain"]);
    let bears = puts(&mut g, 0, &["Grizzly Bears", "Grizzly Bears", "Grizzly Bears"]);
    for _ in 0..2 {
        g.w4cmana.pool.push(W4cManaUnit {
            player: 0,
            mana: ManaSource::of(&[bolt_core::Color::Red]),
            use_: Some(W4cManaUse::InstantSorceryOrSubtypeSpells(&[])),
            rider: None,
            source: lands[0],
        });
    }
    let c = hand(&mut g, 0, "Stoke the Flames"); // {2}{R}{R}, convoke
    act(&mut g, Action::Cast(c));
    let mut picked = 0;
    while !matches!(g.pending, Pending::Priority(_)) {
        let l = g.legal_actions();
        let a = if matches!(g.decision, Some(Decision::W3cPConvoke { .. })) {
            let bear = bears.iter().map(|&b| Action::Pick(b)).find(|a| l.contains(a));
            picked += bear.is_some() as usize;
            bear.unwrap_or(Action::Yes)
        } else {
            l[0]
        };
        act(&mut g, a);
    }
    assert_eq!(picked, 2, "the {{2}}; the red mana pays the rest");
    assert_eq!(
        (tapped(&g, &bears), tapped(&g, &lands), floating(&g)),
        (2, 0, (0, 0))
    );
}
