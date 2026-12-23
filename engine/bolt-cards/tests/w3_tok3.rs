//! Cards push 3, lane T3 (the third token lane): the tokens it grew, against their printed text. The
//! cards that make them are in the D and S lanes' files.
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
    // Played through, not `start_turn`, which skips the cleanup step's "until end of turn".
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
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

/// A creature token as its card prints it (its name is its creature types).
struct Print {
    key: &'static str,
    name: &'static str,
    /// The letters of its colors.
    colors: &'static str,
    pt: (i32, i32),
    keywords: Keywords,
    artifact: bool,
}

/// Taken from the cards' text.
fn prints() -> Vec<Print> {
    vec![
        Print {
            key: "tyranid_gargoyle_1_1_blue_flying",
            name: "Tyranid Gargoyle",
            colors: "U",
            pt: (1, 1),
            keywords: Keywords::FLYING,
            artifact: false,
        },
        Print {
            key: "sand_warrior_1_1_red_green_white",
            name: "Sand Warrior",
            colors: "WRG",
            pt: (1, 1),
            keywords: Keywords::NONE,
            artifact: false,
        },
        Print {
            key: "pirate_2_2_black_menace",
            name: "Pirate",
            colors: "B",
            pt: (2, 2),
            keywords: Keywords::MENACE,
            artifact: false,
        },
        Print {
            key: "eldrazi_angel_4_4_flying_vigilance",
            name: "Eldrazi Angel",
            colors: "",
            pt: (4, 4),
            keywords: Keywords::FLYING.with(Keywords::VIGILANCE),
            artifact: false,
        },
        Print {
            key: "beast_5_5_green",
            name: "Beast",
            colors: "G",
            pt: (5, 5),
            keywords: Keywords::NONE,
            artifact: false,
        },
        Print {
            key: "robot_2_2_artifact",
            name: "Robot",
            colors: "",
            pt: (2, 2),
            keywords: Keywords::NONE,
            artifact: true,
        },
        Print {
            key: "human_citizen_1_1_green_white",
            name: "Human Citizen",
            colors: "WG",
            pt: (1, 1),
            keywords: Keywords::NONE,
            artifact: false,
        },
        Print {
            key: "moogle_1_2_white_lifelink",
            name: "Moogle",
            colors: "W",
            pt: (1, 2),
            keywords: Keywords::LIFELINK,
            artifact: false,
        },
        Print {
            key: "merfolk_1_1_white_blue",
            name: "Merfolk",
            colors: "WU",
            pt: (1, 1),
            keywords: Keywords::NONE,
            artifact: false,
        },
    ]
}

/// The card number of a grown token in the CMD pool, which lists every one in `GROWN_TOKENS` order.
fn grown(key: &str) -> usize {
    let set = set("CMD").unwrap();
    let keys = bolt_cards::scripts::GROWN_TOKENS;
    assert_eq!(set.grown_tokens.len(), keys.len(), "a row for each");
    let k = keys.iter().position(|&x| x == key);
    set.grown_tokens[k.unwrap_or_else(|| panic!("{key}"))]
}

