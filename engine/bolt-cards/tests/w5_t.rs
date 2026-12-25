//! Cards push 5, lane T (tokens): the tokens it grew, against their printed text, and the cards it scripted (src/scripts/w5_t.rs). Helpers from handoff/push4/test_helpers.rs.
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
    Ability, Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step,
    Target, Zone,
};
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

// ---- Helpers of this lane ----

const C: [bool; 5] = [false; 5];
const W: [bool; 5] = [true, false, false, false, false];
const U: [bool; 5] = [false, true, false, false, false];
const B: [bool; 5] = [false, false, true, false, false];
const R: [bool; 5] = [false, false, false, true, false];
const BG: [bool; 5] = [false, false, true, false, true];
const G: [bool; 5] = [false, false, false, false, true];
const UB: [bool; 5] = [false, true, true, false, false];

/// The card number of a grown token in the CMD pool, which lists every one in `GROWN_TOKENS` order.
fn grown(key: &str) -> usize {
    let set = set("CMD").unwrap();
    let keys = bolt_cards::scripts::GROWN_TOKENS;
    assert_eq!(set.grown_tokens.len(), keys.len(), "a row for each");
    let k = keys.iter().position(|&x| x == key);
    set.grown_tokens[k.unwrap_or_else(|| panic!("{key}"))]
}

/// A grown token for `p`, there since before this turn.
fn token(g: &mut Game, p: usize, key: &str) -> ObjId {
    let id = g.add_card(p, grown(key), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// Kills `victim` with player 0's Murder, then resolves the whole stack.
fn murder(g: &mut Game, victim: ObjId, f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(obj(victim)));
    run(g, f);
}

/// Declares `attackers` at player `q` (or at the only defender), then resolves the triggers.
fn attack_with(g: &mut Game, attackers: &[ObjId], q: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
    for &a in attackers {
        let l = g.legal_actions();
        let at = Action::AttackPlayer(a, q);
        act(g, if l.contains(&at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    run(g, &mut f);
}

/// Through combat damage to the second main phase, no blocks, triggers answered with the first choice.
fn finish_combat(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.triggered.is_empty()
    });
}

// ---- The grown tokens ----

/// A token as the card that makes it prints it.
struct Print {
    key: &'static str,
    /// A card in the pool that makes it, and the words of that card's text that describe it.
    maker: (&'static str, &'static str),
    name: &'static str,
    subtypes: &'static [&'static str],
    colors: [bool; 5],
    pt: (i32, i32),
    keywords: Keywords,
    artifact: bool,
}

/// Taken from the cards' text.
fn prints() -> Vec<Print> {
    let p = |key, maker, name, subtypes, colors, pt, keywords, artifact| Print {
        key,
        maker,
        name,
        subtypes,
        colors,
        pt,
        keywords,
        artifact,
    };
    let (no, fly) = (Keywords::NONE, Keywords::FLYING);
    vec![
        p(
            "worm_1_1_black_green",
            (
                "Wriggling Grub",
                "create two 1/1 black and green Worm creature tokens.",
            ),
            "Worm",
            &["Worm"],
            BG,
            (1, 1),
            no,
            false,
        ),
        p(
            "serf_0_1_black",
            ("Sengir Autocrat", "create three 0/1 black Serf creature tokens."),
            "Serf",
            &["Serf"],
            B,
            (0, 1),
            no,
            false,
        ),
        p(
            "robot_1_1_artifact_flying",
            (
                "Robotics Mastery",
                "create two 1/1 colorless Robot artifact creature tokens with flying.",
            ),
            "Robot",
            &["Robot"],
            C,
            (1, 1),
            fly,
            true,
        ),
        p(
            "dinosaur_dragon_4_4_red_flying",
            (
                "Draconautics Engineer",
                "Create a 4/4 red Dinosaur Dragon creature token with flying.",
            ),
            "Dinosaur Dragon",
            &["Dinosaur", "Dragon"],
            R,
            (4, 4),
            fly,
            false,
        ),
        p(
            "zombie_1_1_white",
            ("Wizened Mentor", "you create a 1/1 white Zombie creature token."),
            "Zombie",
            &["Zombie"],
            W,
            (1, 1),
            no,
            false,
        ),
        p(
            "merfolk_1_1_blue",
            (
                "Namor, Atlantean King",
                "create a 1/1 blue Merfolk creature token.",
            ),
            "Merfolk",
            &["Merfolk"],
            U,
            (1, 1),
            no,
            false,
        ),
        p(
            "salamander_warrior_4_3_blue",
            (
                "Amphin Mutineer",
                "creates a 4/3 blue Salamander Warrior creature token.",
            ),
            "Salamander Warrior",
            &["Salamander", "Warrior"],
            U,
            (4, 3),
            no,
            false,
        ),
        p(
            "harpy_1_1_black_flying",
            ("Abhorrent Overlord", "1/1 black Harpy creature tokens with flying"),
            "Harpy",
            &["Harpy"],
            B,
            (1, 1),
            fly,
            false,
        ),
        p(
            "robot_villain_2_2_artifact",
            (
                "Ultron, Unlimited",
                "create a 2/2 colorless Robot Villain artifact creature token.",
            ),
            "Robot Villain",
            &["Robot", "Villain"],
            C,
            (2, 2),
            no,
            true,
        ),
        p(
            "ballistic_boulder",
            (
                "Fire Navy Trebuchet",
                "create a 2/1 colorless Construct artifact creature token with flying named Ballistic Boulder",
            ),
            "Ballistic Boulder",
            &["Construct"],
            C,
            (2, 1),
            fly,
            true,
        ),
        p(
            "knight_3_1_red",
            ("Court of Embereth", "create a 3/1 red Knight creature token."),
            "Knight",
            &["Knight"],
            R,
            (3, 1),
            no,
            false,
        ),
        p(
            "dinosaur_soldier_2_2_white",
            ("Triceraton Commander", "create X 2/2 white Dinosaur Soldier creature tokens."),
            "Dinosaur Soldier",
            &["Dinosaur", "Soldier"],
            W,
            (2, 2),
            no,
            false,
        ),
        p(
            "wurm_5_5_green_trample",
            ("Advent of the Wurm", "Create a 5/5 green Wurm creature token with trample."),
            "Wurm",
            &["Wurm"],
            G,
            (5, 5),
            Keywords::TRAMPLE,
            false,
        ),
        p(
            "zombie_wizard_1_1_blue_black",
            ("Lich Lord of Unx", "Create a 1/1 blue and black Zombie Wizard creature token."),
            "Zombie Wizard",
            &["Zombie", "Wizard"],
            UB,
            (1, 1),
            no,
            false,
        ),
        p(
            "pest_0_1_artifact",
            ("Nuisance Engine", "Create a 0/1 colorless Pest artifact creature token."),
            "Pest",
            &["Pest"],
            C,
            (0, 1),
            no,
            true,
        ),
        p(
            "phyrexian_wurm_1_2_black_artifact_deathtouch",
            ("Wurmcoil Larva", "create a 1/2 black Phyrexian Wurm artifact creature token with deathtouch"),
            "Phyrexian Wurm",
            &["Phyrexian", "Wurm"],
            B,
            (1, 2),
            Keywords::DEATHTOUCH,
            true,
        ),
        p(
            "phyrexian_wurm_2_1_black_artifact_lifelink",
            ("Wurmcoil Larva", "a 2/1 black Phyrexian Wurm artifact creature token with lifelink."),
            "Phyrexian Wurm",
            &["Phyrexian", "Wurm"],
            B,
            (2, 1),
            Keywords::LIFELINK,
            true,
        ),
        p(
            "construct_1_1_artifact",
            ("Nimblewright Schematic", "create a 1/1 colorless Construct artifact creature token."),
            "Construct",
            &["Construct"],
            C,
            (1, 1),
            no,
            true,
        ),
        p(
            "robot_hero_2_1_artifact_flying",
            ("Iron Man, Tony Stark", "create a 2/1 colorless Robot Hero artifact creature token with flying."),
            "Robot Hero",
            &["Robot", "Hero"],
            C,
            (2, 1),
            fly,
            true,
        ),
        p(
            "goblin_army",
            ("Down, Down to Goblin-town", "create a 0/0 black Goblin Army creature token first."),
            "Goblin Army",
            &["Goblin", "Army"],
            B,
            (0, 0),
            no,
            false,
        ),
        p(
            "vampire_rogue_1_1_black_lifelink",
            ("Baron Bertram Graywater", "create a 1/1 black Vampire Rogue creature token with lifelink."),
            "Vampire Rogue",
            &["Vampire", "Rogue"],
            B,
            (1, 1),
            Keywords::LIFELINK,
            false,
        ),
        p(
            "spirit_x_x_green",
            ("Kura, the Boundless Sky", "Create an X/X green Spirit creature token, where X is the number of lands you control."),
            "Spirit",
            &["Spirit"],
            G,
            (0, 0),
            no,
            false,
        ),
        // Token lane T2.
        p(
            "elemental_1_0_blue",
            ("Master of Waves", "1/0 blue Elemental creature tokens"),
            "Elemental",
            &["Elemental"],
            U,
            (1, 0),
            no,
            false,
        ),
        p(
            "ooze_x_x_green",
            ("Gelatinous Genesis", "Create X X/X green Ooze creature tokens."),
            "Ooze",
            &["Ooze"],
            G,
            (0, 0),
            no,
            false,
        ),
        p(
            "elemental_3_1_red_haste",
            ("Rakka Mar", "Create a 3/1 red Elemental creature token with haste."),
            "Elemental",
            &["Elemental"],
            R,
            (3, 1),
            Keywords::HASTE,
            false,
        ),
        p(
            "warrior_1_1_white_vigilance",
            ("Oketra the True", "Create a 1/1 white Warrior creature token with vigilance."),
            "Warrior",
            &["Warrior"],
            W,
            (1, 1),
            Keywords::VIGILANCE,
            false,
        ),
        p(
            "phyrexian_2_2_black",
            ("The Phasing of Zhalfir", "creates a 2/2 black Phyrexian creature token."),
            "Phyrexian",
            &["Phyrexian"],
            B,
            (2, 2),
            no,
            false,
        ),
        p(
            "giant_7_7_green",
            ("Giant Opportunity", "create a 7/7 green Giant creature token."),
            "Giant",
            &["Giant"],
            G,
            (7, 7),
            no,
            false,
        ),
        p(
            "elf_knight_2_2_green_white_vigilance",
            ("Sprouting Renewal", "Create a 2/2 green and white Elf Knight creature token with vigilance."),
            "Elf Knight",
            &["Elf", "Knight"],
            GW,
            (2, 2),
            Keywords::VIGILANCE,
            false,
        ),
        p(
            "dwarf_berserker_2_1_red",
            ("Dwarven Hammer", "create a 2/1 red Dwarf Berserker creature token"),
            "Dwarf Berserker",
            &["Dwarf", "Berserker"],
            R,
            (2, 1),
            no,
            false,
        ),
        p(
            "elemental_3_1_red_trample_haste",
            ("Valduk, Keeper of the Flame", "create a 3/1 red Elemental creature token with trample and haste."),
            "Elemental",
            &["Elemental"],
            R,
            (3, 1),
            Keywords::TRAMPLE.with(Keywords::HASTE),
            false,
        ),
        p(
            "soldier_2_2_red",
            ("Zuko, Avatar Hunter", "create a 2/2 red Soldier creature token."),
            "Soldier",
            &["Soldier"],
            R,
            (2, 2),
            no,
            false,
        ),
        p(
            "treefolk_x_x_green",
            ("Arboreal Alliance", "create an X/X green Treefolk creature token."),
            "Treefolk",
            &["Treefolk"],
            G,
            (0, 0),
            no,
            false,
        ),
        p(
            "wall_0_3_white_defender",
            ("Rammas Echor, Ancient Shield", "create a 0/3 white Wall creature token with defender."),
            "Wall",
            &["Wall"],
            W,
            (0, 3),
            Keywords::DEFENDER,
            false,
        ),
        p(
            "samurai_2_2_white_vigilance",
            ("Banishing Slash", "create a 2/2 white Samurai creature token with vigilance."),
            "Samurai",
            &["Samurai"],
            W,
            (2, 2),
            Keywords::VIGILANCE,
            false,
        ),
        p(
            "gremlin_1_1_red",
            ("Gremlin Tamer", "create a 1/1 red Gremlin creature token."),
            "Gremlin",
            &["Gremlin"],
            R,
            (1, 1),
            no,
            false,
        ),
        p(
            "merfolk_wizard_1_1_blue",
            ("Stonybrook Schoolmaster", "create a 1/1 blue Merfolk Wizard creature token."),
            "Merfolk Wizard",
            &["Merfolk", "Wizard"],
            U,
            (1, 1),
            no,
            false,
        ),
        p(
            "insect_1_1_black_green_flying",
            ("Broodspinner", "1/1 black and green Insect creature tokens with flying"),
            "Insect",
            &["Insect"],
            BG,
            (1, 1),
            fly,
            false,
        ),
        p(
            "wall_0_4_white_defender",
            ("Builder's Talent", "create a 0/4 white Wall creature token with defender."),
            "Wall",
            &["Wall"],
            W,
            (0, 4),
            Keywords::DEFENDER,
            false,
        ),
        p(
            "wall_0_4_artifact_defender",
            ("The Birth of Meletis", "Create a 0/4 colorless Wall artifact creature token with defender."),
            "Wall",
            &["Wall"],
            C,
            (0, 4),
            Keywords::DEFENDER,
            true,
        ),
        p(
            "kraken_8_8_blue_hexproof",
            ("Kiora Bests the Sea God", "Create an 8/8 blue Kraken creature token with hexproof."),
            "Kraken",
            &["Kraken"],
            U,
            (8, 8),
            Keywords::HEXPROOF,
            false,
        ),
    ]
}

/// This lane's plain grown tokens are exactly as printed (name, colors, types, P/T, keywords, no
/// abilities), and each has its pool row. The quoted text is the maker's own.
#[test]
fn w5_t_grown_tokens_match_their_print() {
    let set = set("CMD").unwrap();
    let ext = include_str!("../../../assets/CMD_oracle_ext.json");
    let base = include_str!("../../../assets/CMD_oracle.json");
    let rows: Vec<serde_json::Value> = [base, ext]
        .iter()
        .flat_map(|j| serde_json::from_str::<Vec<serde_json::Value>>(j).unwrap())
        .collect();
    for p in prints() {
        let k = p.key;
        let (maker, words) = p.maker;
        let card = rows.iter().find(|r| r["name"] == maker);
        let text = card.unwrap_or_else(|| panic!("{maker}"))["oracle_text"].as_str();
        assert!(text.unwrap().contains(words), "{maker}: {words}");
        let d = &set.defs[grown(k)];
        assert!(d.token, "{k}");
        assert_eq!(
            (d.name.as_str(), d.subtypes.join(" ")),
            (p.name, p.subtypes.join(" ")),
            "{k}"
        );
        assert_eq!(d.colors, p.colors, "{k}");
        assert_eq!((d.power, d.toughness), p.pt, "{k}");
        assert_eq!(d.keywords, p.keywords, "{k}");
        let t = d.types;
        assert!(t.creature && !t.legendary && t.artifact == p.artifact, "{k}");
        assert!(!t.enchantment && !t.land && !t.planeswalker, "{k}");
        assert!(d.triggers.is_empty() && d.activated.is_empty(), "{k}");
        assert!(d.statics.is_empty() && d.spell.is_none() && !d.cant_block, "{k}");
    }
}

// ---- The cards whose token was already grown ----

/// Rinoa cast by seat 0 of four (Angelo with her), a Bears beside them, then seat 0's next turn:
/// she attacks seat 2, whose own three creatures mustn't count. The trigger is on the stack, aimed
/// at the Bears.
fn rinoa_attacks_seat_two() -> (Game, ObjId, ObjId, ObjId) {
    let mut g = game_n(4);
    g.multi_combat = true;
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs: Vec<ObjId> = [2, 2, 2, 1, 3]
        .into_iter()
        .map(|q| put(&mut g, q, "Grizzly Bears"))
        .collect();
    let rinoa = hand(&mut g, 0, "Rinoa Heartilly");
    cast_with(&mut g, rinoa, first);
    let angelo = tokens(&g, 0, "Angelo");
    assert_eq!(angelo.len(), 1, "one Angelo");
    assert_eq!(g.obj(angelo[0]).def, grown("angelo"));
    for q in 1..4 {
        assert!(tokens(&g, q, "Angelo").is_empty(), "seat {q}");
    }
    turn_of(&mut g, 7, 0);
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::AttackPlayer(rinoa, 2));
    act(&mut g, Action::FinishAttacks);
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    let offered = object_targets(&g);
    assert!(offered.contains(&bear) && offered.contains(&angelo[0]));
    assert!(!offered.contains(&rinoa), "another");
    assert!(theirs.iter().all(|x| !offered.contains(x)), "you control");
    act(&mut g, Action::Target(obj(bear)));
    assert_eq!(g.power(bear), 2, "not before it resolves");
    (g, rinoa, angelo[0], bear)
}

