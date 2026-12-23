//! Cards push 3, lane T2 (the second token lane): the tokens it grew, against their printed text. The
//! cards that make them are in the D lanes' files.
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

/// A token as its card prints it.
struct Print {
    key: &'static str,
    name: &'static str,
    /// The letters of its colors, in WUBRG order.
    colors: &'static str,
    subtypes: &'static str,
    pt: (i32, i32),
    keywords: Keywords,
    artifact: bool,
}

/// Taken from the cards' text; the Golem is X/X, made 0/0 with X set as it's created.
const PRINTS: &[Print] = &[
    Print {
        key: "devil_1_1_red_dies_damage",
        name: "Devil",
        colors: "R",
        subtypes: "Devil",
        pt: (1, 1),
        keywords: Keywords::NONE,
        artifact: false,
    },
    Print {
        key: "robot_4_4_artifact_cant_block",
        name: "Robot",
        colors: "",
        subtypes: "Robot",
        pt: (4, 4),
        keywords: Keywords::NONE,
        artifact: true,
    },
    Print {
        key: "spider_1_2_green_reach",
        name: "Spider",
        colors: "G",
        subtypes: "Spider",
        pt: (1, 2),
        keywords: Keywords::REACH,
        artifact: false,
    },
    Print {
        key: "golem_x_artifact_haste",
        name: "Golem",
        colors: "",
        subtypes: "Golem",
        pt: (0, 0),
        keywords: Keywords::HASTE,
        artifact: true,
    },
    Print {
        key: "kor_ally_1_1_white",
        name: "Kor Ally",
        colors: "W",
        subtypes: "Kor Ally",
        pt: (1, 1),
        keywords: Keywords::NONE,
        artifact: false,
    },
    Print {
        key: "snake_1_1_green_deathtouch",
        name: "Snake",
        colors: "G",
        subtypes: "Snake",
        pt: (1, 1),
        keywords: Keywords::DEATHTOUCH,
        artifact: false,
    },
    Print {
        key: "tyranid_warrior_3_3_green_trample",
        name: "Tyranid Warrior",
        colors: "G",
        subtypes: "Tyranid Warrior",
        pt: (3, 3),
        keywords: Keywords::TRAMPLE,
        artifact: false,
    },
    Print {
        key: "insect_1_1_black_green",
        name: "Insect",
        colors: "BG",
        subtypes: "Insect",
        pt: (1, 1),
        keywords: Keywords::NONE,
        artifact: false,
    },
    Print {
        key: "drake_2_2_blue_flying",
        name: "Drake",
        colors: "U",
        subtypes: "Drake",
        pt: (2, 2),
        keywords: Keywords::FLYING,
        artifact: false,
    },
    Print {
        key: "insect_2_1_white_flying",
        name: "Insect",
        colors: "W",
        subtypes: "Insect",
        pt: (2, 1),
        keywords: Keywords::FLYING,
        artifact: false,
    },
    Print {
        key: "snake_1_1_green_blue",
        name: "Snake",
        colors: "UG",
        subtypes: "Snake",
        pt: (1, 1),
        keywords: Keywords::NONE,
        artifact: false,
    },
    Print {
        key: "cat_warrior_2_2_green_forestwalk",
        name: "Cat Warrior",
        colors: "G",
        subtypes: "Cat Warrior",
        pt: (2, 2),
        keywords: Keywords::FORESTWALK,
        artifact: false,
    },
    Print {
        key: "wizard_1_1_blue_counters",
        name: "Wizard",
        colors: "U",
        subtypes: "Wizard",
        pt: (1, 1),
        keywords: Keywords::NONE,
        artifact: false,
    },
    Print {
        key: "goblin_rogue_1_1_black",
        name: "Goblin Rogue",
        colors: "B",
        subtypes: "Goblin Rogue",
        pt: (1, 1),
        keywords: Keywords::NONE,
        artifact: false,
    },
];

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
fn w3_tok2_grown_tokens_match_their_print() {
    let set = set("CMD").unwrap();
    for p in PRINTS {
        let k = p.key;
        let d = &set.defs[grown(k)];
        assert!(d.token, "{k}");
        assert_eq!(d.name, p.name, "{k}");
        for (i, c) in "WUBRG".chars().enumerate() {
            assert_eq!(d.colors[i], p.colors.contains(c), "{k}: {c}");
        }
        assert_eq!(d.subtypes.join(" "), p.subtypes, "{k}");
        assert_eq!((d.power, d.toughness), p.pt, "{k}");
        assert_eq!(d.keywords, p.keywords, "{k}");
        let t = d.types;
        assert!(t.creature && t.artifact == p.artifact, "{k}");
        assert!(
            !t.legendary && !t.enchantment && !t.land && !t.planeswalker,
            "{k}"
        );
        // Abilities: only the Devil's trigger, the Wizard's ability and the Robot's restriction.
        assert_eq!(d.triggers.len(), usize::from(p.name == "Devil"), "{k}");
        assert_eq!(d.activated.len(), usize::from(p.name == "Wizard"), "{k}");
        assert_eq!(d.cant_block, p.name == "Robot", "{k}");
        assert!(d.statics.is_empty() && d.spell.is_none(), "{k}");
    }
    // "{1}, Sacrifice this token": no tap, any time.
    let w = &set.defs[grown("wizard_1_1_blue_counters")].activated[0];
    assert_eq!(w.mana.mana_value(), 1);
    assert!(w.sacrifice_self && !w.tap && !w.sorcery && w.ability.targets.len() == 1);
}

/// "When this token dies, it deals 1 damage to any target."
#[test]
fn a_dying_devil_deals_one_damage_to_any_target() {
    // Four seats: the non-adjacent opponent, then a creature.
    let mut g = game_n(4);
    let devil = grown("devil_1_1_red_dies_damage");
    let bear = put(&mut g, 3, "Grizzly Bears");
    for target in [Target::Player(2), Target::Object(bear)] {
        let d = g.add_card(0, devil, Zone::Battlefield);
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Object(d)));
        run(&mut g, |g| {
            let a = Action::Target(target);
            assert!(g.legal_actions().contains(&a), "any target");
            a
        });
        assert!(tokens(&g, 0, "Devil").is_empty());
    }
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
    assert_eq!(g.obj(bear).damage, 1);
}