/// The grown tokens of this lane are exactly as printed (name, colors, types, P/T, keywords,
/// abilities), and each has its pool row.
#[test]
fn w3_tok3_grown_tokens_match_their_print() {
    let set = set("CMD").unwrap();
    for p in prints() {
        let k = p.key;
        let d = &set.defs[grown(k)];
        assert!(d.token, "{k}");
        assert_eq!(
            (d.name.as_str(), d.subtypes.join(" ").as_str()),
            (p.name, p.name),
            "{k}"
        );
        for (i, c) in "WUBRG".chars().enumerate() {
            assert_eq!(d.colors[i], p.colors.contains(c), "{k}: {c}");
        }
        assert_eq!((d.power, d.toughness), p.pt, "{k}");
        assert_eq!(d.keywords, p.keywords, "{k}");
        let t = d.types;
        assert!(t.creature && t.artifact == p.artifact, "{k}");
        assert!(
            !t.legendary && !t.enchantment && !t.land && !t.planeswalker,
            "{k}"
        );
        assert!(d.triggers.is_empty() && d.activated.is_empty(), "{k}");
        assert!(d.statics.is_empty() && d.spell.is_none() && !d.cant_block, "{k}");
    }
    // Nahiri: "a colorless Equipment artifact token named Stoneforged Blade. It has indestructible,
    // "Equipped creature gets +5/+5 and has double strike," and equip {0}."
    let d = &set.defs[grown("stoneforged_blade")];
    assert!(d.token && d.name == "Stoneforged Blade" && d.subtypes == ["Equipment"]);
    assert_eq!((d.colors, d.keywords), ([false; 5], Keywords::INDESTRUCTIBLE));
    assert!(d.types.artifact && !d.types.creature && !d.types.legendary && !d.types.enchantment);
    assert!(d.triggers.is_empty() && d.statics.len() == 1 && d.activated.len() == 1);
    assert_eq!((d.statics[0].power, d.statics[0].toughness), (5, 5));
    assert_eq!(d.statics[0].keywords, Keywords::DOUBLE_STRIKE);
    let equip = &d.activated[0];
    assert!(equip.mana.mana_value() == 0 && equip.sorcery && !equip.tap);
    // Gylwain's Royal Role: a colorless Aura Role enchantment, "Enchanted creature gets +1/+1 and
    // has ward {1}."
    let d = &set.defs[grown("royal_role")];
    assert!(d.token && d.aura && d.name == "Royal Role" && d.subtypes == ["Aura", "Role"]);
    assert_eq!((d.colors, d.keywords), ([false; 5], Keywords::NONE));
    assert!(d.types.enchantment && !d.types.creature && !d.types.artifact && !d.types.legendary);
    assert!(d.triggers.is_empty() && d.activated.is_empty() && d.statics.len() == 1);
    assert_eq!((d.statics[0].power, d.statics[0].toughness), (1, 1));
    assert_eq!(d.statics[0].keywords, Keywords::NONE);
    assert_eq!(d.enchanted_ward.map(|c| c.mana_value()), Some(1));
}

#[test]
fn stoneforged_blade_equips_for_nothing_doubles_strikes_and_wont_break() {
    let mut g = game_with(2, 0);
    let blade = g.add_card(0, grown("stoneforged_blade"), Zone::Battlefield);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(blade, 0));
    assert!(!object_targets(&g).contains(&theirs));
    run(&mut g, pick(vec![obj(bear)]));
    assert_eq!((g.power(bear), g.toughness(bear)), (7, 7));
    put(&mut g, 0, "Plains");
    put(&mut g, 0, "Plains");
    let c = hand(&mut g, 0, "Disenchant");
    cast_with(&mut g, c, pick(vec![obj(blade)]));
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(g.obj(blade).zone, Zone::Battlefield, "indestructible");
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::Attack(bear));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), vec![40, 40 - 14], "double strike");
}

#[test]
fn royal_role_gives_ward_one_against_opponents() {
    for pays in [false, true] {
        let mut g = game2();
        let bear = put(&mut g, 0, "Grizzly Bears");
        let role = g.add_card(0, grown("royal_role"), Zone::Battlefield);
        let zcc = g.obj(bear).zcc;
        g.objects[role.0 as usize].attached_to = Some((bear, zcc));
        assert_eq!((g.power(bear), g.toughness(bear)), (3, 3));
        // Your own spell isn't warded against.
        let mine = hand(&mut g, 0, "Giant Growth");
        cast_with(&mut g, mine, |g| {
            assert!(!matches!(g.decision, Some(Decision::PayWard { .. })));
            Action::Target(obj(bear))
        });
        assert_eq!(g.power(bear), 6);
        act(&mut g, Action::PassPriority);
        let bolt = hand(&mut g, 1, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(obj(bear)));
        let mut asked = 0;
        run(&mut g, |g| {
            if let Some(Decision::PayWard { cost, .. }) = &g.decision {
                asked = cost.mana_value();
            }
            if pays {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(asked, 1);
        assert_eq!(g.obj(bear).damage, if pays { 3 } else { 0 });
        assert_eq!(g.obj(role).zone, Zone::Battlefield);
    }
}