#[test]
fn rinoa_brings_angelo_and_pumps_by_only_your_creatures() {
    supported("Rinoa Heartilly");
    let (mut g, rinoa, angelo, bear) = rinoa_attacks_seat_two();
    settle(&mut g);
    // Rinoa, Angelo and the Bears; not the five creatures of the other three seats.
    assert_eq!((g.power(bear), g.toughness(bear)), (5, 5));
    assert_eq!((g.power(rinoa), g.toughness(rinoa)), (4, 4));
    assert_eq!((g.power(angelo), g.toughness(angelo)), (1, 1));
    turn_of(&mut g, 8, 1);
    assert_eq!(life(&g), [40, 40, 36, 40], "only seat 2 was attacked");
    assert_eq!((g.power(bear), g.toughness(bear)), (2, 2), "until end of turn");
}

#[test]
fn rinoa_counts_your_creatures_as_the_trigger_resolves() {
    let (mut g, _, angelo, bear) = rinoa_attacks_seat_two();
    murder(&mut g, angelo, first);
    assert!(tokens(&g, 0, "Angelo").is_empty());
    assert_eq!((g.power(bear), g.toughness(bear)), (4, 4), "Rinoa and the Bears");
}

#[test]
fn eager_glyphmage_brings_one_flying_inkling() {
    supported("Eager Glyphmage");
    let mut g = game2();
    let c = hand(&mut g, 0, "Eager Glyphmage");
    cast_with(&mut g, c, first);
    assert_eq!((g.power(c), g.toughness(c)), (3, 3));
    let made = tokens(&g, 0, "Inkling");
    assert_eq!(made.len(), 1);
    assert_eq!(g.obj(made[0]).def, grown("inkling_1_1_white_black_flying"));
    assert_eq!((g.power(made[0]), g.toughness(made[0])), (1, 1));
    assert!(g.keywords(made[0]).has(Keywords::FLYING));
    assert!(tokens(&g, 1, "Inkling").is_empty());
}

/// Seat 1's board for Mutant Chain Reaction: what it can take, then what it can't.
fn chain_reaction_board(g: &mut Game) -> (Vec<ObjId>, Vec<ObjId>) {
    let good = [
        "Sol Ring",
        "Glorious Anthem",
        "Serra Angel",
        "Steel Wall",
        "Ornithopter",
    ];
    let good = good.iter().map(|n| put(g, 1, n)).collect();
    let bear = put(g, 1, "Grizzly Bears");
    let land = named(g, 1, "Plains")[0];
    (good, vec![bear, land])
}

fn one_mutagen(g: &Game) {
    let made = tokens(g, 0, "Mutagen");
    assert_eq!(made.len(), 1);
    assert_eq!(g.obj(made[0]).def, grown("mutagen"));
    assert!(tokens(g, 1, "Mutagen").is_empty(), "the caster's");
}

#[test]
fn mutant_chain_reaction_destroys_each_kind_of_target() {
    supported("Mutant Chain Reaction");
    // An artifact, an enchantment, a flyer, an artifact creature without flying, and one with it.
    for i in 0..5 {
        let mut g = game2();
        let (good, bad) = chain_reaction_board(&mut g);
        let c = hand(&mut g, 0, "Mutant Chain Reaction");
        act(&mut g, Action::Cast(c));
        let offered = object_targets(&g);
        assert!(good.iter().all(|x| offered.contains(x)), "{offered:?}");
        assert!(bad.iter().all(|x| !offered.contains(x)), "{offered:?}");
        act(&mut g, Action::Target(obj(good[i])));
        settle(&mut g);
        for (k, &x) in good.iter().enumerate() {
            let want = if k == i {
                Zone::Graveyard
            } else {
                Zone::Battlefield
            };
            assert_eq!(g.obj(x).zone, want, "target {i}, permanent {k}");
        }
        assert!(bad.iter().all(|&x| g.obj(x).zone == Zone::Battlefield));
        one_mutagen(&g);
    }
}

#[test]
fn mutant_chain_reaction_with_no_target_still_makes_the_mutagen() {
    // Declined with targets there, and cast with none on the battlefield.
    for board in [true, false] {
        let mut g = game2();
        let good = if board {
            chain_reaction_board(&mut g).0
        } else {
            vec![]
        };
        let c = hand(&mut g, 0, "Mutant Chain Reaction");
        act(&mut g, Action::Cast(c));
        assert_eq!(object_targets(&g).is_empty(), !board);
        act(&mut g, Action::No); // asked even with nothing to target
        assert!(!matches!(g.pending, Pending::ChooseTarget(_)));
        settle(&mut g);
        assert_eq!(g.obj(c).zone, Zone::Graveyard, "resolved");
        assert!(good.iter().all(|&x| g.obj(x).zone == Zone::Battlefield));
        one_mutagen(&g);
    }
}

/// CR 608.2b: its only target gone, the spell doesn't resolve, so there's no Mutagen either.
#[test]
fn mutant_chain_reaction_does_nothing_if_its_target_is_gone() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Mutant Chain Reaction");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(angel)));
    murder(&mut g, angel, first);
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert!(tokens(&g, 0, "Mutagen").is_empty());
}

#[test]
fn eusocial_engineering_makes_a_robot_on_your_landfall_only() {
    supported("Eusocial Engineering");
    let mut g = game2();
    let c = hand(&mut g, 0, "Eusocial Engineering");
    cast_with(&mut g, c, first);
    assert!(tokens(&g, 0, "Robot").is_empty());
    let forest = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(forest));
    settle(&mut g);
    let made = tokens(&g, 0, "Robot");
    assert_eq!(made.len(), 1);
    assert_eq!(g.obj(made[0]).def, grown("robot_2_2_artifact"));
    assert!(g.types_of(made[0]).artifact && g.types_of(made[0]).creature);
    assert_eq!((g.power(made[0]), g.toughness(made[0])), (2, 2));
    turn_of(&mut g, 4, 1);
    let theirs = hand(&mut g, 1, "Forest");
    act(&mut g, Action::PlayLand(theirs));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Robot").len(), 1, "an opponent's land");
}

#[test]
fn eusocial_engineering_warps_for_two() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Eusocial Engineering");
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    let forest = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(forest));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Robot").len(), 1);
    advance(&mut g, |g| g.active == 1);
    assert_eq!(g.obj(c).zone, Zone::Exile, "warped");
}

#[test]
fn knight_luminary_brings_a_human_soldier_and_warps() {
    supported("Knight Luminary");
    for warp in [false, true] {
        let mut g = game2();
        let c = hand(&mut g, 0, "Knight Luminary");
        act(
            &mut g,
            if warp {
                Action::CastAlternative(c)
            } else {
                Action::Cast(c)
            },
        );
        settle(&mut g);
        let made = tokens(&g, 0, "Human Soldier");
        assert_eq!(made.len(), 1);
        assert_eq!(g.obj(made[0]).def, grown("human_soldier_1_1_white"));
        assert_eq!((g.power(made[0]), g.toughness(made[0])), (1, 1));
        assert_eq!(g.colors_of(made[0]), W);
        advance(&mut g, |g| g.active == 1);
        let want = if warp { Zone::Exile } else { Zone::Battlefield };
        assert_eq!(g.obj(c).zone, want, "warp {warp}");
        assert_eq!(tokens(&g, 0, "Human Soldier").len(), 1, "the token stays");
    }
}

#[test]
fn endless_foot_assault_sends_a_ninja_at_each_opponent() {
    supported("Endless Foot Assault");
    for seats in [2usize, 4] {
        let mut g = multi(seats);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let foot = hand(&mut g, 0, "Endless Foot Assault");
        act(&mut g, Action::CastX(foot, 1)); // squad paid once
        settle(&mut g);
        assert_eq!(named(&g, 0, "Endless Foot Assault").len(), 2);
        let q = (seats - 2).max(1); // 4 seats: seat 2, not next to the attacker
        attack_with(&mut g, &[bears], q, first);
        let ninjas = tokens(&g, 0, "Ninja");
        assert_eq!(ninjas.len(), 2 * (seats - 1), "{seats} seats: two Assaults");
        assert!(ninjas.iter().all(|&x| g.obj(x).tapped && g.colors_of(x) == B));
        finish_combat(&mut g);
        for p in 1..seats {
            // The Bears (2) at seat q; two Ninjas (1 each) at every opponent.
            let want = if p == q { 36 } else { 38 };
            assert_eq!(life(&g)[p], want, "{seats} seats, player {p}");
        }
    }
}

#[test]
fn roadkill_rodney_brings_copies_that_make_mutagen() {
    supported("Roadkill Rodney");
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = multi(seats);
        let rodney = hand(&mut g, 0, "Roadkill Rodney");
        act(&mut g, Action::CastX(rodney, 2));
        settle(&mut g);
        let all = named(&g, 0, "Roadkill Rodney");
        assert_eq!(all.len(), 3, "squad paid twice");
        assert!(all.iter().all(|&x| g.keywords(x).has(Keywords::DEATHTOUCH)));
        for &x in &all {
            g.objects[x.0 as usize].since_turn = 0;
        }
        attack_with(&mut g, &all, q, first);
        finish_combat(&mut g);
        assert_eq!(life(&g)[q], 34);
        assert_eq!(tokens(&g, 0, "Mutagen").len(), 3, "{seats} seats");
        for p in 1..seats {
            assert!(tokens(&g, p, "Mutagen").is_empty());
        }
    }
}

// ---- The cards whose token this lane grew ----

#[test]
fn wriggling_grub_leaves_two_worms() {
    supported("Wriggling Grub");
    let mut g = game2();
    let grub = put(&mut g, 0, "Wriggling Grub");
    murder(&mut g, grub, first);
    let worms = tokens(&g, 0, "Worm");
    assert_eq!(worms.len(), 2);
    for w in worms {
        assert_eq!(g.obj(w).def, grown("worm_1_1_black_green"));
        assert_eq!(g.colors_of(w), BG);
        assert_eq!((g.power(w), g.toughness(w)), (1, 1));
    }
    assert!(tokens(&g, 1, "Worm").is_empty());
}

#[test]
fn sengir_autocrat_takes_every_serf_with_it() {
    supported("Sengir Autocrat");
    let mut g = game2();
    let theirs = token(&mut g, 1, "serf_0_1_black");
    let c = hand(&mut g, 0, "Sengir Autocrat");
    cast_with(&mut g, c, first);
    let serfs = tokens(&g, 0, "Serf");
    assert_eq!(serfs.len(), 3);
    assert!(serfs
        .iter()
        .all(|&x| g.colors_of(x) == B && (g.power(x), g.toughness(x)) == (0, 1)));
    let bears = put(&mut g, 0, "Grizzly Bears");
    murder(&mut g, c, first);
    assert!(tokens(&g, 0, "Serf").is_empty());
    assert_ne!(g.obj(theirs).zone, Zone::Battlefield, "an opponent's Serf too");
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
}

#[test]
fn robotics_mastery_makes_two_robots_and_pumps() {
    supported("Robotics Mastery");
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let aura = hand(&mut g, 0, "Robotics Mastery");
    assert!(g.def_of(aura).keywords.has(Keywords::FLASH));
    act(&mut g, Action::Cast(aura));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 4));
    let robots = tokens(&g, 0, "Robot");
    assert_eq!(robots.len(), 2);
    for r in robots {
        assert_eq!(g.obj(r).def, grown("robot_1_1_artifact_flying"));
        assert!(g.types_of(r).artifact && g.types_of(r).creature);
        assert_eq!((g.power(r), g.toughness(r)), (1, 1));
        assert!(g.keywords(r).has(Keywords::FLYING));
        assert_eq!(g.colors_of(r), C);
    }
}

#[test]
fn draconautics_engineer_exhausts_each_ability_once() {
    supported("Draconautics Engineer");
    let mut g = game2();
    let eng = put(&mut g, 0, "Draconautics Engineer");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(eng, 0));
    settle(&mut g);
    assert!(g.keywords(bears).has(Keywords::HASTE));
    assert!(!g.keywords(eng).has(Keywords::HASTE), "other creatures");
    assert!(!g.keywords(theirs).has(Keywords::HASTE));
    assert_eq!((g.power(eng), g.toughness(eng)), (3, 3));
    assert!(!g.legal_actions().contains(&Action::Activate(eng, 0)), "once");
    act(&mut g, Action::Activate(eng, 1));
    settle(&mut g);
    let dragon = tokens(&g, 0, "Dinosaur Dragon");
    assert_eq!(dragon.len(), 1);
    assert_eq!(g.obj(dragon[0]).def, grown("dinosaur_dragon_4_4_red_flying"));
    assert_eq!((g.power(dragon[0]), g.toughness(dragon[0])), (4, 4));
    assert!(g.keywords(dragon[0]).has(Keywords::FLYING));
    assert_eq!(g.colors_of(dragon[0]), R);
    assert!(!g.legal_actions().contains(&Action::Activate(eng, 1)), "once");
    turn_of(&mut g, 5, 0);
    assert!(!g.keywords(bears).has(Keywords::HASTE), "until end of turn");
    let l = g.legal_actions();
    assert!(!l.contains(&Action::Activate(eng, 0)) && !l.contains(&Action::Activate(eng, 1)));
}

/// Seat `p` activates its Mind Stone's draw ability (not a mana ability) and it resolves.
fn mind_stone(g: &mut Game, stone: ObjId) {
    let a = Action::Activate(stone, 0);
    assert!(g.legal_actions().contains(&a), "{:?}", g.legal_actions());
    act(g, a);
    settle(g);
    assert_eq!(g.obj(stone).zone, Zone::Graveyard);
}

#[test]
fn wizened_mentor_answers_an_opponents_activation_once_each_turn() {
    supported("Wizened Mentor");
    let mut g = multi(4);
    put(&mut g, 0, "Wizened Mentor");
    let mine = put(&mut g, 0, "Mind Stone");
    mind_stone(&mut g, mine);
    assert!(tokens(&g, 0, "Zombie").is_empty(), "your own activation");
    // Seat 2, not next to seat 0, twice on its turn: one Zombie.
    let stones: Vec<ObjId> = (0..3).map(|_| put(&mut g, 2, "Mind Stone")).collect();
    turn_of(&mut g, 5, 2);
    mind_stone(&mut g, stones[0]);
    let made = tokens(&g, 0, "Zombie");
    assert_eq!(made.len(), 1);
    assert_eq!(g.obj(made[0]).def, grown("zombie_1_1_white"));
    assert_eq!(g.colors_of(made[0]), W);
    mind_stone(&mut g, stones[1]);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 1, "once each turn");
    assert!((1..4).all(|q| tokens(&g, q, "Zombie").is_empty()));
    turn_of(&mut g, 9, 2);
    mind_stone(&mut g, stones[2]);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 2, "a new turn");
}

#[test]
fn namor_makes_merfolk_for_your_noncreature_spells() {
    supported("Namor, Atlantean King");
    let mut g = multi(4);
    put(&mut g, 0, "Namor, Atlantean King");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert!(tokens(&g, 0, "Merfolk").is_empty(), "a creature spell");
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, pick(vec![Target::Player(2)]));
    let stone = hand(&mut g, 0, "Mind Stone");
    cast_with(&mut g, stone, first);
    let made = tokens(&g, 0, "Merfolk");
    assert_eq!(made.len(), 2);
    for &m in &made {
        assert_eq!(g.obj(m).def, grown("merfolk_1_1_blue"));
        assert_eq!((g.power(m), g.toughness(m)), (1, 1));
        assert_eq!(g.colors_of(m), U);
    }
    assert!((1..4).all(|q| tokens(&g, q, "Merfolk").is_empty()));
}

#[test]
fn namor_helps_only_the_others_attacking_the_player_with_more_life() {
    // (the attacked player's life, whether the others get +2/+0); you have 40.
    for (theirs, pumped) in [(41, true), (40, false)] {
        let mut g = multi(4);
        let namor = put(&mut g, 0, "Namor, Atlantean King");
        let v: Vec<ObjId> = (0..2).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
        g.players[1].life = 50; // attacked too, but not by Namor
        g.players[2].life = theirs;
        advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
        for (a, q) in [(namor, 2), (v[0], 2), (v[1], 1)] {
            act(&mut g, Action::AttackPlayer(a, q));
        }
        act(&mut g, Action::FinishAttacks);
        settle(&mut g);
        let of = |g: &Game| -> Vec<i32> { v.iter().map(|&x| g.power(x)).collect() };
        assert_eq!(of(&g), vec![if pumped { 4 } else { 2 }, 2], "{theirs}");
        assert_eq!(g.power(namor), 2, "other creatures");
        turn_of(&mut g, 4, 1);
        assert_eq!(of(&g), vec![2, 2], "until end of turn");
    }
}

const GW: [bool; 5] = [true, false, false, false, true];

#[test]
fn w5_t_tokens_with_abilities_match_their_print() {
    let set = set("CMD").unwrap();
    let monk = &set.defs[grown("monk_1_1_red_prowess")];
    assert_eq!(
        (monk.name.as_str(), monk.power, monk.toughness, monk.colors),
        ("Monk", 1, 1, R)
    );
    assert!(monk.token && monk.types.creature && !monk.types.artifact);
    let elemental = &set.defs[grown("elemental_green_white_your_creatures")];
    assert_eq!((elemental.name.as_str(), elemental.colors), ("Elemental", GW));
    assert!(elemental.token && elemental.types.creature && elemental.keywords == Keywords::NONE);
    let knight = &set.defs[grown("human_knight_2_2_white_artifact_entered")];
    assert_eq!(
        (
            knight.name.as_str(),
            knight.power,
            knight.toughness,
            knight.colors
        ),
        ("Human Knight", 2, 2, W)
    );
    assert_eq!(knight.subtypes.join(" "), "Human Knight");
    assert!(knight.token && knight.types.creature && !knight.types.artifact);
}

#[test]
fn crescent_island_temple_counts_shrines_and_sees_the_next() {
    supported("Crescent Island Temple");
    let mut g = game_with(2, 8);
    put(&mut g, 0, "Honden of Cleansing Fire");
    put(&mut g, 1, "Honden of Life's Web");
    let temple = hand(&mut g, 0, "Crescent Island Temple");
    cast_with(&mut g, temple, first);
    let monks = tokens(&g, 0, "Monk");
    assert_eq!(monks.len(), 2, "your two Shrines, itself included");
    assert_eq!(g.obj(monks[0]).def, grown("monk_1_1_red_prowess"));
    let next = hand(&mut g, 0, "Honden of Infinite Rage");
    cast_with(&mut g, next, first);
    assert_eq!(tokens(&g, 0, "Monk").len(), 3);
    assert_eq!(
        g.power(monks[0]),
        2,
        "prowess: the Honden was a noncreature spell"
    );
    assert_eq!(g.colors_of(monks[0]), R);
    assert!(tokens(&g, 1, "Monk").is_empty());
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(g.power(monks[0]), 2, "a creature spell: no prowess");
    turn_of(&mut g, 4, 1);
    assert_eq!(g.power(monks[0]), 1, "until end of turn");
}

#[test]
fn amphin_mutineer_swaps_a_creature_for_its_controllers_salamander() {
    supported("Amphin Mutineer");
    let mut g = game_n(4);
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let mutineer = hand(&mut g, 0, "Amphin Mutineer");
    act(&mut g, Action::Cast(mutineer));
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert!(
        !object_targets(&g).contains(&mutineer),
        "a Salamander isn't a target"
    );
    run(&mut g, pick(vec![obj(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Exile);
    let made = tokens(&g, 2, "Salamander Warrior");
    assert_eq!(made.len(), 1, "that creature's controller");
    assert_eq!(g.obj(made[0]).def, grown("salamander_warrior_4_3_blue"));
    assert_eq!((g.power(made[0]), g.toughness(made[0])), (4, 3));
    assert_eq!(g.colors_of(made[0]), U);
    assert!([0, 1, 3]
        .iter()
        .all(|&p| tokens(&g, p, "Salamander Warrior").is_empty()));
}

#[test]
fn amphin_mutineer_may_target_nothing_and_has_encore() {
    let mut g = game_n(4);
    let bears = put(&mut g, 1, "Grizzly Bears");
    let stop = |g: &Game| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| !matches!(a, Action::Target(_)))
            .unwrap_or(l[0])
    };
    let mutineer = hand(&mut g, 0, "Amphin Mutineer");
    cast_with(&mut g, mutineer, stop);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert!((0..4).all(|p| tokens(&g, p, "Salamander Warrior").is_empty()));
    let dead = graveyard(&mut g, 0, "Amphin Mutineer");
    turn_of(&mut g, 7, 0);
    act(&mut g, Action::Activate(dead, 0));
    run(&mut g, stop);
    assert_eq!(g.obj(dead).zone, Zone::Exile);
    assert_eq!(tokens(&g, 0, "Amphin Mutineer").len(), 3, "one for each opponent");
}

#[test]
fn abhorrent_overlord_brings_harpies_by_devotion_and_eats_a_creature_each_upkeep() {
    supported("Abhorrent Overlord");
    let mut g = game_with(2, 8);
    put(&mut g, 0, "Phyrexian Arena"); // {1}{B}{B}
    put(&mut g, 1, "Phyrexian Arena"); // not yours
    let overlord = hand(&mut g, 0, "Abhorrent Overlord");
    cast_with(&mut g, overlord, first);
    let harpies = tokens(&g, 0, "Harpy");
    assert_eq!(harpies.len(), 4, "its {{B}}{{B}} and the Arena's");
    for &h in &harpies {
        assert_eq!(g.obj(h).def, grown("harpy_1_1_black_flying"));
        assert!(g.keywords(h).has(Keywords::FLYING) && g.colors_of(h) == B);
    }
    assert!(tokens(&g, 1, "Harpy").is_empty());
    turn_of(&mut g, 4, 1);
    assert_eq!(tokens(&g, 0, "Harpy").len(), 4, "your upkeep only");
    turn_of(&mut g, 5, 0);
    let left = tokens(&g, 0, "Harpy").len() + named(&g, 0, "Abhorrent Overlord").len();
    assert_eq!(left, 4, "one creature sacrificed");
}

#[test]
fn ultron_connives_and_pays_for_a_robot_villain() {
    supported("Ultron, Unlimited");
    for pay in [true, false] {
        let mut g = game2();
        let ultron = put(&mut g, 0, "Ultron, Unlimited");
        for _ in 0..3 {
            g.add_card(0, cid("Grizzly Bears"), Zone::Library);
        }
        attack_with(&mut g, &[ultron], 1, if pay { yes_or_first } else { no_or_first });
        let made = tokens(&g, 0, "Robot Villain");
        assert_eq!(made.len(), usize::from(pay), "paid {pay}");
        if pay {
            assert_eq!(g.obj(made[0]).def, grown("robot_villain_2_2_artifact"));
            assert!(g.types_of(made[0]).artifact && g.colors_of(made[0]) == C);
        }
        // It drew, then discarded (a Plains from the opening hand: no counter).
        assert_eq!(g.players[0].graveyard.len(), 1, "paid {pay}");
        assert_eq!(g.power(ultron), 2, "a land: no counter");
    }
}

#[test]
fn voice_of_resurgence_answers_spells_on_your_turn_and_its_own_death() {
    supported("Voice of Resurgence");
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = game_n(seats);
        let voice = put(&mut g, 0, "Voice of Resurgence");
        put(&mut g, 0, "Grizzly Bears");
        // Seat q bolts Voice on seat 0's turn: one Elemental for the spell, one for the death.
        let bolt = hand(&mut g, q, "Lightning Bolt");
        advance(&mut g, |g| g.pending == Pending::Priority(q));
        assert_eq!(g.active, 0);
        act(&mut g, Action::Cast(bolt));
        run(&mut g, pick(vec![obj(voice)]));
        assert_eq!(g.obj(voice).zone, Zone::Graveyard);
        let made = tokens(&g, 0, "Elemental");
        assert_eq!(made.len(), 2, "{seats} seats");
        for &e in &made {
            assert_eq!(g.obj(e).def, grown("elemental_green_white_your_creatures"));
            assert_eq!(
                (g.power(e), g.toughness(e)),
                (3, 3),
                "the Bears and two Elementals"
            );
            assert_eq!(g.colors_of(e), GW);
        }
        put(&mut g, 0, "Grizzly Bears");
        assert_eq!(g.power(made[0]), 4, "it grows with your creatures");
        put(&mut g, q, "Grizzly Bears");
        assert_eq!(g.power(made[0]), 4, "yours only");
    }
}

#[test]
fn voice_of_resurgence_is_quiet_on_other_turns_and_for_your_spells() {
    let mut g = game_n(4);
    put(&mut g, 0, "Voice of Resurgence");
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, first);
    assert!(tokens(&g, 0, "Elemental").is_empty(), "your own spell");
    turn_of(&mut g, 4, 1);
    let ring = hand(&mut g, 1, "Sol Ring");
    cast_with(&mut g, ring, first);
    assert!(tokens(&g, 0, "Elemental").is_empty(), "their turn");
}

#[test]
fn vernal_sovereign_brings_elementals_that_count_your_creatures() {
    supported("Vernal Sovereign");
    let mut g = game_with(2, 8);
    let sovereign = hand(&mut g, 0, "Vernal Sovereign");
    cast_with(&mut g, sovereign, first);
    put(&mut g, 1, "Grizzly Bears"); // not yours
    let made = tokens(&g, 0, "Elemental");
    assert_eq!(made.len(), 1);
    assert_eq!((g.power(made[0]), g.toughness(made[0])), (2, 2));
    g.objects[sovereign.0 as usize].since_turn = 0;
    attack_with(&mut g, &[sovereign], 1, first);
    let made = tokens(&g, 0, "Elemental");
    assert_eq!(made.len(), 2);
    for x in made {
        assert_eq!((g.power(x), g.toughness(x)), (3, 3));
    }
}

/// The count is a characteristic-defining ability (CR 604.3): counters add to it, and an effect that
/// sets base power and toughness wins over it.
#[test]
fn the_counting_elemental_takes_counters_and_a_set_base() {
    let mut g = game_with(2, 8);
    let x = token(&mut g, 0, "elemental_green_white_your_creatures");
    token(&mut g, 0, "elemental_green_white_your_creatures");
    g.objects[x.0 as usize].counters = 1;
    assert_eq!((g.power(x), g.toughness(x)), (3, 3), "two and a counter");
    let umbra = hand(&mut g, 0, "Octopus Umbra"); // base power and toughness 8/8
    act(&mut g, Action::Cast(umbra));
    run(&mut g, pick(vec![obj(x)]));
    assert_eq!((g.power(x), g.toughness(x)), (9, 9), "8/8 and a counter");
}

#[test]
fn the_prydwen_musters_knights_that_grow_with_artifacts() {
    supported("The Prydwen, Steel Flagship");
    let mut g = game_with(2, 8);
    let ship = hand(&mut g, 0, "The Prydwen, Steel Flagship");
    cast_with(&mut g, ship, first);
    assert!(tokens(&g, 0, "Human Knight").is_empty(), "another artifact");
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, first);
    let knight = tokens(&g, 0, "Human Knight");
    assert_eq!(knight.len(), 1);
    let knight = knight[0];
    assert_eq!(
        g.obj(knight).def,
        grown("human_knight_2_2_white_artifact_entered")
    );
    assert_eq!(g.colors_of(knight), W);
    assert_eq!((g.power(knight), g.toughness(knight)), (4, 4), "this turn");
    turn_of(&mut g, 4, 1);
    assert_eq!((g.power(knight), g.toughness(knight)), (2, 2));
    // Their artifact isn't under your control.
    let theirs = hand(&mut g, 1, "Sol Ring");
    cast_with(&mut g, theirs, first);
    assert_eq!(g.power(knight), 2);
    assert_eq!(tokens(&g, 0, "Human Knight").len(), 1);
    // Another of yours next turn: a second Knight, and both grow.
    turn_of(&mut g, 5, 0);
    let stone = hand(&mut g, 0, "Mind Stone");
    cast_with(&mut g, stone, first);
    let knights = tokens(&g, 0, "Human Knight");
    assert_eq!(knights.len(), 2);
    assert!(knights.iter().all(|&k| g.power(k) == 4), "an artifact entered");
    // Crew 2.
    assert!(!g.types_of(ship).creature);
    act(&mut g, Action::ActivateWith(ship, 0, knight));
    settle(&mut g);
    assert!(g.types_of(ship).creature && g.keywords(ship).has(Keywords::FLYING));
    assert_eq!((g.power(ship), g.toughness(ship)), (6, 6));
}

#[test]
fn fire_navy_trebuchet_lobs_a_boulder_at_the_player_you_choose() {
    supported("Fire Navy Trebuchet");
    let mut g = multi(4);
    let wall = put(&mut g, 0, "Fire Navy Trebuchet");
    let bears = put(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    assert!(
        !g.legal_actions().contains(&Action::AttackPlayer(wall, 1)),
        "defender"
    );
    act(&mut g, Action::AttackPlayer(bears, 1));
    act(&mut g, Action::FinishAttacks);
    // The Boulder attacks seat 2, not next to seat 0, as chosen.
    let mut asked = false;
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::LpPaReselectAttack { .. })) {
            asked = true;
            return Action::ChoosePlayer(2);
        }
        first(g)
    });
    let boulder = tokens(&g, 0, "Ballistic Boulder");
    assert_eq!(boulder.len(), 1);
    let boulder = boulder[0];
    assert_eq!(g.obj(boulder).def, grown("ballistic_boulder"));
    assert!(g.obj(boulder).tapped && g.keywords(boulder).has(Keywords::FLYING));
    assert!(asked, "you choose what it attacks");
    assert_eq!(g.defending_player(boulder), 2);
    finish_combat(&mut g);
    assert_eq!(life(&g), [40, 38, 38, 40]);
    turn_of(&mut g, 4, 1);
    assert_ne!(
        g.obj(boulder).zone,
        Zone::Battlefield,
        "sacrificed at the end step"
    );
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
}

#[test]
fn the_rat_token_cant_block() {
    let set = set("CMD").unwrap();
    let rat = &set.defs[grown("rat_1_1_black_cant_block")];
    assert_eq!(
        (rat.name.as_str(), rat.power, rat.toughness, rat.colors),
        ("Rat", 1, 1, B)
    );
    assert!(rat.token && rat.types.creature && rat.cant_block && rat.triggers.is_empty());
}

#[test]
fn court_of_embereth_hits_each_opponent_while_you_are_the_monarch() {
    supported("Court of Embereth");
    let mut g = multi(4);
    put(&mut g, 0, "Grizzly Bears");
    let court = hand(&mut g, 0, "Court of Embereth");
    cast_with(&mut g, court, first);
    assert_eq!(g.monarch.map(|m| m.0), Some(0));
    turn_of(&mut g, 7, 0);
    let knights = tokens(&g, 0, "Knight");
    assert_eq!(knights.len(), 1);
    assert_eq!(g.obj(knights[0]).def, grown("knight_3_1_red"));
    // The Bears and the new Knight: 2 to each opponent, the far one included.
    assert_eq!(&life(&g)[1..], [38, 38, 38]);
    g.monarch = None;
    turn_of(&mut g, 11, 0);
    assert_eq!(tokens(&g, 0, "Knight").len(), 2);
    assert_eq!(&life(&g)[1..], [38, 38, 38], "not the monarch");
}

#[test]
fn triceraton_commander_makes_x_dinosaurs_and_lifts_the_others() {
    supported("Triceraton Commander");
    let mut g = game_with(2, 8);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Triceraton Commander");
    act(&mut g, Action::CastX(c, 2));
    settle(&mut g);
    let dinos = tokens(&g, 0, "Dinosaur Soldier");
    assert_eq!(dinos.len(), 2, "X = 2");
    assert!(dinos.iter().all(|&x| g.colors_of(x) == W && g.power(x) == 2));
    g.objects[c.0 as usize].since_turn = 0;
    attack_with(&mut g, &[c], 1, first);
    for &x in &dinos {
        assert_eq!((g.power(x), g.toughness(x)), (3, 3));
        assert!(g.keywords(x).has(Keywords::FLYING));
    }
    assert_eq!(g.power(c), 2, "other than this creature");
    assert_eq!(g.power(bears), 2, "not a Dinosaur");
    assert_eq!(g.power(theirs), 6, "not yours");
    turn_of(&mut g, 4, 1);
    assert_eq!(g.power(dinos[0]), 2, "until end of turn");
    assert!(!g.keywords(dinos[0]).has(Keywords::FLYING));
}

#[test]
fn advent_of_the_wurm_makes_a_green_trampler() {
    supported("Advent of the Wurm");
    let mut g = game2();
    let c = hand(&mut g, 0, "Advent of the Wurm");
    cast_with(&mut g, c, first);
    let w = tokens(&g, 0, "Wurm");
    assert_eq!(w.len(), 1);
    assert_eq!(g.obj(w[0]).def, grown("wurm_5_5_green_trample"));
    assert!(g.keywords(w[0]).has(Keywords::TRAMPLE) && g.colors_of(w[0]) == G);
}

#[test]
fn lich_lord_of_unx_makes_zombies_and_drains_by_them() {
    supported("Lich Lord of Unx");
    let mut g = multi(4);
    let lord = put(&mut g, 0, "Lich Lord of Unx");
    act(&mut g, Action::Activate(lord, 0));
    settle(&mut g);
    let z = tokens(&g, 0, "Zombie Wizard");
    assert_eq!(z.len(), 1);
    assert_eq!(g.colors_of(z[0]), UB);
    assert!(g.obj(lord).tapped);
    put(&mut g, 1, "Gravecrawler"); // a Zombie, not yours
    let lib = g.players[2].library.len();
    act(&mut g, Action::Activate(lord, 1));
    run(&mut g, pick(vec![Target::Player(2)]));
    // The Lord and the token.
    assert_eq!(life(&g), [40, 40, 38, 40]);
    assert_eq!(g.players[2].library.len(), lib - 2);
}

#[test]
fn nuisance_engine_makes_a_colorless_pest() {
    supported("Nuisance Engine");
    let mut g = game2();
    let e = put(&mut g, 0, "Nuisance Engine");
    act(&mut g, Action::Activate(e, 0));
    settle(&mut g);
    let p = tokens(&g, 0, "Pest");
    assert_eq!(p.len(), 1);
    assert_eq!(g.obj(p[0]).def, grown("pest_0_1_artifact"));
    assert!(g.obj(e).tapped);
}

#[test]
fn wurmcoil_larva_splits_in_two() {
    supported("Wurmcoil Larva");
    let mut g = game2();
    let larva = put(&mut g, 0, "Wurmcoil Larva");
    murder(&mut g, larva, first);
    let w = tokens(&g, 0, "Phyrexian Wurm");
    assert_eq!(w.len(), 2);
    let mut kinds: Vec<usize> = w.iter().map(|&x| g.obj(x).def).collect();
    kinds.sort();
    let mut want = vec![
        grown("phyrexian_wurm_1_2_black_artifact_deathtouch"),
        grown("phyrexian_wurm_2_1_black_artifact_lifelink"),
    ];
    want.sort();
    assert_eq!(kinds, want);
}

#[test]
fn nimblewright_schematic_makes_a_construct_coming_and_going() {
    supported("Nimblewright Schematic");
    let mut g = game2();
    let c = hand(&mut g, 0, "Nimblewright Schematic");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Construct").len(), 1);
    let dis = hand(&mut g, 0, "Disenchant");
    act(&mut g, Action::Cast(dis));
    run(&mut g, pick(vec![obj(c)]));
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    let made = tokens(&g, 0, "Construct");
    assert_eq!(made.len(), 2);
    assert!(made
        .iter()
        .all(|&x| g.obj(x).def == grown("construct_1_1_artifact")));
}

#[test]
fn totentanz_makes_rats_for_nontoken_deaths_and_arms_an_attacking_rat() {
    supported("Totentanz, Swarm Piper");
    let mut g = game_with(2, 12);
    let tot = put(&mut g, 0, "Totentanz, Swarm Piper");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    murder(&mut g, bears, first);
    let rats = tokens(&g, 0, "Rat");
    assert_eq!(rats.len(), 1);
    murder(&mut g, theirs, first);
    murder(&mut g, rats[0], first);
    assert!(tokens(&g, 0, "Rat").is_empty(), "an opponent's creature; a token");
    murder(&mut g, tot, first);
    let rats = tokens(&g, 0, "Rat");
    assert_eq!(rats.len(), 1, "Totentanz itself");
    assert_eq!(g.obj(rats[0]).def, grown("rat_1_1_black_cant_block"));
    // A Rat attacks; a second Totentanz arms it.
    let tot2 = put(&mut g, 0, "Totentanz, Swarm Piper");
    g.objects[rats[0].0 as usize].since_turn = 0;
    attack_with(&mut g, &[rats[0]], 1, first);
    act(&mut g, Action::Activate(tot2, 0));
    run(&mut g, pick(vec![obj(rats[0])]));
    assert!(g.keywords(rats[0]).has(Keywords::DEATHTOUCH));
}

#[test]
fn voracious_vermin_brings_a_rat_and_grows_on_deaths() {
    supported("Voracious Vermin");
    let mut g = game2();
    let v = hand(&mut g, 0, "Voracious Vermin");
    cast_with(&mut g, v, first);
    let rats = tokens(&g, 0, "Rat");
    assert_eq!(rats.len(), 1);
    assert!(g.def_of(rats[0]).cant_block);
    let theirs = put(&mut g, 1, "Grizzly Bears");
    murder(&mut g, theirs, first);
    assert_eq!(g.power(v), 2, "not yours");
    murder(&mut g, rats[0], first);
    assert_eq!((g.power(v), g.toughness(v)), (3, 2));
}

#[test]
fn iron_man_pumps_attackers_and_answers_red_spells() {
    supported("Iron Man, Tony Stark");
    let mut g = game2();
    put(&mut g, 0, "Iron Man, Tony Stark");
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, pick(vec![Target::Player(1)]));
    let div = hand(&mut g, 0, "Divination");
    cast_with(&mut g, div, first);
    let made = tokens(&g, 0, "Robot Hero");
    assert_eq!(made.len(), 1, "the red spell only");
    assert_eq!(g.obj(made[0]).def, grown("robot_hero_2_1_artifact_flying"));
    let bears = put(&mut g, 0, "Grizzly Bears");
    let home = put(&mut g, 0, "Savannah Lions");
    attack_with(&mut g, &[bears], 1, first);
    assert_eq!(g.power(bears), 3);
    assert_eq!(g.power(home), 2, "attacking only");
}

#[test]
fn stern_lesson_loots_and_leaves_a_tapped_powerstone() {
    supported("Stern Lesson");
    let mut g = game2();
    let n = g.players[0].hand.len();
    let c = hand(&mut g, 0, "Stern Lesson");
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].hand.len(), n + 1, "two drawn, one discarded");
    let stone = tokens(&g, 0, "Powerstone");
    assert_eq!(stone.len(), 1);
    assert!(g.obj(stone[0]).tapped);
}

#[test]
fn blot_out_the_sky_makes_x_inklings_and_wipes_at_six() {
    supported("Blot Out the Sky");
    for x in [2u8, 6] {
        let mut g = game_with(2, 8);
        let ring = put(&mut g, 1, "Sol Ring");
        let anthem = put(&mut g, 0, "Glorious Anthem");
        let bears = put(&mut g, 1, "Grizzly Bears");
        let c = hand(&mut g, 0, "Blot Out the Sky");
        act(&mut g, Action::CastX(c, x));
        settle(&mut g);
        let ink = tokens(&g, 0, "Inkling");
        assert_eq!(ink.len(), x as usize);
        assert!(ink
            .iter()
            .all(|&i| g.obj(i).tapped && g.keywords(i).has(Keywords::FLYING)));
        let gone = x >= 6;
        for p in [ring, anthem] {
            assert_eq!(g.obj(p).zone == Zone::Graveyard, gone, "X = {x}");
        }
        assert_eq!(g.obj(bears).zone, Zone::Battlefield);
        assert_eq!(named(&g, 1, "Plains").len(), 8, "lands stay");
    }
}

#[test]
fn return_of_the_mole_man_mills_and_digs_up_moloids() {
    supported("Return of the Mole Man");
    let mut g = game2();
    let c = hand(&mut g, 0, "Return of the Mole Man");
    cast_with(&mut g, c, first);
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Divination"); // not a permanent card
    let forest = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(forest));
    run(&mut g, yes_or_first);
    assert_eq!(g.players[0].graveyard.len(), 4, "two milled Plains");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    // Two Plains, the Bears and the enchantment itself.
    let moloids = tokens(&g, 0, "Moloid");
    assert_eq!(moloids.len(), 4);
    assert!(moloids.iter().all(|&m| g.obj(m).def == grown("moloid")));
}

#[test]
fn every_lane_w5_t_card_is_supported() {
    // Parked, one line per card (their tokens are grown or were never the only gap):
    // Down, Down to Goblin-town: token grown (goblin_army); the card is left to its own lane (f3).
    // Along the Crooked Way: token grown (goblin_army); the card is left to its own lane (f3).
    // Kavaron Harrier: [needs:other] robot_2_2 exists elsewhere; sacrifice the created token at end of combat.
    // Mordor Trebuchet: [needs:other] Ballistic Boulder is grown; sacrifice at end of combat and the Goblins/Orcs attack trigger.
    // Daring Piracy: [needs:other] exile the created token at the beginning of the next end step.
    // Desculpting Blast: [needs:other] no "can block only creatures with flying" for the Drone token.
    // Pinnacle Emissary: [needs:other] no "can block only creatures with flying" for the Drone token.
    // Station Monitor: [needs:other] no "can block only creatures with flying" for the Drone token.
    // Faerie Slumber Party: [needs:other][needs:count] no "can block only creatures with flying" for the Faerie token.
    // The Fantasticar: [needs:other] becomes-a-creature and same-source checks are only on an unmerged branch.
    // Thrill-Kill Disciple: [needs:cost] squad with a discard cost.
    // Weapons Manufacturing: [needs:other] the Munitions leaves trigger goes to the owner, not the last controller.
    // Rufus Shinra: [needs:branch] no condition for "named Darkstar".
    // Mysterio, Master of Illusion: [needs:other] exiling only "those tokens" when it leaves.
    // Kuja, Genome Sorcerer // Trance Kuja, Fate Defied: [needs:other] Wizard-only damage doubler on the back face.
    // Thomil, the Destroyer: [needs:other] Lord of the Pit must sacrifice "another" creature or take 7.
    // Ovika, Enigma Goliath: [needs:count][needs:other] ward with both mana and life.
    // Raphael, Fiendish Savior: [needs:other] multi-subtype lord (separate statics would double up).
    // The Swarmweaver: [needs:other] delirium lord for Insects and Spiders together.
    // Dark Leo & Shredder: [needs:other] sneak on a permanent.
    // The Last Ronin's Technique: [needs:branch] no sneak-paid condition.
    // Mu Yanling, Wind Rider: [needs:other] no draw trigger for "creatures with flying deal combat damage".
    // Jiang Yanggu, Never Alone: [needs:other] no "untap all tokens you control".
    // Retrieve the Esper: [needs:branch] no cast-from-a-graveyard condition.
    // The Final Days: [needs:branch] no cast-from-a-graveyard condition.
    // Captain Jonathan Archer: [needs:count] creature types among non-Borg creatures.
    // Namor the Sub-Mariner: [needs:count] blue mana symbols in a spell's cost.
    // Tombstone Stairwell: [needs:count] tokens per creature card in each graveyard, linked destruction.
    // Alien Invasion: [needs:count] counters per invasion counter.
    // Fire Nation Occupation: [needs:other] firebending's mana must last until end of combat (the pool empties each step).
    // Judith, Carnage Connoisseur: [needs:other] "that spell gains deathtouch and lifelink".
    // Aya of Alexandria: [needs:other] no "historic creature you control deals combat damage to a player" trigger.
    // Gut, True Soul Zealot: [needs:other] the optional sacrifice must be "another" creature (the shared choice offers Gut).
    // Bonny Pall, Clearcutter: [needs:other] put a land from hand or graveyard onto the battlefield.
    // Sorin the Mirthless: [needs:branch] +1 may reveal, lose life by mana value.
    // Andúril, Flame of the West: [needs:branch] tapped and attacking if the equipped creature is legendary.
    // Token lane T2 (round 2): tokens grown, cards still parked (each in its own lane's file).
    // Mordenkainen: [needs:count][needs:other] Dog Illusion P/T twice the cards in hand (no such token CDA), exchange hand and library; token not grown.
    // Oketra the True: [needs:other] can't attack or block unless you control three other creatures (warrior_1_1_white_vigilance grown).
    // The Phasing of Zhalfir: [needs:other] phased out for as long as you control the Saga (phyrexian_2_2_black grown).
    // Giant Opportunity: [needs:branch] sacrifice two Foods or else three Foods (giant_7_7_green grown).
    // Twisted Sewer-Witch: [needs:count] a Wicked Role attached to each Rat you control (Role effects attach to one target only).
    // Tolsimir Wolfblood: [needs:other] "other green / other white creatures you control" lords (voja_2_2 grown).
    // Molten Birth: [needs:random] coin flip (the base 1/1 red Elemental token already fits).
    // Born to Drive: [needs:count] creatures and/or Vehicles; Pilot token that only crews as though power +2 (the base Pilot also saddles); not grown.
    // Valduk, Keeper of the Flame: [needs:other] exile the tokens at the next end step (elemental_3_1_red_trample_haste grown).
    // Arboreal Alliance: [needs:other] an X/X token from the permanent's own X in its enters trigger (treefolk_x_x_green grown).
    // Rammas Echor, Ancient Shield: [needs:keyword-trigger] granting exalted until end of turn (wall_0_3_white_defender grown).
    // The Mycotyrant: [needs:count] times you descended this turn; P/T by Fungi and/or Saprolings (fungus_1_1_black_cant_block grown).
    // Banishing Slash: [needs:other] no "artifact, enchantment, or tapped creature" target filter (samurai_2_2_white_vigilance grown).
    // Indoctrination Attendant: [needs:branch] may return another permanent you control (no target), if you do (the base Phyrexian Mite fits).
    // Inscription of Insight: [needs:other] target player creates an X/X (X/X tokens go only to you); the base blue Illusion fits.
    // Fearless Liberator: [needs:other] boast (dwarf_berserker_2_1_red grown).
    // Marit Lage's Slumber: [needs:count] ten or more snow permanents (marit_lage grown).
    // Selvala, Eager Trailblazer: [needs:count] mana per different power (mercenary_1_1_red_pump grown).
    // Builder's Talent: [needs:other] Class levels (wall_0_4_white_defender grown).
    // Tolsimir, Friend to Wolves: [needs:other] with its one fight target gone the trigger should not resolve (CR 608.2b: "that creature" isn't a target), but the engine counts the triggering slot and still gains the 3 life (voja_friend_to_elves grown).
    // Jiang Yanggu, Never Alone: mowu grown for a later lane (f3); not scripted here.
    // Drone (1/1 colorless artifact, flying, can block only fliers): not grown, needs core-w5-small's block_only_fliers.
    // Kiora Bests the Sea God: [needs:other] chapter II taps all nonland permanents of target opponent and skips their untap (kraken_8_8_blue_hexproof grown).
    // Token lane T3 (round 3): grown for an ask whose card is still parked, or not grown.
    // Rite of Belzenlok: [needs:other] the Demon's upkeep "sacrifice another creature. If you can't, this token deals 6 damage to you" has no effect (sacrifice another creature, else damage from the source); 0/1 black Cleric and the 6/6 black Demon not grown.
    // Origin of the Hidden Ones: [needs:multiplayer][needs:token=1/1 black Assassin with menace] not grown (not the only gap).
    // Tolsimir, Midnight's Light: [needs:other] no "Whenever a Wolf you control attacks, if this attacked this combat" trigger with the attacker for the block requirement; Voja Fenstalker (legendary 5/5 green and white Wolf, trample) not grown.
    // Psemilla, Meletian Poet: [needs:keyword-trigger][needs:token=2/2 white Nymph enchantment creature] not grown (not the only gap).
    // Chancellor of the Forge: [needs:other][needs:token=1/1 red Phyrexian Goblin with haste] not grown (not the only gap).
    // Daring Piracy: [needs:other] exile the created token at the next end step (core-small2's ExileCreatedAtEnd, not in this base); pirate_1_1_red_menace_haste grown (f3's ask).
    // Valduk, Keeper of the Flame: elemental_3_1_red_trample_haste already grown (T2); waits for core-small2; nothing grown.
    for name in bolt_cards::scripts::W5_T_SCRIPTED {
        supported(name);
    }
}

#[test]
fn amass_goblins_makes_a_goblin_army_shaped_like_the_orc_army() {
    let set = set("CMD").unwrap();
    let orc = set
        .defs
        .iter()
        .find(|d| d.token && d.name == "Orc Army")
        .expect("Orc Army");
    let gob = &set.defs[grown("goblin_army")];
    assert_eq!(gob.name, "Goblin Army");
    assert_eq!(gob.subtypes, ["Goblin", "Army"]);
    assert_eq!(orc.subtypes, ["Orc", "Army"]);
    assert!(gob.token && gob.types.creature && !gob.types.artifact);
    assert_eq!(
        (gob.colors, gob.types, gob.keywords),
        (orc.colors, orc.types, orc.keywords)
    );
    assert_eq!((gob.power, gob.toughness), (orc.power, orc.toughness));
    // You control no Army: amass Goblins 1 (on a made-up sorcery: the Goblin Army cards are other
    // lanes') creates one; amassing again grows it, no second token.
    let mut g = game2();
    let army_def = grown("goblin_army");
    let amass = Effect::Amass {
        subtype: "Goblin",
        n: 1,
        def: army_def,
    };
    let d = CardDef::spell("Test Amass", "{B}", true, Ability::new(vec![], vec![amass]));
    let mut all = g.defs.to_vec();
    all.push(d);
    g.defs = std::sync::Arc::new(all);
    let def = g.defs.len() - 1;
    for _ in 0..2 {
        let c = g.add_card(0, def, Zone::Hand);
        cast_with(&mut g, c, first);
    }
    let army = tokens(&g, 0, "Goblin Army");
    assert_eq!(army.len(), 1);
    assert_eq!(g.obj(army[0]).def, army_def);
    assert!(g.has_subtype(army[0], "Goblin") && g.has_subtype(army[0], "Army"));
    assert_eq!((g.power(army[0]), g.toughness(army[0])), (2, 2));
}

// ---- Round 4 ----

#[test]
fn round_four_tokens_with_abilities_match_their_print() {
    let set = set("CMD").unwrap();
    let soldier = &set.defs[grown("human_soldier_1_1_green_white_training")];
    assert_eq!(
        (
            soldier.name.as_str(),
            soldier.subtypes.join(" "),
            soldier.power,
            soldier.toughness,
            soldier.colors
        ),
        ("Human Soldier", "Human Soldier".to_string(), 1, 1, GW)
    );
    assert!(
        soldier.token
            && soldier.types.creature
            && !soldier.types.artifact
            && soldier.keywords == Keywords::NONE
    );
    let elves = &set.defs[grown("llanowar_elves")];
    assert_eq!(
        (
            elves.name.as_str(),
            elves.subtypes.join(" "),
            elves.power,
            elves.toughness,
            elves.colors
        ),
        ("Llanowar Elves", "Elf Druid".to_string(), 1, 1, G)
    );
    assert!(elves.token && elves.types.creature && !elves.types.land && elves.keywords == Keywords::NONE);
    assert!(elves.mana.is_some() && elves.triggers.is_empty() && elves.activated.is_empty());
}

#[test]
fn torens_makes_training_soldiers_for_creature_spells() {
    supported("Torens, Fist of the Angels");
    let mut g = game2();
    let torens = put(&mut g, 0, "Torens, Fist of the Angels");
    let div = hand(&mut g, 0, "Divination");
    cast_with(&mut g, div, first);
    assert!(tokens(&g, 0, "Human Soldier").is_empty(), "not a creature spell");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    let soldiers = tokens(&g, 0, "Human Soldier");
    assert_eq!(soldiers.len(), 1);
    let soldier = soldiers[0];
    assert_eq!(
        g.obj(soldier).def,
        grown("human_soldier_1_1_green_white_training")
    );
    for x in [bears, soldier] {
        g.objects[x.0 as usize].since_turn = 0;
    }
    attack_with(&mut g, &[torens, soldier, bears], 1, first);
    assert_eq!(g.obj(soldier).counters, 1, "trained beside the 2/2 Bears");
    assert_eq!(g.obj(torens).counters, 0, "2/2 beside 2/2: no greater power");
}

#[test]
fn baron_bertram_makes_one_rogue_a_turn_and_eats_another_for_a_card() {
    supported("Baron Bertram Graywater");
    let mut g = game2();
    let baron = put(&mut g, 0, "Baron Bertram Graywater");
    let alarm = hand(&mut g, 0, "Dragon Fodder");
    cast_with(&mut g, alarm, first);
    let rogues = tokens(&g, 0, "Vampire Rogue");
    assert_eq!(
        rogues.len(),
        1,
        "two Goblins at once: one trigger, and the Rogue's own entry is the same turn"
    );
    assert_eq!(g.obj(rogues[0]).def, grown("vampire_rogue_1_1_black_lifelink"));
    let alarm = hand(&mut g, 0, "Dragon Fodder");
    cast_with(&mut g, alarm, first);
    assert_eq!(tokens(&g, 0, "Vampire Rogue").len(), 1, "only once each turn");
    turn_of(&mut g, 5, 0);
    let alarm = hand(&mut g, 0, "Dragon Fodder");
    cast_with(&mut g, alarm, first);
    assert_eq!(tokens(&g, 0, "Vampire Rogue").len(), 2, "a new turn");
    let cards = g.players[0].hand.len();
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::ActivateWith(baron, 0, rogues[0])));
    assert!(
        !legal.contains(&Action::ActivateWith(baron, 0, baron)),
        "another creature"
    );
    act(&mut g, Action::ActivateWith(baron, 0, rogues[0]));
    settle(&mut g);
    assert_eq!(g.obj(rogues[0]).zone, Zone::Gone);
    assert_eq!(g.players[0].hand.len(), cards + 1);
}

#[test]
fn llanowar_mentor_discards_for_a_llanowar_elves_that_taps_for_green() {
    supported("Llanowar Mentor");
    let mut g = game2();
    let mentor = put(&mut g, 0, "Llanowar Mentor");
    let div = hand(&mut g, 0, "Divination");
    act(&mut g, Action::ActivateWith(mentor, 0, div));
    run(&mut g, first);
    assert_eq!(g.obj(div).zone, Zone::Graveyard, "the discarded card");
    assert!(g.obj(mentor).tapped);
    let elves = named(&g, 0, "Llanowar Elves");
    assert_eq!(elves.len(), 1);
    assert_eq!(g.obj(elves[0]).def, grown("llanowar_elves"));
}

fn mode(m: u8) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let legal = g.legal_actions();
        if legal.contains(&Action::Mode(m)) {
            Action::Mode(m)
        } else if let Some(&a) = legal.iter().find(|a| matches!(a, Action::Pick(_))) {
            a
        } else {
            first(g)
        }
    }
}

#[test]
fn kura_dies_into_lands_or_a_spirit_as_big_as_your_lands() {
    supported("Kura, the Boundless Sky");
    let mut g = game2();
    let kura = put(&mut g, 0, "Kura, the Boundless Sky");
    let lands = g.permanents(0).filter(|&x| g.types_of(x).land).count() as i32;
    murder(&mut g, kura, mode(1));
    let spirits = tokens(&g, 0, "Spirit");
    assert_eq!(spirits.len(), 1);
    assert_eq!(g.obj(spirits[0]).def, grown("spirit_x_x_green"));
    assert_eq!((g.power(spirits[0]), g.toughness(spirits[0])), (lands, lands));
    let mut g = game2();
    let kura = put(&mut g, 0, "Kura, the Boundless Sky");
    let (cards, library) = (g.players[0].hand.len(), g.players[0].library.len());
    murder(&mut g, kura, mode(0));
    assert!(tokens(&g, 0, "Spirit").is_empty());
    assert_eq!(g.players[0].hand.len(), cards + 3, "three Plains");
    assert_eq!(g.players[0].library.len(), library - 3);
}

// ---- Token lane T2 (round 2 of the token asks) ----

/// T2's grown tokens with a name, a supertype, an ability or no creature type, against their print.
#[test]
fn t2_tokens_with_more_than_keywords_match_their_print() {
    let set = set("CMD").unwrap();
    let def = |k: &str| &set.defs[grown(k)];
    for (k, name, pt) in [
        ("voja_friend_to_elves", "Voja, Friend to Elves", (3, 3)),
        ("voja_2_2", "Voja", (2, 2)),
    ] {
        let d = def(k);
        assert_eq!(
            (d.name.as_str(), d.subtypes.join(" "), d.colors),
            (name, "Wolf".to_string(), GW)
        );
        assert_eq!((d.power, d.toughness), pt);
        assert!(d.token && d.types.creature && d.types.legendary && d.keywords == Keywords::NONE);
    }
    let mowu = def("mowu");
    assert_eq!(
        (mowu.name.as_str(), mowu.subtypes.join(" "), mowu.colors),
        ("Mowu", "Dog".to_string(), G)
    );
    assert_eq!((mowu.power, mowu.toughness), (3, 3));
    assert!(mowu.token && mowu.types.creature && mowu.types.legendary && mowu.keywords == Keywords::NONE);
    let lage = def("marit_lage");
    assert_eq!(
        (lage.name.as_str(), lage.subtypes.join(" "), lage.colors),
        ("Marit Lage", "Avatar".to_string(), B)
    );
    assert_eq!((lage.power, lage.toughness), (20, 20));
    assert!(lage.types.legendary && lage.keywords == Keywords::FLYING.with(Keywords::INDESTRUCTIBLE));
    let phobos = def("phobos");
    assert_eq!(
        (phobos.name.as_str(), phobos.subtypes.join(" "), phobos.colors),
        ("Phobos", "Horse".to_string(), R)
    );
    assert_eq!((phobos.power, phobos.toughness), (3, 2));
    assert!(phobos.types.legendary && phobos.keywords == Keywords::NONE);
    let fungus = def("fungus_1_1_black_cant_block");
    assert_eq!(
        (
            fungus.name.as_str(),
            fungus.colors,
            fungus.power,
            fungus.toughness
        ),
        ("Fungus", B, 1, 1)
    );
    assert!(fungus.cant_block && !fungus.types.legendary && fungus.activated.is_empty());
    let merc = def("mercenary_1_1_red_pump");
    assert_eq!(
        (merc.name.as_str(), merc.colors, merc.power, merc.toughness),
        ("Mercenary", R, 1, 1)
    );
    assert_eq!(merc.activated.len(), 1);
    let a = &merc.activated[0];
    assert!(a.tap && a.sorcery && a.mana == bolt_core::ManaCost::default());
    let zep = def("zeppelin");
    assert_eq!(
        (zep.name.as_str(), zep.subtypes.join(" "), zep.colors),
        ("Zeppelin", "Vehicle".to_string(), C)
    );
    assert_eq!((zep.power, zep.toughness, zep.keywords), (5, 5, Keywords::FLYING));
    assert!(zep.token && zep.types.artifact && !zep.types.creature);
    assert_eq!(zep.activated.iter().map(|a| a.crew).collect::<Vec<_>>(), [3]);
}

#[test]
fn master_of_waves_makes_elementals_by_devotion_that_live_on_its_lord() {
    supported("Master of Waves");
    let mut g = game2();
    let first_master = put(&mut g, 0, "Master of Waves");
    let c = hand(&mut g, 0, "Master of Waves");
    cast_with(&mut g, c, first);
    // Devotion to blue: {U} on each Master.
    let els = tokens(&g, 0, "Elemental");
    assert_eq!(els.len(), 2);
    for &e in &els {
        assert_eq!(g.obj(e).def, grown("elemental_1_0_blue"));
        assert_eq!(g.colors_of(e), U);
        assert_eq!((g.power(e), g.toughness(e)), (3, 2), "1/0 and two lords");
    }
    assert_eq!((g.power(c), g.toughness(c)), (2, 1), "not an Elemental");
    // Protection from red: no Lightning Bolt at a Master.
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    let offered = object_targets(&g);
    assert!(!offered.contains(&c) && !offered.contains(&first_master));
    assert!(offered.contains(&els[0]));
    act(&mut g, Action::Target(obj(els[0])));
    settle(&mut g);
    murder(&mut g, first_master, first);
    let left = tokens(&g, 0, "Elemental");
    assert_eq!(left.len(), 1);
    assert_eq!((g.power(left[0]), g.toughness(left[0])), (2, 1));
    murder(&mut g, c, first);
    assert!(tokens(&g, 0, "Elemental").is_empty(), "1/0s without a lord");
}

#[test]
fn gelatinous_genesis_makes_x_oozes_of_size_x() {
    supported("Gelatinous Genesis");
    for x in [1u8, 3] {
        let mut g = game_with(2, 8);
        let c = hand(&mut g, 0, "Gelatinous Genesis");
        act(&mut g, Action::CastX(c, x));
        settle(&mut g);
        let oozes = tokens(&g, 0, "Ooze");
        assert_eq!(oozes.len(), x as usize);
        for o in oozes {
            assert_eq!(g.obj(o).def, grown("ooze_x_x_green"));
            assert_eq!((g.power(o), g.toughness(o)), (x as i32, x as i32));
            assert_eq!(g.colors_of(o), G);
        }
    }
}

#[test]
fn rakka_mar_makes_hasty_elementals() {
    supported("Rakka Mar");
    let mut g = game2();
    let rakka = put(&mut g, 0, "Rakka Mar");
    act(&mut g, Action::Activate(rakka, 0));
    settle(&mut g);
    assert!(g.obj(rakka).tapped);
    let made = tokens(&g, 0, "Elemental");
    assert_eq!(made.len(), 1);
    assert_eq!(g.obj(made[0]).def, grown("elemental_3_1_red_haste"));
    assert!(g.keywords(made[0]).has(Keywords::HASTE));
}

#[test]
fn hellspur_posse_boss_hastes_other_outlaws_and_its_mercenaries_pump() {
    supported("Hellspur Posse Boss");
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = token(&mut g, 1, "mercenary_1_1_red_pump");
    let c = hand(&mut g, 0, "Hellspur Posse Boss");
    cast_with(&mut g, c, first);
    let mercs = tokens(&g, 0, "Mercenary");
    assert_eq!(mercs.len(), 2);
    assert!(mercs
        .iter()
        .all(|&m| g.keywords(m).has(Keywords::HASTE) && g.colors_of(m) == R));
    assert!(!g.keywords(c).has(Keywords::HASTE), "other outlaws: it's a Rogue");
    assert!(!g.keywords(bears).has(Keywords::HASTE) && !g.keywords(theirs).has(Keywords::HASTE));
    // Hasty, so a fresh Mercenary can tap: +1/+0 to a creature you control.
    act(&mut g, Action::Activate(mercs[0], 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&bears) && !offered.contains(&theirs));
    act(&mut g, Action::Target(obj(bears)));
    settle(&mut g);
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 2));
    assert!(g.obj(mercs[0]).tapped);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.power(bears), 2, "until end of turn");
}

#[test]
fn sprouting_renewal_makes_an_elf_knight_or_destroys_an_artifact() {
    supported("Sprouting Renewal");
    let mut g = game2();
    let c = hand(&mut g, 0, "Sprouting Renewal");
    assert!(g.def_of(c).mana_ext.convoke);
    act(&mut g, Action::CastModal(c, 0));
    settle(&mut g);
    let knight = tokens(&g, 0, "Elf Knight");
    assert_eq!(knight.len(), 1);
    assert_eq!(
        g.obj(knight[0]).def,
        grown("elf_knight_2_2_green_white_vigilance")
    );
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Sprouting Renewal");
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, pick(vec![obj(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Elf Knight").len(), 1);
}

#[test]
fn dwarven_hammer_may_pay_for_an_armed_dwarf() {
    supported("Dwarven Hammer");
    for pay in [true, false] {
        let mut g = game2();
        let c = hand(&mut g, 0, "Dwarven Hammer");
        cast_with(&mut g, c, if pay { yes_or_first } else { no_or_first });
        let dwarf = tokens(&g, 0, "Dwarf Berserker");
        assert_eq!(dwarf.len(), pay as usize);
        if pay {
            let d = dwarf[0];
            assert_eq!(g.obj(d).def, grown("dwarf_berserker_2_1_red"));
            assert_eq!(g.obj(c).attached_to.map(|a| a.0), Some(d));
            assert_eq!((g.power(d), g.toughness(d)), (5, 1));
            assert!(g.keywords(d).has(Keywords::TRAMPLE));
        } else {
            assert!(g.obj(c).attached_to.is_none());
        }
    }
}

#[test]
fn citizens_crowbar_arms_a_citizen_that_can_cash_it_in() {
    supported("Citizen's Crowbar");
    let mut g = game2();
    let c = hand(&mut g, 0, "Citizen's Crowbar");
    cast_with(&mut g, c, first);
    let citizen = tokens(&g, 0, "Citizen");
    assert_eq!(citizen.len(), 1);
    let citizen = citizen[0];
    assert_eq!(g.colors_of(citizen), GW);
    assert_eq!(g.obj(c).attached_to.map(|a| a.0), Some(citizen));
    assert_eq!((g.power(citizen), g.toughness(citizen)), (2, 2));
    let anthem = put(&mut g, 1, "Glorious Anthem");
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![obj(anthem)]));
    assert_eq!(g.obj(anthem).zone, Zone::Graveyard);
    assert_eq!(g.obj(c).zone, Zone::Graveyard, "sacrificed");
    assert!(g.obj(citizen).tapped);
    assert_eq!((g.power(citizen), g.toughness(citizen)), (1, 1));
}

#[test]
fn nezumi_linkbreaker_and_prickly_pair_leave_a_mercenary() {
    supported("Nezumi Linkbreaker");
    supported("Prickly Pair");
    let mut g = game2();
    let rat = put(&mut g, 0, "Nezumi Linkbreaker");
    murder(&mut g, rat, first);
    assert_eq!(tokens(&g, 0, "Mercenary").len(), 1);
    let pair = hand(&mut g, 0, "Prickly Pair");
    cast_with(&mut g, pair, first);
    let mercs = tokens(&g, 0, "Mercenary");
    assert_eq!(mercs.len(), 2);
    assert!(mercs
        .iter()
        .all(|&m| g.obj(m).def == grown("mercenary_1_1_red_pump")));
    assert!(tokens(&g, 1, "Mercenary").is_empty());
}

#[test]
fn zuko_makes_a_red_soldier_for_red_spells_only() {
    supported("Zuko, Avatar Hunter");
    let mut g = game2();
    put(&mut g, 0, "Zuko, Avatar Hunter");
    let div = hand(&mut g, 0, "Divination");
    cast_with(&mut g, div, first);
    assert!(tokens(&g, 0, "Soldier").is_empty());
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    settle(&mut g);
    let made = tokens(&g, 0, "Soldier");
    assert_eq!(made.len(), 1);
    assert_eq!(g.obj(made[0]).def, grown("soldier_2_2_red"));
    assert_eq!(g.colors_of(made[0]), R);
}

#[test]
fn flaxen_intruder_hits_seat_two_and_trades_itself_for_an_artifact() {
    supported("Flaxen Intruder // Welcome Home");
    let mut g = multi(4);
    let f = put(&mut g, 0, "Flaxen Intruder // Welcome Home");
    let rings: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Sol Ring")).collect();
    attack_with(&mut g, &[f], 2, first);
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    act(&mut g, Action::Yes);
    run(&mut g, pick(vec![obj(rings[1])]));
    assert_eq!(life(&g), [40, 40, 39, 40]);
    assert_eq!(g.obj(f).zone, Zone::Graveyard, "sacrificed");
    assert_eq!(g.obj(rings[1]).zone, Zone::Graveyard);
    assert!([0, 2].iter().all(|&i| g.obj(rings[i]).zone == Zone::Battlefield));
    // Declined: it stays, nothing is destroyed.
    let mut g = game2();
    let f = put(&mut g, 0, "Flaxen Intruder // Welcome Home");
    let ring = put(&mut g, 1, "Sol Ring");
    attack_with(&mut g, &[f], 1, first);
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    act(&mut g, Action::No);
    finish_combat(&mut g);
    assert_eq!(g.obj(f).zone, Zone::Battlefield);
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    // Welcome Home: three green Bears, then the Intruder from exile.
    let mut g = game_with(2, 8);
    let c = hand(&mut g, 0, "Flaxen Intruder // Welcome Home");
    act(&mut g, Action::CastOmen(c));
    settle(&mut g);
    let bears = tokens(&g, 0, "Bear");
    assert_eq!(bears.len(), 3);
    assert!(bears.iter().all(|&b| g.colors_of(b) == G && g.power(b) == 2));
    assert_eq!(g.obj(c).zone, Zone::Exile);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
}

#[test]
fn gremlin_tamer_answers_your_enchantments() {
    supported("Gremlin Tamer");
    let mut g = game2();
    put(&mut g, 0, "Gremlin Tamer");
    let anthem = hand(&mut g, 0, "Glorious Anthem");
    cast_with(&mut g, anthem, first);
    let made = tokens(&g, 0, "Gremlin");
    assert_eq!(made.len(), 1);
    assert_eq!(g.obj(made[0]).def, grown("gremlin_1_1_red"));
    turn_of(&mut g, 4, 1);
    let theirs = hand(&mut g, 1, "Glorious Anthem");
    cast_with(&mut g, theirs, first);
    assert_eq!(tokens(&g, 0, "Gremlin").len(), 1, "an opponent's enchantment");
}

#[test]
fn stonybrook_schoolmaster_may_make_a_wizard_when_tapped() {
    supported("Stonybrook Schoolmaster");
    for yes in [true, false] {
        let mut g = game2();
        let s = put(&mut g, 0, "Stonybrook Schoolmaster");
        attack_with(&mut g, &[s], 1, if yes { yes_or_first } else { no_or_first });
        let made = tokens(&g, 0, "Merfolk Wizard");
        assert_eq!(made.len(), yes as usize);
        if yes {
            assert_eq!(g.obj(made[0]).def, grown("merfolk_wizard_1_1_blue"));
        }
    }
}

#[test]
fn broodspinner_counts_card_types_with_itself_in_the_graveyard() {
    supported("Broodspinner");
    let mut g = game_with(2, 8);
    let spider = put(&mut g, 0, "Broodspinner");
    for name in ["Plains", "Divination", "Glorious Anthem"] {
        graveyard(&mut g, 0, name);
    }
    graveyard(&mut g, 1, "Sol Ring"); // not your graveyard
    act(&mut g, Action::Activate(spider, 0));
    settle(&mut g);
    assert_eq!(g.obj(spider).zone, Zone::Graveyard);
    // Land, sorcery, enchantment and the creature just sacrificed.
    let insects = tokens(&g, 0, "Insect");
    assert_eq!(insects.len(), 4);
    for i in insects {
        assert_eq!(g.obj(i).def, grown("insect_1_1_black_green_flying"));
        assert_eq!(g.colors_of(i), BG);
        assert!(g.keywords(i).has(Keywords::FLYING));
    }
    // Its enters trigger surveils two.
    let c = hand(&mut g, 0, "Broodspinner");
    let (library, yard) = (g.players[0].library.len(), g.players[0].graveyard.len());
    let mut asked = false;
    cast_with(&mut g, c, |g| {
        asked |= matches!(g.pending, Pending::Decide(_));
        first(g)
    });
    assert!(asked, "the surveil choice is the player's");
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    let after = g.players[0].library.len() + g.players[0].graveyard.len();
    assert_eq!(after, library + yard, "looked at, not drawn");
}

#[test]
fn the_spear_of_leonidas_offers_double_strike_phobos_or_a_rummage() {
    supported("The Spear of Leonidas");
    let setup = || {
        let mut g = game2();
        let bears = put(&mut g, 0, "Grizzly Bears");
        let spear = put(&mut g, 0, "The Spear of Leonidas");
        act(&mut g, Action::Activate(spear, 0));
        run(&mut g, pick(vec![obj(bears)]));
        assert_eq!(g.obj(spear).attached_to.map(|a| a.0), Some(bears));
        (g, bears)
    };
    let (mut g, bears) = setup();
    attack_with(&mut g, &[bears], 1, mode(0));
    assert!(g.keywords(bears).has(Keywords::DOUBLE_STRIKE));
    finish_combat(&mut g);
    assert_eq!(life(&g), [40, 36], "2 twice");
    let (mut g, bears) = setup();
    attack_with(&mut g, &[bears], 1, mode(1));
    let phobos = tokens(&g, 0, "Phobos");
    assert_eq!(phobos.len(), 1);
    assert_eq!(g.obj(phobos[0]).def, grown("phobos"));
    assert!(g.types_of(phobos[0]).legendary && g.colors_of(phobos[0]) == R);
    let (mut g, bears) = setup();
    for _ in 0..2 {
        hand(&mut g, 0, "Divination");
    }
    let (cards, yard) = (g.players[0].hand.len(), g.players[0].graveyard.len());
    attack_with(&mut g, &[bears], 1, mode(2));
    assert_eq!(g.players[0].hand.len(), cards, "two discarded, two drawn");
    assert_eq!(g.players[0].graveyard.len(), yard + 2);
}

#[test]
fn lita_untaps_your_other_artifact_creatures_and_builds_a_zeppelin() {
    supported("Lita, Mechanical Engineer");
    let mut g = game_with(2, 8);
    let lita = put(&mut g, 0, "Lita, Mechanical Engineer");
    let thopter = put(&mut g, 0, "Ornithopter");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Ornithopter");
    for x in [thopter, bears, ring, theirs] {
        g.objects[x.0 as usize].tapped = true;
    }
    act(&mut g, Action::Activate(lita, 0));
    settle(&mut g);
    assert!(g.obj(lita).tapped);
    let zep = tokens(&g, 0, "Zeppelin");
    assert_eq!(zep.len(), 1);
    let zep = zep[0];
    assert_eq!(g.obj(zep).def, grown("zeppelin"));
    assert!(g.types_of(zep).artifact && !g.types_of(zep).creature);
    advance(&mut g, |g| g.step == Step::Cleanup || g.active == 1);
    assert!(!g.obj(thopter).tapped, "another artifact creature");
    assert!(g.obj(lita).tapped, "other");
    assert!(g.obj(bears).tapped && g.obj(ring).tapped && g.obj(theirs).tapped);
    // Crew 3.
    turn_of(&mut g, 5, 0);
    let angel = put(&mut g, 0, "Serra Angel");
    act(&mut g, Action::ActivateWith(zep, 0, angel));
    settle(&mut g);
    assert!(g.obj(angel).tapped);
    assert!(g.types_of(zep).creature && g.keywords(zep).has(Keywords::FLYING));
    assert_eq!((g.power(zep), g.toughness(zep)), (5, 5));
}

#[test]
fn the_birth_of_meletis_finds_a_plains_builds_a_wall_and_gains_two() {
    supported("The Birth of Meletis");
    let mut g = game2();
    let saga = hand(&mut g, 0, "The Birth of Meletis");
    let (cards, library) = (g.players[0].hand.len(), g.players[0].library.len());
    cast_with(&mut g, saga, first);
    assert_eq!(g.players[0].hand.len(), cards, "the saga out, a Plains in");
    assert_eq!(g.players[0].library.len(), library - 1);
    turn_of(&mut g, 5, 0);
    let wall = tokens(&g, 0, "Wall");
    assert_eq!(wall.len(), 1);
    assert_eq!(g.obj(wall[0]).def, grown("wall_0_4_artifact_defender"));
    assert!(g.types_of(wall[0]).artifact && g.keywords(wall[0]).has(Keywords::DEFENDER));
    assert_eq!(life(&g), [40, 40]);
    turn_of(&mut g, 7, 0);
    assert_eq!(life(&g), [42, 40]);
    assert_eq!(g.obj(saga).zone, Zone::Graveyard);
}

// ---- Token lane T3 (round 3) ----

/// Lane T3's plain grown tokens, from their makers' text.
fn t3_prints() -> Vec<Print> {
    let p = |key, maker, name, subtypes, colors, pt, keywords, artifact| Print {
        key,
        maker,
        name,
        subtypes,
        colors,
        pt,
        keywords,
        artifact,
    };
    let (no, haste) = (Keywords::NONE, Keywords::HASTE);
    vec![
        p(
            "zombie_3_3_artifact",
            (
                "Ashnod, Flesh Mechanist",
                "Create a tapped 3/3 colorless Zombie artifact creature token.",
            ),
            "Zombie",
            &["Zombie"],
            C,
            (3, 3),
            no,
            true,
        ),
        p(
            "human_rogue_1_1_white",
            (
                "Distract the Guards",
                "Create three 1/1 white Human Rogue creature tokens.",
            ),
            "Human Rogue",
            &["Human", "Rogue"],
            W,
            (1, 1),
            no,
            false,
        ),
        p(
            "zombie_giant_5_5_black",
            (
                "Quest for the Gravelord",
                "Create a 5/5 black Zombie Giant creature token.",
            ),
            "Zombie Giant",
            &["Zombie", "Giant"],
            B,
            (5, 5),
            no,
            false,
        ),
        p(
            "spider_2_1_black_reach_menace",
            (
                "Drider",
                "create a 2/1 black Spider creature token with reach and menace.",
            ),
            "Spider",
            &["Spider"],
            B,
            (2, 1),
            Keywords::REACH.with(Keywords::MENACE),
            false,
        ),
        p(
            "soldier_1_1_red_haste",
            (
                "Akroan Crusader",
                "create a 1/1 red Soldier creature token with haste.",
            ),
            "Soldier",
            &["Soldier"],
            R,
            (1, 1),
            haste,
            false,
        ),
        p(
            "metallic_sliver",
            (
                "Sliversmith",
                "Create a 1/1 colorless Sliver artifact creature token named Metallic Sliver.",
            ),
            "Metallic Sliver",
            &["Sliver"],
            C,
            (1, 1),
            no,
            true,
        ),
        p(
            "dinosaur_1_1_red_haste",
            (
                "Forbidden Friendship",
                "Create a 1/1 red Dinosaur creature token with haste",
            ),
            "Dinosaur",
            &["Dinosaur"],
            R,
            (1, 1),
            haste,
            false,
        ),
        p(
            "hellion_4_4_red_haste",
            (
                "Hellion Crucible",
                "Create a 4/4 red Hellion creature token with haste.",
            ),
            "Hellion",
            &["Hellion"],
            R,
            (4, 4),
            haste,
            false,
        ),
        p(
            "pirate_1_1_red_menace_haste",
            (
                "Daring Piracy",
                "create a 1/1 red Pirate creature token with menace and haste.",
            ),
            "Pirate",
            &["Pirate"],
            R,
            (1, 1),
            Keywords::MENACE.with(Keywords::HASTE),
            false,
        ),
    ]
}

/// Lane T3's grown tokens are exactly as printed, each with its pool row.
#[test]
fn t3_grown_tokens_match_their_print() {
    let set = set("CMD").unwrap();
    let ext = include_str!("../../../assets/CMD_oracle_ext.json");
    let rows: Vec<serde_json::Value> = serde_json::from_str(ext).unwrap();
    for p in t3_prints() {
        let k = p.key;
        let (maker, words) = p.maker;
        let card = rows.iter().find(|r| r["name"] == maker);
        let text = card.unwrap_or_else(|| panic!("{maker}"))["oracle_text"].as_str();
        assert!(text.unwrap().contains(words), "{maker}: {words}");
        assert!(rows.iter().any(|r| r["token"] == k), "{k} has its row");
        let d = &set.defs[grown(k)];
        assert!(d.token, "{k}");
        assert_eq!(
            (d.name.as_str(), d.subtypes.join(" ")),
            (p.name, p.subtypes.join(" ")),
            "{k}"
        );
        assert_eq!(d.colors, p.colors, "{k}");
        assert_eq!((d.power, d.toughness), p.pt, "{k}");
        assert_eq!(d.keywords, p.keywords, "{k}");
        let t = d.types;
        assert!(t.creature && !t.legendary && t.artifact == p.artifact, "{k}");
        assert!(!t.enchantment && !t.land && !t.planeswalker, "{k}");
        assert!(d.triggers.is_empty() && d.activated.is_empty(), "{k}");
        assert!(d.statics.is_empty() && d.spell.is_none() && !d.cant_block, "{k}");
    }
    let keys = bolt_cards::scripts::GROWN_TOKENS;
    assert!(keys.len() <= bolt_cards::scripts::MAX_GROWN_TOKENS);
}

#[test]
fn ashnod_sacrifices_for_a_tapped_powerstone_and_exiles_a_card_for_a_tapped_zombie() {
    supported("Ashnod, Flesh Mechanist");
    let mut g = game2();
    let ashnod = put(&mut g, 0, "Ashnod, Flesh Mechanist");
    assert!(g.keywords(ashnod).has(Keywords::DEATHTOUCH));
    let bear = put(&mut g, 0, "Grizzly Bears");
    let mut offered = vec![];
    attack_with(&mut g, &[ashnod], 1, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::No) {
            offered = l.clone();
            Action::Pick(bear)
        } else {
            l[0]
        }
    });
    assert!(offered.contains(&Action::No), "may");
    assert!(!offered.contains(&Action::Pick(ashnod)), "another creature");
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    let stones = tokens(&g, 0, "Powerstone");
    assert_eq!(stones.len(), 1);
    assert!(g.obj(stones[0]).tapped, "tapped");
    finish_combat(&mut g);
    // Declining makes nothing.
    turn_of(&mut g, 5, 0);
    let bear2 = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[ashnod], 1, no_or_first);
    assert_eq!(g.obj(bear2).zone, Zone::Battlefield);
    assert_eq!(tokens(&g, 0, "Powerstone").len(), 1, "no second Powerstone");
    finish_combat(&mut g);
    // {5}, exile a creature card from your graveyard (not a noncreature card).
    let div = graveyard(&mut g, 0, "Divination");
    let l = g.legal_actions();
    assert!(
        !l.contains(&Action::ActivateWith(ashnod, 0, div)),
        "a creature card"
    );
    assert!(l.contains(&Action::ActivateWith(ashnod, 0, bear)));
    act(&mut g, Action::ActivateWith(ashnod, 0, bear));
    settle(&mut g);
    assert_eq!(g.obj(bear).zone, Zone::Exile);
    let z = tokens(&g, 0, "Zombie");
    assert_eq!(z.len(), 1);
    assert_eq!(g.obj(z[0]).def, grown("zombie_3_3_artifact"));
    assert!(g.obj(z[0]).tapped, "tapped");
    assert!(g.types_of(z[0]).artifact && g.types_of(z[0]).creature);
    assert_eq!(g.colors_of(z[0]), C);
}

#[test]
fn distract_the_guards_makes_three_white_human_rogues() {
    supported("Distract the Guards");
    let mut g = game2();
    let c = hand(&mut g, 0, "Distract the Guards");
    assert!(
        !g.legal_actions().contains(&Action::CastAlternative(c)),
        "no freerunning without combat damage"
    );
    cast_with(&mut g, c, first);
    let r = tokens(&g, 0, "Human Rogue");
    assert_eq!(r.len(), 3);
    for x in r {
        assert_eq!(g.obj(x).def, grown("human_rogue_1_1_white"));
        assert_eq!(g.colors_of(x), W);
        assert!(g.has_subtype(x, "Human") && g.has_subtype(x, "Rogue"));
    }
    assert!(tokens(&g, 1, "Human Rogue").is_empty());
}

#[test]
fn distract_the_guards_freerunning_after_a_commander_hits() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Distract the Guards");
    let cmdr = g.commanders[0].expect("a commander");
    let (zcc, turn) = (g.obj(cmdr).zcc, g.turn);
    g.combat_damaged_player.push((cmdr, zcc, turn));
    assert!(g.legal_actions().contains(&Action::CastAlternative(c)));
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Human Rogue").len(), 3);
}

#[test]
fn quest_for_the_gravelord_counts_deaths_into_a_zombie_giant() {
    supported("Quest for the Gravelord");
    let mut g = game_with(2, 12);
    let q = put(&mut g, 0, "Quest for the Gravelord");
    let bears: Vec<ObjId> = [1, 0, 1, 1]
        .into_iter()
        .map(|p| put(&mut g, p, "Grizzly Bears"))
        .collect();
    murder(&mut g, bears[0], yes_or_first); // an opponent's creature counts
    assert_eq!(g.obj(q).kind_counters, 1);
    murder(&mut g, bears[1], no_or_first); // may
    assert_eq!(g.obj(q).kind_counters, 1);
    murder(&mut g, bears[2], yes_or_first);
    assert_eq!(g.obj(q).kind_counters, 2);
    assert!(
        !g.legal_actions().contains(&Action::Activate(q, 0)),
        "two of three"
    );
    murder(&mut g, bears[3], yes_or_first);
    assert_eq!(g.obj(q).kind_counters, 3);
    act(&mut g, Action::Activate(q, 0));
    settle(&mut g);
    assert_eq!(g.obj(q).zone, Zone::Graveyard, "sacrificed");
    let z = tokens(&g, 0, "Zombie Giant");
    assert_eq!(z.len(), 1);
    assert_eq!(g.obj(z[0]).def, grown("zombie_giant_5_5_black"));
    assert_eq!((g.power(z[0]), g.toughness(z[0])), (5, 5));
    assert_eq!(g.colors_of(z[0]), B);
}

#[test]
fn drider_hitting_a_far_opponent_makes_a_spider_four_seats() {
    supported("Drider");
    let mut g = multi(4);
    let d = put(&mut g, 0, "Drider");
    assert!(g.keywords(d).has(Keywords::REACH));
    attack_with(&mut g, &[d], 2, first);
    finish_combat(&mut g);
    assert_eq!(life(&g), vec![40, 40, 36, 40]);
    let s = tokens(&g, 0, "Spider");
    assert_eq!(s.len(), 1);
    assert_eq!(g.obj(s[0]).def, grown("spider_2_1_black_reach_menace"));
    assert!(g.keywords(s[0]).has(Keywords::REACH) && g.keywords(s[0]).has(Keywords::MENACE));
    assert_eq!(g.colors_of(s[0]), B);
    for q in 1..4 {
        assert!(tokens(&g, q, "Spider").is_empty(), "seat {q}");
    }
}

#[test]
fn akroan_crusader_heroic_makes_a_hasty_red_soldier() {
    supported("Akroan Crusader");
    let mut g = game2();
    let a = put(&mut g, 0, "Akroan Crusader");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let gg = hand(&mut g, 0, "Giant Growth");
    cast_with(&mut g, gg, pick(vec![obj(bear)]));
    assert!(tokens(&g, 0, "Soldier").is_empty(), "another target");
    let gg = hand(&mut g, 0, "Giant Growth");
    cast_with(&mut g, gg, pick(vec![obj(a)]));
    let s = tokens(&g, 0, "Soldier");
    assert_eq!(s.len(), 1);
    assert_eq!(g.obj(s[0]).def, grown("soldier_1_1_red_haste"));
    assert!(g.keywords(s[0]).has(Keywords::HASTE));
    assert_eq!(g.colors_of(s[0]), R);
}

#[test]
fn sliversmith_discards_for_a_metallic_sliver() {
    supported("Sliversmith");
    let mut g = game2();
    let sm = put(&mut g, 0, "Sliversmith");
    let card = hand(&mut g, 0, "Divination");
    act(&mut g, Action::ActivateWith(sm, 0, card));
    settle(&mut g);
    assert_eq!(g.obj(card).zone, Zone::Graveyard, "discarded");
    assert!(g.obj(sm).tapped);
    let m = tokens(&g, 0, "Metallic Sliver");
    assert_eq!(m.len(), 1);
    assert_eq!(g.obj(m[0]).def, grown("metallic_sliver"));
    assert!(g.has_subtype(m[0], "Sliver") && g.types_of(m[0]).artifact);
    assert_eq!(g.colors_of(m[0]), C);
}

#[test]
fn forbidden_friendship_makes_a_dinosaur_and_a_human_soldier() {
    supported("Forbidden Friendship");
    let mut g = game2();
    let c = hand(&mut g, 0, "Forbidden Friendship");
    cast_with(&mut g, c, first);
    let d = tokens(&g, 0, "Dinosaur");
    assert_eq!(d.len(), 1);
    assert_eq!(g.obj(d[0]).def, grown("dinosaur_1_1_red_haste"));
    assert!(g.keywords(d[0]).has(Keywords::HASTE));
    assert_eq!(g.colors_of(d[0]), R);
    let h = tokens(&g, 0, "Human Soldier");
    assert_eq!(h.len(), 1);
    assert_eq!(g.obj(h[0]).def, grown("human_soldier_1_1_white"));
    assert_eq!(g.colors_of(h[0]), W);
    assert_eq!((g.power(h[0]), g.toughness(h[0])), (1, 1));
    assert!(!g.keywords(h[0]).has(Keywords::HASTE));
}

#[test]
fn hellion_crucible_builds_pressure_into_a_hasty_hellion() {
    supported("Hellion Crucible");
    let mut g = game2();
    let c = put(&mut g, 0, "Hellion Crucible");
    for n in 1..=2 {
        assert!(
            !g.legal_actions().contains(&Action::Activate(c, 1)),
            "{n}: two counters first"
        );
        act(&mut g, Action::Activate(c, 0));
        settle(&mut g);
        assert_eq!(g.obj(c).kind_counters, n);
        assert!(g.obj(c).tapped);
        g.objects[c.0 as usize].tapped = false;
    }
    act(&mut g, Action::Activate(c, 1));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Graveyard, "sacrificed");
    let h = tokens(&g, 0, "Hellion");
    assert_eq!(h.len(), 1);
    assert_eq!(g.obj(h[0]).def, grown("hellion_4_4_red_haste"));
    assert!(g.keywords(h[0]).has(Keywords::HASTE));
    assert_eq!(g.colors_of(h[0]), R);
}
