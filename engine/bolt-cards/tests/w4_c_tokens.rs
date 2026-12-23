//! Cards push 4, lane tokens. Scripts in src/scripts/w4_c_tokens.rs. Helpers from handoff/push4/test_helpers.rs.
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

const NO: Keywords = Keywords::NONE;
const C: [bool; 5] = [false; 5];
const W: [bool; 5] = [true, false, false, false, false];
const U: [bool; 5] = [false, true, false, false, false];
const R: [bool; 5] = [false, false, false, true, false];
const G: [bool; 5] = [false, false, false, false, true];
const B: [bool; 5] = [false, false, true, false, false];
const GU: [bool; 5] = [false, true, false, false, true];
const RW: [bool; 5] = [true, false, false, true, false];
const RG: [bool; 5] = [false, false, false, true, true];
const WB: [bool; 5] = [true, false, true, false, false];
const GW: [bool; 5] = [true, false, false, false, true];

/// A token's printed line: name, subtypes, power/toughness, colours, keywords, artifact, legendary.
type Print = (
    &'static str,
    &'static str,
    (i32, i32),
    [bool; 5],
    Keywords,
    bool,
    bool,
);

#[test]
fn creature_tokens_are_as_printed() {
    let big = Keywords::FLYING
        .with(Keywords::VIGILANCE)
        .with(Keywords::INDESTRUCTIBLE);
    let fly = Keywords::FLYING;
    let (wall, touch) = (Keywords::DEFENDER, Keywords::DEATHTOUCH);
    let fly_haste = Keywords::FLYING.with(Keywords::HASTE);
    let list: &[(&str, Print)] = &[
        (
            "kraken_9_9_blue",
            ("Kraken", "Kraken", (9, 9), U, NO, false, false),
        ),
        (
            "merfolk_1_1_blue",
            ("Merfolk", "Merfolk", (1, 1), U, NO, false, false),
        ),
        (
            "monk_1_1_red_prowess",
            ("Monk", "Monk", (1, 1), R, NO, false, false),
        ),
        (
            "dinosaur_dragon_4_4_red_flying",
            ("Dinosaur Dragon", "Dinosaur Dragon", (4, 4), R, fly, false, false),
        ),
        (
            "robot_1_1_artifact_flying",
            ("Robot", "Robot", (1, 1), C, fly, true, false),
        ),
        ("avacyn", ("Avacyn", "Angel", (8, 8), W, big, false, true)),
        (
            "beast_5_5_green_trample",
            ("Beast", "Beast", (5, 5), G, Keywords::TRAMPLE, false, false),
        ),
        (
            "spirit_3_3_white_flying",
            ("Spirit", "Spirit", (3, 3), W, fly, false, false),
        ),
        (
            "elemental_green_white_your_creatures",
            ("Elemental", "Elemental", (0, 0), GW, NO, false, false),
        ),
        (
            "elemental_1_1_red_haste",
            ("Elemental", "Elemental", (1, 1), R, Keywords::HASTE, false, false),
        ),
        (
            "dragon_illusion_x_red_flying_haste",
            (
                "Dragon Illusion",
                "Dragon Illusion",
                (0, 0),
                R,
                fly_haste,
                false,
                false,
            ),
        ),
        (
            "bird_3_3_white_flying_attack",
            ("Bird", "Bird", (3, 3), W, fly, false, false),
        ),
        (
            "spacecraft_illusion_4_3_artifact_flying",
            (
                "Spacecraft Illusion",
                "Spacecraft Illusion",
                (4, 3),
                C,
                fly,
                true,
                false,
            ),
        ),
        (
            "mercenary_1_1_red_pump",
            ("Mercenary", "Mercenary", (1, 1), R, NO, false, false),
        ),
        (
            "triskelavite_1_1_artifact_flying",
            ("Triskelavite", "Triskelavite", (1, 1), C, fly, true, false),
        ),
        (
            "plant_0_2_green_defender",
            ("Plant", "Plant", (0, 2), G, wall, false, false),
        ),
        (
            "drake_2_2_green_blue_flying",
            ("Drake", "Drake", (2, 2), GU, fly, false, false),
        ),
        ("ooze_1_1_green", ("Ooze", "Ooze", (1, 1), G, NO, false, false)),
        (
            "ooze_2_2_green_dies_oozes",
            ("Ooze", "Ooze", (2, 2), G, NO, false, false),
        ),
        (
            "whale_6_6_blue_dies_kraken",
            ("Whale", "Whale", (6, 6), U, NO, false, false),
        ),
        (
            "fish_3_3_blue_dies_whale",
            ("Fish", "Fish", (3, 3), U, NO, false, false),
        ),
        (
            "human_noble_1_1_white_vanishing_3",
            ("Human Noble", "Human Noble", (1, 1), W, NO, false, false),
        ),
        (
            "dinosaur_2_2_red_white_flying_haste",
            ("Dinosaur", "Dinosaur", (2, 2), RW, fly_haste, false, false),
        ),
        (
            "demon_6_6_black_flying",
            ("Demon", "Demon", (6, 6), B, fly, false, false),
        ),
        (
            "wall_1_3_white_defender",
            ("Wall", "Wall", (1, 3), W, wall, false, false),
        ),
        (
            "beast_3_3_black_deathtouch",
            ("Beast", "Beast", (3, 3), B, touch, false, false),
        ),
        ("alien_2_2_white", ("Alien", "Alien", (2, 2), W, NO, false, false)),
        (
            "human_1_1_white_ward_2",
            ("Human", "Human", (1, 1), W, NO, false, false),
        ),
        (
            "alien_rhino_4_4_white",
            ("Alien Rhino", "Alien Rhino", (4, 4), W, NO, false, false),
        ),
        (
            "alien_salamander_2_2_green_islandwalk",
            (
                "Alien Salamander",
                "Alien Salamander",
                (2, 2),
                G,
                Keywords::ISLANDWALK,
                false,
                false,
            ),
        ),
        ("human_1_1_red", ("Human", "Human", (1, 1), R, NO, false, false)),
        (
            "spirit_1_1_blue_flying",
            ("Spirit", "Spirit", (1, 1), U, fly, false, false),
        ),
        ("zombie_x_blue", ("Zombie", "Zombie", (0, 0), U, NO, false, false)),
        (
            "elemental_3_1_red_haste",
            ("Elemental", "Elemental", (3, 1), R, Keywords::HASTE, false, false),
        ),
        (
            "goblin_warrior_1_1_red_green",
            ("Goblin Warrior", "Goblin Warrior", (1, 1), RG, NO, false, false),
        ),
        (
            "soldier_1_1_red_haste",
            ("Soldier", "Soldier", (1, 1), R, Keywords::HASTE, false, false),
        ),
        (
            "rat_1_1_black_deathtouch",
            ("Rat", "Rat", (1, 1), B, touch, false, false),
        ),
        (
            "sculpture_per_sculpture",
            ("Sculpture", "Sculpture", (0, 0), C, NO, true, false),
        ),
        (
            "salamander_warrior_4_3_blue",
            (
                "Salamander Warrior",
                "Salamander Warrior",
                (4, 3),
                U,
                NO,
                false,
                false,
            ),
        ),
        (
            "shapeshifter_x_changeling_deathtouch",
            ("Shapeshifter", "Shapeshifter", (0, 0), C, touch, false, false),
        ),
        (
            "gremlin_1_1_red",
            ("Gremlin", "Gremlin", (1, 1), R, NO, false, false),
        ),
        (
            "alien_insect_1_1_green_white_flying",
            ("Alien Insect", "Alien Insect", (1, 1), GW, fly, false, false),
        ),
        (
            "human_1_1_white_doctors_cost_less",
            ("Human", "Human", (1, 1), W, NO, false, false),
        ),
        (
            "mutant_3_3_green_deathtouch",
            ("Mutant", "Mutant", (3, 3), G, touch, false, false),
        ),
        (
            "horror_2_2_black_enchantment",
            ("Horror", "Horror", (2, 2), B, NO, false, false),
        ),
        (
            "aetherborn_x_black",
            ("Aetherborn", "Aetherborn", (0, 0), B, NO, false, false),
        ),
        (
            "marit_lage",
            (
                "Marit Lage",
                "Avatar",
                (20, 20),
                B,
                fly.with(Keywords::INDESTRUCTIBLE),
                false,
                true,
            ),
        ),
        (
            "tarmogoyf",
            ("Tarmogoyf", "Lhurgoyf", (0, 1), G, NO, false, false),
        ),
        (
            "human_knight_2_2_white_artifact_entered",
            ("Human Knight", "Human Knight", (2, 2), W, NO, false, false),
        ),
        (
            "ooze_x_green_trample",
            ("Ooze", "Ooze", (0, 0), G, Keywords::TRAMPLE, false, false),
        ),
        (
            "vampire_demon_4_3_white_black_flying",
            ("Vampire Demon", "Vampire Demon", (4, 3), WB, fly, false, false),
        ),
        (
            "skeleton_pirate_2_2_black",
            ("Skeleton Pirate", "Skeleton Pirate", (2, 2), B, NO, false, false),
        ),
        (
            "zombie_1_1_white",
            ("Zombie", "Zombie", (1, 1), W, NO, false, false),
        ),
        (
            "vampire_1_1_black_lifelink",
            ("Vampire", "Vampire", (1, 1), B, Keywords::LIFELINK, false, false),
        ),
        (
            "construct_1_1_artifact",
            ("Construct", "Construct", (1, 1), C, NO, true, false),
        ),
        (
            "plant_warrior_4_2_green_reach",
            (
                "Plant Warrior",
                "Plant Warrior",
                (4, 2),
                G,
                Keywords::REACH,
                false,
                false,
            ),
        ),
        (
            "assassin_1_1_black_deathtouch_haste",
            (
                "Assassin",
                "Assassin",
                (1, 1),
                B,
                touch.with(Keywords::HASTE),
                false,
                false,
            ),
        ),
        (
            "human_monk_1_1_green_mana",
            ("Human Monk", "Human Monk", (1, 1), G, NO, false, false),
        ),
        (
            "pirate_4_2_red_cant_block",
            ("Pirate", "Pirate", (4, 2), R, NO, false, false),
        ),
        (
            "wall_0_4_white_defender_flying",
            ("Wall", "Wall", (0, 4), W, wall.with(fly), false, false),
        ),
        (
            "construct_4_4_flying_haste",
            ("Construct", "Construct", (4, 4), C, fly_haste, true, false),
        ),
        (
            "goblin_army",
            ("Goblin Army", "Goblin Army", (0, 0), B, NO, false, false),
        ),
        (
            "tyranid_5_5_green",
            ("Tyranid", "Tyranid", (5, 5), G, NO, false, false),
        ),
        (
            "eldrazi_horror_3_2",
            ("Eldrazi Horror", "Eldrazi Horror", (3, 2), C, NO, false, false),
        ),
        (
            "kor_warrior_1_1_white",
            ("Kor Warrior", "Kor Warrior", (1, 1), W, NO, false, false),
        ),
        (
            "first_mate_ragavan",
            ("First Mate Ragavan", "Monkey Pirate", (2, 1), R, NO, false, true),
        ),
        (
            "horror_x_artifact_not_phyrexian",
            ("Horror", "Horror", (0, 0), C, NO, true, false),
        ),
        (
            "primo_the_indivisible",
            ("Primo, the Indivisible", "Fractal", (0, 0), GU, NO, false, true),
        ),
        (
            "survivor_1_1_red",
            ("Survivor", "Survivor", (1, 1), R, NO, false, false),
        ),
        (
            "assassin_1_1_black_lose",
            ("Assassin", "Assassin", (1, 1), B, NO, false, false),
        ),
        (
            "elemental_shaman_3_1_red_haste",
            (
                "Elemental Shaman",
                "Elemental Shaman",
                (3, 1),
                R,
                Keywords::HASTE,
                false,
                false,
            ),
        ),
        (
            "samurai_2_2_white_double_strike",
            (
                "Samurai",
                "Samurai",
                (2, 2),
                W,
                Keywords::DOUBLE_STRIKE,
                false,
                false,
            ),
        ),
        (
            "dragon_spirit_5_4_red_green",
            ("Dragon Spirit", "Dragon Spirit", (5, 4), RG, NO, false, false),
        ),
    ];
    for (key, (name, sub, pt, colors, kw, artifact, legendary)) in list {
        let d = bolt_cards::scripts::grown_token_def(key).unwrap_or_else(|| panic!("{key}"));
        assert!(d.token && d.types.creature, "{key}");
        assert_eq!(d.name, *name, "{key}");
        assert_eq!(d.subtypes.join(" "), *sub, "{key}");
        assert_eq!((d.power, d.toughness), *pt, "{key}");
        assert_eq!(d.colors, *colors, "{key}");
        assert_eq!(d.keywords, *kw, "{key}");
        assert_eq!(
            (d.types.artifact, d.types.legendary),
            (*artifact, *legendary),
            "{key}"
        );
    }
}

#[test]
fn artifact_tokens_are_as_printed() {
    for (key, name, sub) in [
        ("sword", "Sword", "Equipment"),
        ("munitions", "Munitions", ""),
        ("replicated_ring", "Replicated Ring", ""),
        ("land_mine", "Land Mine", ""),
    ] {
        let d = bolt_cards::scripts::grown_token_def(key).unwrap();
        assert!(
            d.token && d.types.artifact && !d.types.creature && !d.types.legendary,
            "{key}"
        );
        assert_eq!((d.name.as_str(), d.subtypes.join(" ").as_str()), (name, sub));
        assert_eq!(d.colors, C, "{key}");
    }
}

const KEYS: &[&str] = &[
    "sword",
    "kraken_9_9_blue",
    "merfolk_1_1_blue",
    "monk_1_1_red_prowess",
    "dinosaur_dragon_4_4_red_flying",
    "robot_1_1_artifact_flying",
    "avacyn",
    "munitions",
    "beast_5_5_green_trample",
    "spirit_3_3_white_flying",
    "elemental_green_white_your_creatures",
    "bird_3_3_white_flying_attack",
    "elemental_1_1_red_haste",
    "dragon_illusion_x_red_flying_haste",
    "spacecraft_illusion_4_3_artifact_flying",
    "mercenary_1_1_red_pump",
    "triskelavite_1_1_artifact_flying",
    "plant_0_2_green_defender",
    "drake_2_2_green_blue_flying",
    "ooze_1_1_green",
    "ooze_2_2_green_dies_oozes",
    "whale_6_6_blue_dies_kraken",
    "fish_3_3_blue_dies_whale",
    "human_noble_1_1_white_vanishing_3",
    "dinosaur_2_2_red_white_flying_haste",
    "demon_6_6_black_flying",
    "nalaar_aetherjet",
    "wall_1_3_white_defender",
    "beast_3_3_black_deathtouch",
    "alien_2_2_white",
    "human_1_1_white_ward_2",
    "alien_rhino_4_4_white",
    "alien_salamander_2_2_green_islandwalk",
    "human_1_1_red",
    "spirit_1_1_blue_flying",
    "zombie_x_blue",
    "elemental_3_1_red_haste",
    "goblin_warrior_1_1_red_green",
    "soldier_1_1_red_haste",
    "rat_1_1_black_deathtouch",
    "sculpture_per_sculpture",
    "the_blackjack",
    "salamander_warrior_4_3_blue",
    "feather",
    "shapeshifter_x_changeling_deathtouch",
    "gremlin_1_1_red",
    "alien_insect_1_1_green_white_flying",
    "human_1_1_white_doctors_cost_less",
    "mark_of_the_rani",
    "mutant_3_3_green_deathtouch",
    "horror_2_2_black_enchantment",
    "aetherborn_x_black",
    "marit_lage",
    "tarmogoyf",
    "human_knight_2_2_white_artifact_entered",
    "ooze_x_green_trample",
    "vampire_demon_4_3_white_black_flying",
    "skeleton_pirate_2_2_black",
    "zombie_1_1_white",
    "vampire_1_1_black_lifelink",
    "construct_1_1_artifact",
    "plant_warrior_4_2_green_reach",
    "assassin_1_1_black_deathtouch_haste",
    "human_monk_1_1_green_mana",
    "pirate_4_2_red_cant_block",
    "wall_0_4_white_defender_flying",
    "construct_4_4_flying_haste",
    "goblin_army",
    "replicated_ring",
    "tyranid_5_5_green",
    "eldrazi_horror_3_2",
    "kor_warrior_1_1_white",
    "first_mate_ragavan",
    "horror_x_artifact_not_phyrexian",
    "primo_the_indivisible",
    "survivor_1_1_red",
    "assassin_1_1_black_lose",
    "elemental_shaman_3_1_red_haste",
    "samurai_2_2_white_double_strike",
    "land_mine",
    "dragon_spirit_5_4_red_green",
];

/// The number of the grown token `key` in the Commander pool: the one row with its definition (a token
/// that makes another when it dies gets that trigger as the set loads).
fn number(key: &str) -> usize {
    let cmd = set("CMD").unwrap();
    let want = bolt_cards::scripts::grown_token_def(key).unwrap_or_else(|| panic!("{key}"));
    let makes = bolt_cards::scripts::GROWN_DIES_INTO
        .iter()
        .filter(|x| x.0 == key)
        .count();
    let found: Vec<usize> = cmd
        .grown_tokens
        .iter()
        .copied()
        .filter(|&n| {
            let mut d = cmd.defs[n].clone();
            let more = d.triggers.len().saturating_sub(want.triggers.len());
            d.triggers.truncate(want.triggers.len());
            more == makes && format!("{d:?}") == format!("{want:?}")
        })
        .collect();
    assert_eq!(found.len(), 1, "{key}: {found:?}");
    found[0]
}

/// One of `key`'s tokens on `p`'s battlefield, there since before this turn.
fn put_token(g: &mut Game, p: usize, key: &str) -> ObjId {
    let id = g.add_card(p, number(key), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// Every key has its row in the Commander pool, in the order of the list (other lanes' may be between).
#[test]
fn every_new_token_is_at_the_end_of_the_pool() {
    let all = bolt_cards::scripts::GROWN_TOKENS;
    let at: Vec<usize> = KEYS
        .iter()
        .map(|k| all.iter().position(|x| x == k).unwrap_or_else(|| panic!("{k}")))
        .collect();
    assert!(at.windows(2).all(|w| w[1] > w[0]), "in order: {at:?}");
    assert!(all.len() <= bolt_cards::scripts::MAX_GROWN_TOKENS);
    let numbers: Vec<usize> = KEYS.iter().map(|k| number(k)).collect();
    assert!(numbers.windows(2).all(|w| w[1] > w[0]), "{numbers:?}");
}

/// The lookup by key has 512 places: all empty until a set lists a token, the last one usable, and
/// every key of today's list fits.
#[test]
fn the_token_lookup_has_512_places() {
    use bolt_cards::scripts::{Tokens, GROWN_TOKENS, MAX_GROWN_TOKENS};
    assert_eq!(MAX_GROWN_TOKENS, 512);
    assert!(GROWN_TOKENS.len() <= MAX_GROWN_TOKENS);
    let mut t = Tokens::starting_at(0);
    assert_eq!(t.grown.len(), 512);
    assert!(t.grown.iter().all(|&n| n == usize::MAX));
    t.grown[511] = 7;
    assert_eq!(t.grown[511], 7);
    // The Commander pool finds the first and the last key of the list, each under its own number.
    let (first, last) = (GROWN_TOKENS[0], GROWN_TOKENS[GROWN_TOKENS.len() - 1]);
    assert_ne!(number(first), number(last));
}

/// Seat `p`'s creatures attack `q` with `attackers`; the attack triggers resolve with `f`.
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

#[test]
fn blacksmiths_talent_makes_a_sword_attaches_equipment_and_arms_the_equipped() {
    let mut g = game_with(2, 8);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    let talent = hand(&mut g, 0, "Blacksmith's Talent");
    cast_with(&mut g, talent, first);
    let sword = tokens(&g, 0, "Sword");
    assert_eq!(sword.len(), 1);
    let sword = sword[0];
    assert!(g.types_of(sword).artifact && g.has_subtype(sword, "Equipment"));
    // Equip {2}.
    act(&mut g, Action::Activate(sword, 0));
    run(&mut g, pick(vec![obj(lions)]));
    assert_eq!((g.power(lions), g.toughness(lions)), (3, 2));
    assert!(!g.keywords(lions).has(Keywords::DOUBLE_STRIKE), "level 1");
    // Level 2: at the beginning of combat the Sword moves to the Bears.
    act(&mut g, Action::Activate(talent, 0));
    settle(&mut g);
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    run(&mut g, pick(vec![obj(sword), obj(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 3));
    assert_eq!((g.power(lions), g.toughness(lions)), (2, 1));
    // Level 3, on the next turn: equipped creatures have double strike and haste, on your turn only.
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.pending == Pending::Priority(0)
    });
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Activate(talent, 1));
    settle(&mut g);
    let both = Keywords::DOUBLE_STRIKE.with(Keywords::HASTE);
    assert!(g.keywords(bears).has(both));
    assert!(!g.keywords(lions).has(Keywords::DOUBLE_STRIKE), "not equipped");
    turn_of(&mut g, 6, 1);
    assert!(!g.keywords(bears).has(Keywords::DOUBLE_STRIKE), "not your turn");
}

#[test]
fn blacksmiths_talent_can_target_only_the_equipment() {
    let mut g = game_with(2, 8);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let talent = hand(&mut g, 0, "Blacksmith's Talent");
    cast_with(&mut g, talent, first);
    let sword = tokens(&g, 0, "Sword")[0];
    act(&mut g, Action::Activate(talent, 0));
    settle(&mut g);
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    act(&mut g, Action::Target(obj(sword)));
    let l = g.legal_actions();
    assert!(l.contains(&Action::Target(obj(bears))));
    let stop = l
        .into_iter()
        .find(|a| !matches!(a, Action::Target(_)))
        .expect("\"up to one\" creature: the choice can stop");
    act(&mut g, stop);
    settle(&mut g);
    assert_eq!(g.power(bears), 2, "attached to nothing");
}

#[test]
fn spawning_kraken_makes_a_kraken_for_each_sea_creature_that_connects() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = multi(seats);
        let kraken = put(&mut g, 0, "Spawning Kraken");
        let octopus = put(&mut g, 0, "Caelorna, Coral Tyrant"); // 0/8, so it needs a counter to deal damage
        g.objects[octopus.0 as usize].counters = 1;
        let bears = put(&mut g, 0, "Grizzly Bears");
        attack_with(&mut g, &[kraken, octopus, bears], q, first);
        finish_combat(&mut g);
        let made = tokens(&g, 0, "Kraken");
        assert_eq!(
            made.len(),
            2,
            "{seats} seats: the Kraken and the Octopus, not the Bears"
        );
        assert_eq!((g.power(made[0]), g.toughness(made[0])), (9, 9));
        assert_eq!(g.colors_of(made[0]), U);
        for p in 1..seats {
            assert_eq!(life(&g)[p] < 40, p == q, "{seats} seats, player {p}");
            assert!(tokens(&g, p, "Kraken").is_empty());
        }
    }
}

#[test]
fn emperor_mihail_casts_merfolk_from_the_top_and_pays_for_more() {
    let mut g = game2();
    put(&mut g, 0, "Emperor Mihail II");
    let guard = g.add_card(0, cid("Maritime Guard"), Zone::Library);
    act(&mut g, Action::Cast(guard));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(guard).zone, Zone::Battlefield);
    let made = tokens(&g, 0, "Merfolk");
    assert_eq!(made.len(), 1);
    assert_eq!((g.power(made[0]), g.toughness(made[0])), (1, 1));
    // Another creature on top can't be cast; declining to pay makes nothing.
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    assert!(!g.legal_actions().contains(&Action::Cast(bears)));
    let guard = hand(&mut g, 0, "Maritime Guard");
    cast_with(&mut g, guard, no_or_first);
    assert_eq!(tokens(&g, 0, "Merfolk").len(), 1);
}

#[test]
fn crescent_island_temple_counts_shrines_and_sees_the_next() {
    let mut g = game_with(2, 8);
    put(&mut g, 0, "Honden of Cleansing Fire");
    put(&mut g, 1, "Honden of Life's Web");
    let temple = hand(&mut g, 0, "Crescent Island Temple");
    cast_with(&mut g, temple, first);
    let monks = tokens(&g, 0, "Monk");
    assert_eq!(monks.len(), 2, "your two Shrines, itself included");
    let next = hand(&mut g, 0, "Honden of Infinite Rage");
    cast_with(&mut g, next, first);
    assert_eq!(tokens(&g, 0, "Monk").len(), 3);
    assert_eq!(
        g.power(monks[0]),
        2,
        "prowess: the Honden was a noncreature spell"
    );
    assert_eq!(g.colors_of(monks[0]), R);
}

#[test]
fn draconautics_engineer_exhausts_each_ability_once() {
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
    assert_eq!((g.power(dragon[0]), g.toughness(dragon[0])), (4, 4));
    assert!(g.keywords(dragon[0]).has(Keywords::FLYING));
    assert!(!g.legal_actions().contains(&Action::Activate(eng, 1)), "once");
    turn_of(&mut g, 5, 0);
    assert!(!g.keywords(bears).has(Keywords::HASTE), "until end of turn");
    let l = g.legal_actions();
    assert!(!l.contains(&Action::Activate(eng, 0)) && !l.contains(&Action::Activate(eng, 1)));
}

#[test]
fn robotics_mastery_makes_two_robots_and_pumps() {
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
        assert!(g.types_of(r).artifact && g.types_of(r).creature);
        assert_eq!((g.power(r), g.toughness(r)), (1, 1));
        assert!(g.keywords(r).has(Keywords::FLYING));
        assert_eq!(g.colors_of(r), C);
    }
}

#[test]
fn battle_at_the_helvault_exiles_one_from_each_player_until_it_leaves() {
    for seats in [2usize, 4] {
        let mut g = game_n(seats);
        let far = seats - 2; // 4 seats: seat 2, not next to the caster
        let mut first_wave = Vec::new();
        let mut second_wave = Vec::new();
        for p in 0..seats {
            first_wave.push(put(&mut g, p, "Grizzly Bears"));
            second_wave.push(put(&mut g, p, "Sol Ring"));
        }
        let saga = hand(&mut g, 0, "Battle at the Helvault");
        act(&mut g, Action::Cast(saga));
        let bears: Vec<Target> = first_wave.iter().map(|&x| obj(x)).collect();
        // Chapter I: a creature of each player, and no land or Saga is offered.
        advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
        let offered = object_targets(&g);
        assert!(!offered.contains(&saga), "non-Saga");
        assert!(offered.iter().all(|&x| !g.types_of(x).land), "nonland");
        run(&mut g, pick(bears));
        for (p, &x) in first_wave.iter().enumerate() {
            assert_eq!(g.obj(x).zone, Zone::Exile, "{seats} seats, player {p}");
        }
        // Chapter II, only on the far seat's Sol Ring: every other player's is optional.
        let ring = second_wave[far.max(1)];
        let next = if seats == 2 { 5 } else { 7 };
        advance(&mut g, |g| {
            g.turn == next && matches!(g.pending, Pending::ChooseTarget(_))
        });
        act(&mut g, Action::Target(obj(ring)));
        run(&mut g, |g| {
            let l = g.legal_actions();
            l.iter()
                .copied()
                .find(|a| !matches!(a, Action::Target(_)))
                .unwrap_or(l[0])
        });
        for &x in &second_wave {
            let want = if x == ring { Zone::Exile } else { Zone::Battlefield };
            assert_eq!(g.obj(x).zone, want, "{seats} seats");
        }
        // Chapter III: Avacyn, then the Saga is sacrificed and everything returns.
        let last = next + seats as u32;
        advance(&mut g, |g| {
            g.turn == last && g.step == Step::Main1 && g.items.is_empty() && g.triggered.is_empty()
        });
        settle(&mut g);
        let avacyn = tokens(&g, 0, "Avacyn");
        assert_eq!(avacyn.len(), 1);
        assert_eq!((g.power(avacyn[0]), g.toughness(avacyn[0])), (8, 8));
        assert!(g.types_of(avacyn[0]).legendary);
        assert_eq!(g.obj(saga).zone, Zone::Graveyard);
        for p in 0..seats {
            assert_eq!(
                named(&g, p, "Grizzly Bears").len(),
                1,
                "{seats} seats, player {p}"
            );
            assert_eq!(named(&g, p, "Sol Ring").len(), 1, "{seats} seats, player {p}");
        }
    }
}

#[test]
fn weapons_manufacturing_makes_munitions_that_shoot_as_they_leave() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = game_n(seats);
        put(&mut g, 0, "Weapons Manufacturing");
        let ring = hand(&mut g, 0, "Sol Ring");
        cast_with(&mut g, ring, first);
        let made = tokens(&g, 0, "Munitions");
        assert_eq!(made.len(), 1, "the token itself doesn't trigger it");
        assert!(g.types_of(made[0]).artifact && !g.types_of(made[0]).creature);
        // Shatter it: it leaves, and deals 2 damage to the player chosen.
        let smash = hand(&mut g, 0, "Disenchant");
        act(&mut g, Action::Cast(smash));
        act(&mut g, Action::Target(obj(made[0])));
        run(&mut g, pick(vec![Target::Player(q)]));
        for p in 0..seats {
            assert_eq!(
                life(&g)[p],
                if p == q { 38 } else { 40 },
                "{seats} seats, player {p}"
            );
        }
        assert!(tokens(&g, 0, "Munitions").is_empty());
    }
}

#[test]
fn weapons_manufacturing_ignores_an_opponents_artifact() {
    let mut g = game2();
    put(&mut g, 1, "Weapons Manufacturing");
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, first);
    assert!(tokens(&g, 0, "Munitions").is_empty() && tokens(&g, 1, "Munitions").is_empty());
}

#[test]
fn spawning_grounds_gives_the_land_a_beast_maker() {
    let mut g = game2();
    let forest = named(&g, 0, "Forest")[0];
    let aura = hand(&mut g, 0, "Spawning Grounds");
    // {6}{G}{G} from 25 lands; the enchanted one is kept for its ability.
    act(&mut g, Action::Cast(aura));
    run(&mut g, pick(vec![obj(forest)]));
    assert_eq!(g.obj(aura).zone, Zone::Battlefield);
    turn_of(&mut g, 5, 0);
    assert!(!g.obj(forest).tapped);
    act(&mut g, Action::Activate(aura, 0));
    settle(&mut g);
    assert!(g.obj(forest).tapped, "the land taps");
    let beast = tokens(&g, 0, "Beast");
    assert_eq!(beast.len(), 1);
    assert_eq!((g.power(beast[0]), g.toughness(beast[0])), (5, 5));
    assert!(g.keywords(beast[0]).has(Keywords::TRAMPLE));
    assert_eq!(g.colors_of(beast[0]), G);
}

#[test]
fn oyobi_makes_spirits_for_spirits_and_arcane() {
    let mut g = game2();
    put(&mut g, 0, "Oyobi, Who Split the Heavens");
    let spirit = hand(&mut g, 0, "Silent Observer");
    cast_with(&mut g, spirit, first);
    assert_eq!(tokens(&g, 0, "Spirit").len(), 1);
    let arcane = hand(&mut g, 0, "Reach Through Mists");
    cast_with(&mut g, arcane, first);
    let made = tokens(&g, 0, "Spirit");
    assert_eq!(made.len(), 2);
    assert_eq!((g.power(made[0]), g.toughness(made[0])), (3, 3));
    assert!(g.keywords(made[0]).has(Keywords::FLYING));
    assert_eq!(g.colors_of(made[0]), W);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(tokens(&g, 0, "Spirit").len(), 2, "neither");
}

#[test]
fn voice_of_resurgence_answers_spells_on_your_turn_and_its_own_death() {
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
fn gwaihir_lifts_an_attacker_and_a_life_gain_brings_a_bird() {
    let mut g = game2();
    let gwaihir = put(&mut g, 0, "Gwaihir, Greatest of the Eagles");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let home = put(&mut g, 0, "Savannah Lions");
    let mut seen = Vec::new();
    attack_with(&mut g, &[gwaihir, bears], 1, |g| {
        seen = object_targets(g);
        pick(vec![obj(bears)])(g)
    });
    assert!(
        seen.contains(&gwaihir) && !seen.contains(&home),
        "attacking creatures: {seen:?}"
    );
    assert!(g.keywords(bears).has(Keywords::FLYING));
    finish_combat(&mut g);
    g.players[0].life = 30;
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
    assert!(tokens(&g, 0, "Bird").is_empty(), "no life gained");
    assert!(!g.keywords(bears).has(Keywords::FLYING), "until end of turn");
    // Life on the opponent's turn: a Bird at that turn's end step.
    let dead = graveyard(&mut g, 1, "Grizzly Bears");
    let pulse = hand(&mut g, 0, "Pulse of Murasa"); // gains 6
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    act(&mut g, Action::Cast(pulse));
    run(&mut g, pick(vec![obj(dead)]));
    assert_eq!(life(&g)[0], 36);
    turn_of(&mut g, 5, 0);
    let bird = tokens(&g, 0, "Bird");
    assert_eq!(bird.len(), 1);
    assert_eq!((g.power(bird[0]), g.toughness(bird[0])), (3, 3));
    // The Bird's own trigger.
    attack_with(&mut g, &[bird[0], bears], 1, pick(vec![obj(bears)]));
    assert!(g.keywords(bears).has(Keywords::FLYING));
}

/// Plays on to the second main phase, no blocks, answering everything else with `f`.
fn fight(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !(g.step == Step::Main2 && g.items.is_empty() && g.triggered.is_empty()) {
        guard += 1;
        assert!(guard < 300, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn murder(g: &mut Game, what: ObjId) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    run(g, pick(vec![obj(what)]));
}

#[test]
fn triskelavus_turns_counters_into_triskelavites_that_shoot() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = game_n(seats);
        let tri = hand(&mut g, 0, "Triskelavus");
        cast_with(&mut g, tri, first);
        assert_eq!((g.power(tri), g.toughness(tri)), (4, 4), "three counters");
        act(&mut g, Action::Activate(tri, 0));
        settle(&mut g);
        assert_eq!((g.power(tri), g.toughness(tri)), (3, 3));
        let made = tokens(&g, 0, "Triskelavite");
        assert_eq!(made.len(), 1);
        assert_eq!((g.power(made[0]), g.toughness(made[0])), (1, 1));
        assert!(g.keywords(made[0]).has(Keywords::FLYING) && g.types_of(made[0]).artifact);
        act(&mut g, Action::Activate(made[0], 0));
        run(&mut g, pick(vec![Target::Player(q)]));
        assert!(tokens(&g, 0, "Triskelavite").is_empty(), "sacrificed");
        for p in 0..seats {
            assert_eq!(
                life(&g)[p],
                if p == q { 39 } else { 40 },
                "{seats} seats, player {p}"
            );
        }
    }
}

#[test]
fn dowsing_dagger_gives_plants_and_turns_into_lost_vale() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = multi(seats);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let dagger = hand(&mut g, 0, "Dowsing Dagger");
        cast_with(&mut g, dagger, pick(vec![Target::Player(q)]));
        for p in 0..seats {
            let want = if p == q { 2 } else { 0 };
            assert_eq!(tokens(&g, p, "Plant").len(), want, "{seats} seats, player {p}");
        }
        let plant = tokens(&g, q, "Plant")[0];
        assert_eq!((g.power(plant), g.toughness(plant)), (0, 2));
        assert!(g.keywords(plant).has(Keywords::DEFENDER));
        act(&mut g, Action::Activate(dagger, 0));
        run(&mut g, pick(vec![obj(bears)]));
        assert_eq!((g.power(bears), g.toughness(bears)), (4, 3));
        attack_with(&mut g, &[bears], q, first);
        fight(&mut g, yes_or_first);
        assert_eq!(life(&g)[q], 36);
        assert_eq!(g.def_of(dagger).name, "Lost Vale");
        assert!(g.types_of(dagger).land && !g.types_of(dagger).artifact);
        assert_eq!(g.obj(dagger).attached_to, None);
        assert_eq!((g.power(bears), g.toughness(bears)), (2, 2));
        // Lost Vale alone pays for {1}{B}{B}.
        let m = hand(&mut g, 0, "Murder");
        for x in g.permanents(0).collect::<Vec<_>>() {
            g.objects[x.0 as usize].tapped = x != dagger;
        }
        assert!(g.legal_actions().contains(&Action::Cast(m)));
        act(&mut g, Action::Cast(m));
        run(&mut g, pick(vec![obj(plant)]));
        assert!(g.obj(dagger).tapped);
        assert_eq!(tokens(&g, q, "Plant").len(), 1);
    }
}

#[test]
fn dowsing_dagger_may_stay_an_equipment() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let dagger = put(&mut g, 0, "Dowsing Dagger");
    act(&mut g, Action::Activate(dagger, 0));
    run(&mut g, pick(vec![obj(bears)]));
    attack_with(&mut g, &[bears], 1, first);
    fight(&mut g, no_or_first);
    assert_eq!(g.def_of(dagger).name, "Dowsing Dagger");
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 3), "still attached");
}

#[test]
fn leafdrake_roost_gives_the_land_a_drake_maker() {
    let mut g = game2();
    let swamp = named(&g, 0, "Swamp")[0];
    let roost = hand(&mut g, 0, "Leafdrake Roost");
    act(&mut g, Action::Cast(roost));
    run(&mut g, pick(vec![obj(swamp)]));
    turn_of(&mut g, 5, 0);
    let untapped = |g: &Game| g.permanents(0).filter(|&x| !g.obj(x).tapped).count();
    let before = untapped(&g);
    act(&mut g, Action::Activate(roost, 0));
    settle(&mut g);
    assert!(g.obj(swamp).tapped, "the land taps");
    let made = tokens(&g, 0, "Drake");
    assert_eq!(made.len(), 1);
    assert_eq!(
        untapped(&g),
        before - 3 + 1,
        "the land and {{G}}{{U}}; plus the Drake"
    );
    assert_eq!((g.power(made[0]), g.toughness(made[0])), (2, 2));
    assert!(g.keywords(made[0]).has(Keywords::FLYING));
    assert_eq!(g.colors_of(made[0]), GU);
}

#[test]
fn mitotic_slime_splits_twice() {
    let mut g = game_with(2, 8);
    let slime = put(&mut g, 0, "Mitotic Slime");
    murder(&mut g, slime);
    let big = tokens(&g, 0, "Ooze");
    assert_eq!(big.len(), 2);
    assert!(big.iter().all(|&x| (g.power(x), g.toughness(x)) == (2, 2)));
    murder(&mut g, big[0]);
    let mut sizes: Vec<i32> = tokens(&g, 0, "Ooze").iter().map(|&x| g.power(x)).collect();
    sizes.sort_unstable();
    assert_eq!(sizes, [1, 1, 2]);
    let small = tokens(&g, 0, "Ooze")
        .into_iter()
        .find(|&x| g.power(x) == 1)
        .unwrap();
    murder(&mut g, small);
    assert_eq!(tokens(&g, 0, "Ooze").len(), 2, "a 1/1 makes nothing");
}

#[test]
fn reef_worm_grows_up_to_a_kraken() {
    let mut g = game_with(2, 8);
    let mut at = put(&mut g, 0, "Reef Worm");
    for (name, n) in [("Fish", 3), ("Whale", 6), ("Kraken", 9)] {
        murder(&mut g, at);
        let made = tokens(&g, 0, name);
        assert_eq!(made.len(), 1, "{name}");
        at = made[0];
        assert_eq!((g.power(at), g.toughness(at)), (n, n), "{name}");
        assert_eq!(g.colors_of(at), U, "{name}");
    }
    murder(&mut g, at);
    assert!(
        g.permanents(0).all(|x| !g.is_token(x)),
        "the Kraken makes nothing"
    );
}

// ---- Tokens for other lanes' cards: their own abilities ----

#[test]
fn the_mercenary_pumps_a_creature_you_control_as_a_sorcery() {
    let mut g = game2();
    let merc = put_token(&mut g, 0, "mercenary_1_1_red_pump");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert!(g.legal_actions().contains(&Action::Activate(merc, 0)));
    act(&mut g, Action::Activate(merc, 0));
    assert!(!object_targets(&g).contains(&theirs));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 2));
    assert!(g.obj(merc).tapped);
    turn_of(&mut g, 4, 1);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    g.objects[merc.0 as usize].tapped = false;
    assert!(
        !g.legal_actions().contains(&Action::Activate(merc, 0)),
        "only as a sorcery"
    );
}

#[test]
fn the_human_noble_takes_no_damage_and_vanishes() {
    let mut g = game2();
    let noble = put_token(&mut g, 0, "human_noble_1_1_white_vanishing_3");
    assert_eq!(g.def_of(noble).vanishing, 3);
    g.objects[noble.0 as usize].time_counters = 2;
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    run(&mut g, pick(vec![obj(noble)]));
    assert_eq!(g.obj(noble).zone, Zone::Battlefield, "the damage is prevented");
    turn_of(&mut g, 5, 0);
    assert_eq!(g.obj(noble).time_counters, 1);
    turn_of(&mut g, 7, 0);
    assert!(tokens(&g, 0, "Human Noble").is_empty(), "the last counter");
}

#[test]
fn the_nalaar_aetherjet_is_a_flying_vehicle_with_crew_2() {
    let d = bolt_cards::scripts::grown_token_def("nalaar_aetherjet").unwrap();
    assert_eq!(d.name, "Nalaar Aetherjet");
    assert_eq!(d.subtypes, ["Vehicle"]);
    assert!(d.token && d.types.artifact && !d.types.creature && !d.types.legendary);
    assert_eq!((d.power, d.toughness, d.colors), (0, 0, C));
    let mut g = game2();
    let jet = put_token(&mut g, 0, "nalaar_aetherjet");
    g.objects[jet.0 as usize].counters = 3; // its X is the card's to set
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Memnite");
    assert!(!g.types_of(jet).creature);
    act(&mut g, Action::ActivateWith(jet, 0, bears));
    settle(&mut g);
    assert!(g.types_of(jet).creature && g.obj(bears).tapped);
    assert!(g.keywords(jet).has(Keywords::FLYING));
    assert_eq!((g.power(jet), g.toughness(jet)), (3, 3));
}

#[test]
fn the_warded_human_costs_two_more_to_target() {
    for pays in [false, true] {
        let mut g = game2();
        let human = put_token(&mut g, 1, "human_1_1_white_ward_2");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(obj(human)));
        run(&mut g, if pays { yes_or_first } else { no_or_first });
        assert_eq!(tokens(&g, 1, "Human").is_empty(), pays, "paid: {pays}");
    }
}

#[test]
fn sculptures_count_your_sculptures() {
    let mut g = game2();
    let a = put_token(&mut g, 0, "sculpture_per_sculpture");
    assert_eq!((g.power(a), g.toughness(a)), (1, 1));
    let b = put_token(&mut g, 0, "sculpture_per_sculpture");
    put_token(&mut g, 1, "sculpture_per_sculpture");
    for x in [a, b] {
        assert_eq!((g.power(x), g.toughness(x)), (2, 2), "yours only");
    }
}

/// Makes the next random numbers `below(n) == want`, in order (as tests/w3_c_g.rs).
fn force(g: &mut Game, draws: &[(usize, usize)]) {
    let seed = (0..1_000_000u64)
        .find(|&s| {
            let mut r = bolt_core::rng::Rng::new(s);
            draws.iter().all(|&(n, want)| r.below(n) == want)
        })
        .expect("a seed for these draws");
    g.w3cg_seed(seed);
}

#[test]
fn setzer_flips_when_the_blackjack_connects() {
    for (seats, q) in [(2, 1), (4, 2)] {
        for (coin, n) in [(0, 2), (1, 0)] {
            let mut g = multi(seats);
            let setzer = hand(&mut g, 0, "Setzer, Wandering Gambler");
            cast_with(&mut g, setzer, first);
            let jack = tokens(&g, 0, "The Blackjack");
            assert_eq!(jack.len(), 1);
            let jack = jack[0];
            assert!(g.types_of(jack).artifact && g.types_of(jack).legendary && !g.types_of(jack).creature);
            assert!(g.has_subtype(jack, "Vehicle"));
            assert_eq!(g.colors_of(jack), C);
            g.objects[jack.0 as usize].since_turn = 0;
            act(&mut g, Action::ActivateWith(jack, 0, setzer));
            settle(&mut g);
            assert!(g.types_of(jack).creature && g.keywords(jack).has(Keywords::FLYING));
            attack_with(&mut g, &[jack], q, first);
            force(&mut g, &[(2, coin)]);
            finish_combat(&mut g);
            assert_eq!(life(&g)[q], 37, "{seats} seats");
            let made = tokens(&g, 0, "Treasure");
            assert_eq!(made.len(), n, "{seats} seats, coin {coin}");
            assert!(made.iter().all(|&t| g.obj(t).tapped));
        }
    }
}

#[test]
fn amphin_mutineer_swaps_a_creature_for_a_salamander() {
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
fn tevals_judgment_offers_each_mode_once_a_turn() {
    let mut g = game_with(2, 8);
    put(&mut g, 0, "Teval's Judgment");
    let mut left = vec![0u8, 1, 2];
    for mode in [2u8, 0, 1] {
        let dead = graveyard(&mut g, 0, "Grizzly Bears");
        let spell = hand(&mut g, 0, "Regrowth");
        act(&mut g, Action::Cast(spell));
        run(&mut g, |g| {
            let l = g.legal_actions();
            let modes: Vec<u8> = l
                .iter()
                .filter_map(|a| match a {
                    Action::Mode(m) => Some(*m),
                    _ => None,
                })
                .collect();
            if modes.is_empty() {
                return pick(vec![obj(dead)])(g);
            }
            assert_eq!(modes, left, "the ones not chosen this turn");
            Action::Mode(mode)
        });
        left.retain(|&m| m != mode);
        assert_eq!(tokens(&g, 0, "Zombie Druid").len(), 1);
    }
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    let druid = tokens(&g, 0, "Zombie Druid")[0];
    assert_eq!((g.power(druid), g.toughness(druid)), (2, 2));
    assert_eq!(g.colors_of(druid), B);
}

#[test]
fn aligned_heart_makes_a_monk_for_each_rally_counter() {
    let mut g = game2();
    let heart = put(&mut g, 0, "Aligned Heart");
    for (turn, monks) in [(3, 1), (5, 3)] {
        turn_of(&mut g, turn, 0);
        for n in 0..3 {
            let opt = hand(&mut g, 0, "Shock");
            act(&mut g, Action::Cast(opt));
            run(&mut g, pick(vec![Target::Player(1)]));
            let want = if n == 0 { monks - turn as usize / 2 } else { monks };
            assert_eq!(tokens(&g, 0, "Monk").len(), want, "turn {turn}, spell {n}");
        }
        assert_eq!(g.obj(heart).kind_counters, turn as i32 / 2);
    }
    let monk = tokens(&g, 0, "Monk")[0];
    assert_eq!(g.colors_of(monk), W);
    assert!(g.power(monk) > 1, "prowess");
}

#[test]
fn monstrous_rage_pumps_and_leaves_a_monster_role() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let rage = hand(&mut g, 0, "Monstrous Rage");
    act(&mut g, Action::Cast(rage));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (5, 3));
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
    let role = tokens(&g, 0, "Monster Role");
    assert_eq!(role.len(), 1);
    assert_eq!(g.obj(role[0]).attached_to.map(|x| x.0), Some(bears));
    turn_of(&mut g, 4, 1);
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 3), "the Role stays");
}

#[test]
fn royal_treatment_gives_hexproof_and_a_royal_role() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let spell = hand(&mut g, 0, "Royal Treatment");
    act(&mut g, Action::Cast(spell));
    assert!(!object_targets(&g).contains(&theirs), "you control");
    run(&mut g, pick(vec![obj(bears)]));
    assert!(g.keywords(bears).has(Keywords::HEXPROOF));
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 3));
    assert_eq!(tokens(&g, 0, "Royal Role").len(), 1);
    // Another Role of yours on it replaces the first.
    let rage = hand(&mut g, 0, "Monstrous Rage");
    act(&mut g, Action::Cast(rage));
    run(&mut g, pick(vec![obj(bears)]));
    assert!(tokens(&g, 0, "Royal Role").is_empty());
    assert_eq!(tokens(&g, 0, "Monster Role").len(), 1);
}

#[test]
fn pollenbright_wings_makes_that_many_saprolings() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = multi(seats);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let wings = hand(&mut g, 0, "Pollenbright Wings");
        act(&mut g, Action::Cast(wings));
        run(&mut g, pick(vec![obj(bears)]));
        assert!(g.keywords(bears).has(Keywords::FLYING));
        attack_with(&mut g, &[bears], q, first);
        finish_combat(&mut g);
        assert_eq!(life(&g)[q], 38);
        let made = tokens(&g, 0, "Saproling");
        assert_eq!(made.len(), 2, "{seats} seats");
        assert_eq!(g.colors_of(made[0]), G);
    }
}

#[test]
fn selesnya_evangel_taps_another_creature_for_a_saproling() {
    let mut g = game2();
    let evangel = put(&mut g, 0, "Selesnya Evangel");
    assert!(!g
        .legal_actions()
        .contains(&Action::ActivateWith(evangel, 0, evangel)));
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(evangel, 0, bears));
    settle(&mut g);
    assert!(g.obj(evangel).tapped && g.obj(bears).tapped);
    let made = tokens(&g, 0, "Saproling");
    assert_eq!(made.len(), 1);
    assert_eq!((g.power(made[0]), g.toughness(made[0])), (1, 1));
}

#[test]
fn shroofus_counts_the_damage_of_each_saproling() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = multi(seats);
        let shroofus = put(&mut g, 0, "Shroofus Sproutsire");
        g.objects[shroofus.0 as usize].counters = 2; // 3/3
        let bears = put(&mut g, 0, "Grizzly Bears");
        attack_with(&mut g, &[shroofus, bears], q, first);
        finish_combat(&mut g);
        assert_eq!(life(&g)[q], 35);
        assert_eq!(
            tokens(&g, 0, "Saproling").len(),
            3,
            "{seats} seats: his 3, not the Bears' 2"
        );
    }
}

#[test]
fn scepter_of_celebration_makes_that_many_citizens() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = multi(seats);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let scepter = put(&mut g, 0, "Scepter of Celebration");
        act(&mut g, Action::Activate(scepter, 0));
        run(&mut g, pick(vec![obj(bears)]));
        assert_eq!((g.power(bears), g.toughness(bears)), (4, 2));
        assert!(g.keywords(bears).has(Keywords::TRAMPLE));
        attack_with(&mut g, &[bears], q, first);
        finish_combat(&mut g);
        assert_eq!(life(&g)[q], 36);
        let made = tokens(&g, 0, "Citizen");
        assert_eq!(made.len(), 4, "{seats} seats");
        assert_eq!(g.colors_of(made[0]), GW);
    }
}

#[test]
fn endless_foot_assault_sends_a_ninja_at_each_opponent() {
    for seats in [2usize, 4] {
        let mut g = multi(seats);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let foot = hand(&mut g, 0, "Endless Foot Assault");
        act(&mut g, Action::CastX(foot, 1)); // squad paid once
        settle(&mut g);
        assert_eq!(named(&g, 0, "Endless Foot Assault").len(), 2);
        let far = seats - 2;
        let q = far.max(1);
        attack_with(&mut g, &[bears], q, first);
        let ninjas = tokens(&g, 0, "Ninja");
        assert_eq!(ninjas.len(), 2 * (seats - 1), "{seats} seats: two Assaults");
        assert!(ninjas.iter().all(|&x| g.obj(x).tapped && g.colors_of(x) == B));
        finish_combat(&mut g);
        for p in 1..seats {
            let want = if p == q { 36 } else { 38 };
            assert_eq!(life(&g)[p], want, "{seats} seats, player {p}");
        }
    }
}

#[test]
fn roadkill_rodney_brings_copies_that_make_mutagen() {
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
    }
}

#[test]
fn friendly_neighborhood_gives_the_land_a_pump() {
    let mut g = game2();
    let forest = named(&g, 0, "Forest")[0];
    let aura = hand(&mut g, 0, "Friendly Neighborhood");
    act(&mut g, Action::Cast(aura));
    run(&mut g, pick(vec![obj(forest)]));
    let made = tokens(&g, 0, "Human Citizen");
    assert_eq!(made.len(), 3);
    assert_eq!(g.colors_of(made[0]), GW);
    put(&mut g, 1, "Grizzly Bears"); // not yours: not counted
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Activate(aura, 0));
    run(&mut g, pick(vec![obj(made[0])]));
    assert!(g.obj(forest).tapped);
    assert_eq!(
        (g.power(made[0]), g.toughness(made[0])),
        (4, 4),
        "three creatures"
    );
    turn_of(&mut g, 6, 1);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    assert_eq!(g.power(made[0]), 1, "until end of turn");
    assert!(
        !g.legal_actions().contains(&Action::Activate(aura, 0)),
        "only as a sorcery"
    );
}

#[test]
fn the_feather_returns_a_phoenix_tapped() {
    let d = bolt_cards::scripts::grown_token_def("feather").unwrap();
    assert_eq!((d.name.as_str(), d.subtypes.len(), d.colors), ("Feather", 0, R));
    assert!(d.token && d.types.artifact && !d.types.creature);
    let mut g = game2();
    let feather = put_token(&mut g, 0, "feather");
    graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Everquill Phoenix");
    assert!(
        !g.legal_actions().contains(&Action::Activate(feather, 0)),
        "no Phoenix card in your graveyard"
    );
    let phoenix = graveyard(&mut g, 0, "Everquill Phoenix");
    act(&mut g, Action::Activate(feather, 0));
    run(&mut g, pick(vec![obj(theirs), obj(phoenix)]));
    assert_eq!(g.obj(phoenix).zone, Zone::Battlefield);
    assert!(g.obj(phoenix).tapped);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert!(tokens(&g, 0, "Feather").is_empty(), "sacrificed");
}

#[test]
fn changelings_and_enchantment_creatures_are_as_printed() {
    let def = |k: &str| bolt_cards::scripts::grown_token_def(k).unwrap_or_else(|| panic!("{k}"));
    let d = def("shapeshifter_x_changeling_deathtouch");
    assert!(d.changeling && d.keywords.has(Keywords::DEATHTOUCH));
    let d = def("horror_2_2_black_enchantment");
    assert!(d.types.enchantment && d.types.creature);
    // Only that Horror is an enchantment.
    assert!(!def("zombie_1_1_white").types.enchantment && !def("zombie_1_1_white").changeling);
    let mut g = game2();
    let x = put_token(&mut g, 0, "shapeshifter_x_changeling_deathtouch");
    for sub in ["Elf", "Dragon", "Shapeshifter"] {
        assert!(g.has_subtype(x, sub), "{sub}");
    }
}

#[test]
fn the_companion_human_makes_your_doctors_cheaper() {
    let mut g = game_with(2, 1); // five lands
    let doctor = hand(&mut g, 0, "The Eighth Doctor"); // {4}{W}{U}
    let engine = hand(&mut g, 0, "Wurmcoil Engine"); // {6}
    assert!(!g.legal_actions().contains(&Action::Cast(doctor)));
    let theirs = put_token(&mut g, 1, "human_1_1_white_doctors_cost_less");
    assert!(
        !g.legal_actions().contains(&Action::Cast(doctor)),
        "spells its controller casts"
    );
    assert_eq!(g.colors_of(theirs), W);
    put_token(&mut g, 0, "human_1_1_white_doctors_cost_less");
    assert!(g.legal_actions().contains(&Action::Cast(doctor)));
    assert!(
        !g.legal_actions().contains(&Action::Cast(engine)),
        "only Doctor spells"
    );
}

#[test]
fn mark_of_the_rani_pumps_and_goads() {
    let d = bolt_cards::scripts::grown_token_def("mark_of_the_rani").unwrap();
    assert_eq!((d.name.as_str(), d.colors), ("Mark of the Rani", R));
    assert_eq!(d.subtypes, ["Aura"]);
    assert!(d.token && d.types.enchantment && !d.types.creature);
    let mut g = game_n(4);
    let bears = put(&mut g, 2, "Grizzly Bears");
    let other = put(&mut g, 2, "Grizzly Bears");
    let mark = put_token(&mut g, 0, "mark_of_the_rani");
    let zcc = g.obj(bears).zcc;
    g.objects[mark.0 as usize].attached_to = Some((bears, zcc));
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 4));
    assert!(g.is_goaded(bears) && !g.is_goaded(other));
}

#[test]
fn scurry_of_gremlins_counts_the_gremlins_for_energy() {
    let mut g = game_with(2, 8);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let scurry = hand(&mut g, 0, "Scurry of Gremlins");
    cast_with(&mut g, scurry, first);
    let made = tokens(&g, 0, "Gremlin");
    assert_eq!(made.len(), 2);
    assert_eq!(g.players[0].energy, 3, "two Gremlins and the Bears");
    assert!(
        !g.legal_actions().contains(&Action::Activate(scurry, 0)),
        "four to pay"
    );
    g.players[0].energy = 5;
    act(&mut g, Action::Activate(scurry, 0));
    settle(&mut g);
    assert_eq!(g.players[0].energy, 1);
    for x in [made[0], made[1], bears] {
        assert!(g.keywords(x).has(Keywords::HASTE));
    }
    assert_eq!((g.power(made[0]), g.toughness(made[0])), (2, 1));
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 2));
    assert_eq!(g.power(theirs), 2, "creatures you control");
    turn_of(&mut g, 4, 1);
    assert_eq!(g.power(bears), 2, "until end of turn");
}

#[test]
fn tarmogoyf_nest_makes_a_tarmogoyf() {
    let mut g = game2();
    let forest = named(&g, 0, "Forest")[0];
    let nest = hand(&mut g, 0, "Tarmogoyf Nest");
    act(&mut g, Action::Cast(nest));
    run(&mut g, pick(vec![obj(forest)]));
    // A creature card in your graveyard, an instant in theirs: two card types.
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 1, "Shock");
    // The Forest itself taps for the ability, so it mustn't be one of the lands that paid for the Nest.
    g.objects[forest.0 as usize].tapped = false;
    act(&mut g, Action::Activate(nest, 0));
    settle(&mut g);
    assert!(g.obj(forest).tapped);
    let goyf = tokens(&g, 0, "Tarmogoyf");
    assert_eq!(goyf.len(), 1);
    let goyf = goyf[0];
    assert!(g.has_subtype(goyf, "Lhurgoyf"));
    assert_eq!(g.colors_of(goyf), G);
    assert_eq!((g.power(goyf), g.toughness(goyf)), (2, 3));
    graveyard(&mut g, 1, "Divination"); // a sorcery
    assert_eq!((g.power(goyf), g.toughness(goyf)), (3, 4));
    let printed = &bolt_cards::scripts::grown_token_def("tarmogoyf").unwrap();
    assert_eq!(printed.cost.mana_value(), 2, "a {{1}}{{G}} creature");
}

#[test]
fn the_prydwen_musters_knights_that_grow_with_artifacts() {
    let mut g = game_with(2, 8);
    let ship = hand(&mut g, 0, "The Prydwen, Steel Flagship");
    cast_with(&mut g, ship, first);
    assert!(tokens(&g, 0, "Human Knight").is_empty(), "another artifact");
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, first);
    let knight = tokens(&g, 0, "Human Knight");
    assert_eq!(knight.len(), 1);
    let knight = knight[0];
    assert_eq!(g.colors_of(knight), W);
    assert_eq!((g.power(knight), g.toughness(knight)), (4, 4), "this turn");
    turn_of(&mut g, 4, 1);
    assert_eq!((g.power(knight), g.toughness(knight)), (2, 2));
    // Their artifact isn't under your control.
    let theirs = hand(&mut g, 1, "Sol Ring");
    cast_with(&mut g, theirs, first);
    assert_eq!(g.power(knight), 2);
    assert_eq!(tokens(&g, 0, "Human Knight").len(), 1);
    // Crew 2.
    turn_of(&mut g, 5, 0);
    assert!(!g.types_of(ship).creature);
    act(&mut g, Action::ActivateWith(ship, 0, knight));
    settle(&mut g);
    assert!(g.types_of(ship).creature && g.keywords(ship).has(Keywords::FLYING));
    assert_eq!((g.power(ship), g.toughness(ship)), (6, 6));
}

#[test]
fn the_eleventh_hour_tells_its_story() {
    let mut g = game2();
    let doctor = g.add_card(0, cid("The Eighth Doctor"), Zone::Library);
    let hour = hand(&mut g, 0, "The Eleventh Hour");
    act(&mut g, Action::Cast(hour));
    let mut picks = vec![];
    run(&mut g, |g| {
        let l = g.legal_actions();
        picks.extend(l.iter().copied().filter(|a| matches!(a, Action::Pick(_))));
        let want = Action::Pick(doctor);
        if l.contains(&want) {
            want
        } else {
            l[0]
        }
    });
    assert_eq!(picks, [Action::Pick(doctor)], "only a Doctor card");
    assert_eq!(g.obj(doctor).zone, Zone::Hand);
    turn_of(&mut g, 5, 0);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
    let human = tokens(&g, 0, "Human");
    assert_eq!(human.len(), 1);
    assert_eq!((g.power(human[0]), g.colors_of(human[0])), (1, W));
    let theirs = put(&mut g, 1, "Grizzly Bears");
    advance(&mut g, |g| {
        g.turn == 7 && matches!(g.pending, Pending::ChooseTarget(_))
    });
    run(&mut g, pick(vec![obj(theirs)]));
    let zero = tokens(&g, 0, "Prisoner Zero");
    assert_eq!(zero.len(), 1);
    let zero = zero[0];
    assert!(g.types_of(zero).legendary);
    assert!(g.has_subtype(zero, "Alien") && !g.has_subtype(zero, "Bear"));
    assert_eq!((g.power(zero), g.toughness(zero)), (2, 2));
    assert_eq!(g.colors_of(zero), G);
    assert_eq!(g.obj(hour).zone, Zone::Graveyard, "after III");
}

#[test]
fn vernal_sovereign_brings_elementals_that_count_your_creatures() {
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

/// The count is a characteristic-defining ability (CR 604.3): an effect that sets base power and
/// toughness wins over it.
#[test]
fn counting_tokens_take_a_set_base_power_and_toughness() {
    for key in ["elemental_green_white_your_creatures", "sculpture_per_sculpture"] {
        let mut g = game_with(2, 8);
        let x = put_token(&mut g, 0, key);
        put_token(&mut g, 0, key);
        g.objects[x.0 as usize].counters = 1;
        assert_eq!((g.power(x), g.toughness(x)), (3, 3), "{key}: two and a counter");
        let umbra = hand(&mut g, 0, "Octopus Umbra"); // base power and toughness 8/8
        act(&mut g, Action::Cast(umbra));
        run(&mut g, pick(vec![obj(x)]));
        assert_eq!((g.power(x), g.toughness(x)), (9, 9), "{key}: 8/8 and a counter");
    }
}

#[test]
fn the_human_monk_taps_for_green_and_the_pirate_cant_block() {
    let mut g = game2();
    let monk = put_token(&mut g, 0, "human_monk_1_1_green_mana");
    let before = g.players[0].pool.len();
    g.manual_mana[0] = true; // mana moves are offered only then
    act(&mut g, Action::TapForMana(monk, 4));
    g.manual_mana[0] = false;
    assert!(g.obj(monk).tapped);
    assert_eq!(g.players[0].pool.len(), before + 1);
    put_token(&mut g, 1, "pirate_4_2_red_cant_block");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[bears], 1, first);
    advance(&mut g, |g| {
        let blocks = |a: &Action| format!("{a:?}").starts_with("Block");
        assert!(!g.legal_actions().iter().any(blocks));
        g.step == Step::Main2
    });
    assert_eq!(life(&g)[1], 38, "unblocked");
}

#[test]
fn goblin_town_flunkies_amass_goblins_onto_one_army() {
    let mut g = game_with(2, 8);
    for n in 1..=2 {
        let flunkies = hand(&mut g, 0, "Goblin-town Flunkies");
        cast_with(&mut g, flunkies, first);
        assert!(g.keywords(flunkies).has(Keywords::HASTE));
        let army = tokens(&g, 0, "Goblin Army");
        assert_eq!(army.len(), 1, "the second one goes onto the first Army");
        assert_eq!((g.power(army[0]), g.toughness(army[0])), (n, n));
        assert!(g.has_subtype(army[0], "Goblin") && g.has_subtype(army[0], "Army"));
        assert_eq!(g.colors_of(army[0]), B);
    }
}

#[test]
fn amassing_goblins_makes_an_army_of_another_kind_a_goblin_too() {
    let mut g = game_with(2, 8);
    let zombies = put_token(&mut g, 0, "zombie_army");
    g.objects[zombies.0 as usize].counters = 3;
    let theirs = put_token(&mut g, 1, "zombie_army");
    g.objects[theirs.0 as usize].counters = 1;
    let pair = put(&mut g, 0, "Fearsome Goblin Pair");
    murder(&mut g, pair);
    assert!(tokens(&g, 0, "Goblin Army").is_empty(), "no new token");
    assert_eq!((g.power(zombies), g.toughness(zombies)), (7, 7));
    for sub in ["Zombie", "Goblin", "Army"] {
        assert!(g.has_subtype(zombies, sub), "{sub}");
    }
    assert_eq!(g.power(theirs), 1, "an Army you control");
    assert!(!g.has_subtype(theirs, "Goblin"));
}

#[test]
fn misty_mountains_raider_asks_which_army() {
    for want in [0, 1] {
        let mut g = game2();
        put(&mut g, 0, "Misty Mountains Raider");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let armies = [
            put_token(&mut g, 0, "zombie_army"),
            put_token(&mut g, 0, "goblin_army"),
        ];
        for a in armies {
            g.objects[a.0 as usize].counters = 1;
        }
        let mut asked = vec![];
        // Whenever you attack: the Raider itself stays home.
        attack_with(&mut g, &[bears], 1, |g| {
            asked = g.legal_actions();
            Action::Pick(armies[want])
        });
        assert_eq!(asked, armies.map(Action::Pick), "the player chooses");
        assert_eq!(g.power(armies[want]), 3);
        assert_eq!(g.power(armies[1 - want]), 1);
        assert_eq!(
            g.has_subtype(armies[0], "Goblin"),
            want == 0,
            "only the chosen one"
        );
        assert_eq!(tokens(&g, 0, "Goblin Army").len(), 1);
    }
}

#[test]
fn gathering_of_darkness_returns_a_creature_card_or_none_and_amasses() {
    for take in [true, false] {
        let mut g = game2();
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        let murder = graveyard(&mut g, 0, "Murder");
        let theirs = graveyard(&mut g, 1, "Grizzly Bears");
        let card = hand(&mut g, 0, "Gathering of Darkness");
        let mut offered = vec![];
        cast_with(&mut g, card, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Target(obj(bears))) {
                offered = object_targets(g);
                assert!(l.contains(&Action::No), "up to one");
                return if take {
                    Action::Target(obj(bears))
                } else {
                    Action::No
                };
            }
            l[0]
        });
        assert_eq!(offered, vec![bears], "only your creature cards");
        assert_eq!(g.players[0].hand.contains(&bears), take);
        assert_eq!(g.players[0].graveyard.contains(&bears), !take);
        assert!(g.players[0].graveyard.contains(&murder));
        assert!(g.players[1].graveyard.contains(&theirs));
        let army = tokens(&g, 0, "Goblin Army");
        assert_eq!(army.len(), 1);
        assert_eq!((g.power(army[0]), g.toughness(army[0])), (3, 3));
    }
}

#[test]
fn rage_into_the_valley_draws_loses_one_and_amasses() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Rage into the Valley");
    let (before, cards) = (life(&g), g.players[0].hand.len());
    cast_with(&mut g, card, first);
    assert_eq!(g.players[0].hand.len(), cards, "the spell left, one card came");
    assert_eq!(life(&g), vec![before[0] - 1, before[1]]);
    let army = tokens(&g, 0, "Goblin Army");
    assert_eq!(army.len(), 1);
    assert_eq!((g.power(army[0]), g.toughness(army[0])), (2, 2));
}

#[test]
fn replicating_ring_makes_eight_snow_rings_at_its_eighth_night_counter() {
    let mut g = game2();
    let ring = put(&mut g, 0, "Replicating Ring");
    assert!(g.def_of(ring).types.snow);
    g.objects[ring.0 as usize].kind_counters = 6;
    turn_of(&mut g, 4, 1);
    assert_eq!(g.objects[ring.0 as usize].kind_counters, 6, "your upkeep only");
    turn_of(&mut g, 5, 0);
    assert_eq!(g.objects[ring.0 as usize].kind_counters, 7);
    assert!(tokens(&g, 0, "Replicated Ring").is_empty());
    turn_of(&mut g, 7, 0);
    assert_eq!(g.objects[ring.0 as usize].kind_counters, 0, "all of them removed");
    let rings = tokens(&g, 0, "Replicated Ring");
    assert_eq!(rings.len(), 8);
    for r in rings {
        let d = g.def_of(r);
        assert!(d.types.snow && d.types.artifact && !d.types.creature);
        assert_eq!(d.mana, g.def_of(ring).mana, "one mana of any color");
    }
}

#[test]
fn vengeful_regrowth_makes_a_warrior_for_each_land_it_returns() {
    for want in 0..=3 {
        let mut g = game_with(2, 8);
        let lands: Vec<ObjId> = (0..4).map(|_| graveyard(&mut g, 0, "Forest")).collect();
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        let theirs = graveyard(&mut g, 1, "Forest");
        let card = hand(&mut g, 0, "Vengeful Regrowth");
        let mut chosen = 0;
        cast_with(&mut g, card, |g| {
            let offered = object_targets(g);
            assert!(!offered.contains(&bears) && !offered.contains(&theirs));
            if chosen < want {
                chosen += 1;
                Action::Target(obj(lands[chosen - 1]))
            } else {
                Action::No
            }
        });
        for (i, &l) in lands.iter().enumerate() {
            let o = &g.objects[l.0 as usize];
            let back = i < want;
            assert_eq!(o.zone == Zone::Battlefield, back, "{want}: land {i}");
            assert!(!back || o.tapped);
        }
        assert_eq!(tokens(&g, 0, "Plant Warrior").len(), want);
    }
}

#[test]
fn vengeful_regrowth_flashes_back() {
    let mut g = game_with(2, 8);
    let land = graveyard(&mut g, 0, "Forest");
    let card = graveyard(&mut g, 0, "Vengeful Regrowth");
    act(&mut g, Action::CastFlashback(card));
    run(&mut g, |g| {
        let l = g.legal_actions();
        let want = Action::Target(obj(land));
        if l.contains(&want) {
            want
        } else {
            Action::No
        }
    });
    assert_eq!(g.objects[card.0 as usize].zone, Zone::Exile);
    assert_eq!(tokens(&g, 0, "Plant Warrior").len(), 1);
}

#[test]
fn vengeful_regrowth_counts_only_lands_still_there() {
    let mut g = game_with(2, 8);
    let lands: Vec<ObjId> = (0..2).map(|_| graveyard(&mut g, 0, "Forest")).collect();
    let card = hand(&mut g, 0, "Vengeful Regrowth");
    act(&mut g, Action::Cast(card));
    let mut picks = lands.clone().into_iter();
    while !matches!(g.pending, Pending::Priority(_)) {
        let a = picks.next().map_or(Action::No, |l| Action::Target(obj(l)));
        act(&mut g, a);
    }
    // In response, one of them leaves the graveyard.
    g.players[0].graveyard.retain(|&c| c != lands[0]);
    g.exile.push(lands[0]);
    let gone = &mut g.objects[lands[0].0 as usize];
    gone.zone = Zone::Exile;
    gone.zcc += 1;
    settle(&mut g);
    assert_eq!(g.objects[lands[0].0 as usize].zone, Zone::Exile);
    assert_eq!(g.objects[lands[1].0 as usize].zone, Zone::Battlefield);
    assert_eq!(tokens(&g, 0, "Plant Warrior").len(), 1);
}

/// Seat 0's `a` attacks seat 2 and its Bears another player, unblocked; up to `a`'s combat damage trigger
/// on the stack. The Bears are declared first or last.
fn hits_seat_2_beside_bears(g: &mut Game, a: ObjId, bears_at: usize, bears_first: bool) {
    let bears = put(g, 0, "Grizzly Bears");
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    let mut attacks = [(a, 2), (bears, bears_at)];
    if bears_first {
        attacks.reverse();
    }
    for (x, q) in attacks {
        act(g, Action::AttackPlayer(x, q));
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| !g.items.is_empty() && g.pending == Pending::Priority(0));
    assert_eq!(g.items.len(), 1, "only its trigger");
}

/// The engine: "that player" of a combat damage trigger is the player it hit, even if the creature dies
/// before the trigger resolves (CR 603.10, 608.2h).
#[test]
fn a_hit_player_is_remembered_though_the_attacker_dies() {
    for (bears_at, bears_first) in [(1, true), (1, false), (3, true), (3, false)] {
        let mut g = multi(4);
        let reaver = put(&mut g, 0, "Liliana's Reaver");
        hits_seat_2_beside_bears(&mut g, reaver, bears_at, bears_first);
        let cards = |g: &Game| -> Vec<usize> { (1..4).map(|q| g.players[q].hand.len()).collect() };
        let before = cards(&g);
        murder(&mut g, reaver);
        assert_eq!(g.objects[reaver.0 as usize].zone, Zone::Graveyard);
        let lost: Vec<usize> = before.iter().zip(cards(&g)).map(|(b, a)| b - a).collect();
        assert_eq!(lost, [0, 1, 0], "seat 2 discards, whoever the Bears attacked");
        assert_eq!(tokens(&g, 0, "Zombie").len(), 1);
    }
}

/// The same for Vexing Radgull, whose "if they don't have any rad counters" also asks about that player.
#[test]
fn a_hit_player_gets_the_rad_counters_though_the_radgull_dies() {
    for (bears_at, bears_first) in [(1, true), (1, false), (3, true), (3, false)] {
        let mut g = multi(4);
        let gull = put(&mut g, 0, "Vexing Radgull");
        hits_seat_2_beside_bears(&mut g, gull, bears_at, bears_first);
        murder(&mut g, gull);
        assert_eq!(g.objects[gull.0 as usize].zone, Zone::Graveyard);
        let rad: Vec<i32> = (0..4).map(|p| g.t8.rad[p].0).collect();
        assert_eq!(rad, [0, 0, 2, 0], "seat 2, whoever the Bears attacked");
    }
}

#[test]
fn the_assassin_makes_the_player_it_hits_lose() {
    let mut g = game2();
    let a = put_token(&mut g, 0, "assassin_1_1_black_lose");
    attack_with(&mut g, &[a], 1, first);
    advance(&mut g, |g| g.is_over());
    assert!(g.players[1].lost && !g.players[0].lost);
    // Four players, with and without the Assassin dying in response to its trigger.
    for killed in [false, true] {
        let mut g = multi(4);
        let a = put_token(&mut g, 0, "assassin_1_1_black_lose");
        hits_seat_2_beside_bears(&mut g, a, 3, false);
        if killed {
            murder(&mut g, a);
        }
        finish_combat(&mut g);
        let lost: Vec<bool> = (0..4).map(|p| g.players[p].lost).collect();
        assert_eq!(lost, [false, false, true, false], "only the player it hit");
        assert!(!g.is_over());
    }
}

/// Seat 0's next upkeep, with a trigger on the stack.
fn to_own_upkeep(g: &mut Game) {
    advance(g, |g| {
        g.turn > 3
            && g.active == 0
            && g.step == Step::Upkeep
            && !g.items.is_empty()
            && g.pending == Pending::Priority(0)
    });
}

#[test]
fn goblin_kaboomist_lays_a_mine_then_risks_itself() {
    for seats in [2, 4] {
        for (coin, survives) in [(0, true), (1, false)] {
            let mut g = multi(seats);
            let gob = put(&mut g, 0, "Goblin Kaboomist");
            to_own_upkeep(&mut g);
            assert_eq!(g.turn as usize, 3 + seats, "only at your own upkeep");
            assert!(tokens(&g, 0, "Land Mine").is_empty());
            force(&mut g, &[(2, coin)]);
            settle(&mut g);
            let mine = tokens(&g, 0, "Land Mine");
            assert_eq!(mine.len(), 1, "whatever the coin says");
            assert!(g.types_of(mine[0]).artifact && !g.types_of(mine[0]).creature);
            assert_eq!(g.obj(gob).zone == Zone::Battlefield, survives, "coin {coin}");
            assert_eq!(g.obj(gob).damage, 0);
            assert_eq!(life(&g), vec![40; seats]);
        }
    }
}

#[test]
fn goblin_kaboomist_gone_in_response_still_leaves_a_mine() {
    let mut g = multi(4);
    let gob = put(&mut g, 0, "Goblin Kaboomist");
    to_own_upkeep(&mut g);
    force(&mut g, &[(2, 1)]);
    murder(&mut g, gob);
    assert_eq!(tokens(&g, 0, "Land Mine").len(), 1);
    assert_eq!(g.obj(gob).zone, Zone::Graveyard);
}

#[test]
fn the_land_mine_hits_an_attacker_without_flying() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = multi(seats);
        let mine = put_token(&mut g, 0, "land_mine");
        let bears = put(&mut g, q, "Grizzly Bears");
        let angel = put(&mut g, q, "Serra Angel");
        let home = put(&mut g, q, "Savannah Lions");
        let own = put(&mut g, 0, "Grizzly Bears");
        let blow_up = Action::Activate(mine, 0);
        assert!(!g.legal_actions().contains(&blow_up), "nothing attacks");
        advance(&mut g, |g| g.pending == Pending::DeclareAttackers(q));
        attack_with(&mut g, &[bears, angel], 0, first);
        advance(&mut g, |g| g.pending == Pending::Priority(0));
        assert_eq!(g.step, Step::DeclareAttackers);
        act(&mut g, blow_up);
        assert_eq!(object_targets(&g), [bears], "not the flier, nor those at home");
        run(&mut g, pick(vec![obj(bears)]));
        assert_eq!(g.obj(bears).zone, Zone::Graveyard);
        assert!(tokens(&g, 0, "Land Mine").is_empty(), "sacrificed");
        assert_eq!(g.permanents(0).filter(|&x| g.obj(x).tapped).count(), 1, "{{R}}");
        for x in [angel, home, own] {
            assert_eq!(g.obj(x).zone, Zone::Battlefield);
        }
    }
}

#[test]
fn vrondiss_may_make_a_dragon_spirit_when_dealt_damage() {
    for (seats, q) in [(2, 1), (4, 2)] {
        for yes in [true, false] {
            let mut g = multi(seats);
            let v = put(&mut g, q, "Vrondiss, Rage of Ancients");
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            act(&mut g, Action::Cast(bolt));
            advance(&mut g, |g| {
                matches!(g.pending, Pending::ChooseTarget(_)) || g.items.is_empty()
            });
            act(&mut g, Action::Target(obj(v)));
            run(&mut g, |g| {
                assert_eq!(g.pending, Pending::Decide(q), "its controller is asked");
                if yes {
                    Action::Yes
                } else {
                    Action::No
                }
            });
            let made = tokens(&g, q, "Dragon Spirit");
            assert_eq!(made.len(), usize::from(yes));
            assert!(tokens(&g, 0, "Dragon Spirit").is_empty());
            assert_eq!(g.obj(v).damage, 3);
            for t in made {
                assert_eq!((g.power(t), g.toughness(t)), (5, 4));
                assert_eq!(g.colors_of(t), RG);
            }
        }
    }
}

/// Two creatures deal it damage at the same time: it's dealt damage once (CR 603.2c).
#[test]
fn vrondiss_blocked_by_two_makes_one_dragon_spirit() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = multi(seats);
        let v = put(&mut g, 0, "Vrondiss, Rage of Ancients");
        let (a, b) = (put(&mut g, q, "Savannah Lions"), put(&mut g, q, "Llanowar Elves"));
        attack_with(&mut g, &[v], q, first);
        advance(&mut g, |g| g.pending == Pending::DeclareBlockers(q));
        for x in [a, b] {
            act(
                &mut g,
                Action::Block {
                    blocker: x,
                    attacker: v,
                },
            );
        }
        act(&mut g, Action::FinishBlocks);
        let mut asked = 0;
        fight(&mut g, |g| {
            if g.legal_actions().contains(&Action::Yes) {
                asked += 1;
                return Action::Yes;
            }
            first(g)
        });
        assert_eq!((g.obj(v).zone, g.obj(v).damage), (Zone::Battlefield, 3));
        assert_eq!(
            (asked, tokens(&g, 0, "Dragon Spirit").len()),
            (1, 1),
            "{seats} seats"
        );
    }
}

#[test]
fn vrondiss_may_ping_itself_when_you_roll() {
    for seats in [2, 4] {
        for (ping, spirit) in [(true, true), (true, false), (false, false)] {
            let mut g = multi(seats);
            let v = put(&mut g, 0, "Vrondiss, Rage of Ancients");
            let theirs = put(&mut g, 1, "Vrondiss, Rage of Ancients");
            let roller = hand(&mut g, 0, "Earth-Cult Elemental");
            act(&mut g, Action::Cast(roller));
            advance(&mut g, |g| {
                g.obj(roller).zone == Zone::Battlefield && !g.items.is_empty()
            });
            force(&mut g, &[(20, 14)]); // a 15: each opponent sacrifices a permanent
            let mut asked = 0;
            run(&mut g, |g| {
                if !g.legal_actions().contains(&Action::Yes) {
                    return first(g);
                }
                assert_eq!(g.pending, Pending::Decide(0), "you rolled");
                asked += 1;
                if [ping, spirit][asked - 1] {
                    Action::Yes
                } else {
                    Action::No
                }
            });
            assert_eq!(asked, 1 + usize::from(ping), "the roll, then the damage");
            assert_eq!(g.obj(v).damage, i32::from(ping));
            assert_eq!((g.obj(theirs).zone, g.obj(theirs).damage), (Zone::Battlefield, 0));
            assert_eq!(tokens(&g, 0, "Dragon Spirit").len(), usize::from(spirit));
        }
    }
}

#[test]
fn the_dragon_spirit_goes_once_it_deals_damage() {
    for (seats, q) in [(2, 1), (4, 2)] {
        // To a player.
        let mut g = multi(seats);
        let t = put_token(&mut g, 0, "dragon_spirit_5_4_red_green");
        attack_with(&mut g, &[t], q, first);
        assert_eq!(tokens(&g, 0, "Dragon Spirit").len(), 1);
        finish_combat(&mut g);
        assert_eq!(life(&g)[q], 35);
        assert!(tokens(&g, 0, "Dragon Spirit").is_empty());
        // To a creature that blocks it.
        let mut g = multi(seats);
        let t = put_token(&mut g, 0, "dragon_spirit_5_4_red_green");
        let bears = put(&mut g, q, "Grizzly Bears");
        attack_with(&mut g, &[t], q, first);
        advance(&mut g, |g| g.pending == Pending::DeclareBlockers(q));
        act(
            &mut g,
            Action::Block {
                blocker: bears,
                attacker: t,
            },
        );
        act(&mut g, Action::FinishBlocks);
        fight(&mut g, first);
        assert_eq!(g.obj(bears).zone, Zone::Graveyard);
        assert!(tokens(&g, 0, "Dragon Spirit").is_empty());
        assert_eq!(life(&g)[q], 40);
    }
}

/// Its trigger sacrifices it: that's a sacrifice for other abilities too, once.
#[test]
fn the_dragon_spirit_is_sacrificed() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = multi(seats);
        put(&mut g, 0, "Mayhem Devil");
        let t = put_token(&mut g, 0, "dragon_spirit_5_4_red_green");
        attack_with(&mut g, &[t], q, first);
        let mut shots = 0;
        fight(&mut g, |g| {
            let at = Action::Target(Target::Player(q));
            if g.legal_actions().contains(&at) {
                shots += 1;
                return at;
            }
            first(g)
        });
        assert!(tokens(&g, 0, "Dragon Spirit").is_empty());
        assert_eq!(
            (shots, life(&g)[q]),
            (1, 34),
            "{seats} seats: 5 from it, 1 from the Devil"
        );
    }
}

/// A player can't sacrifice what they don't control (CR 701.21a): the token changed hands in response.
#[test]
fn the_dragon_spirit_is_not_sacrificed_by_another_player() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = multi(seats);
        let t = put_token(&mut g, 0, "dragon_spirit_5_4_red_green");
        attack_with(&mut g, &[t], q, first);
        advance(&mut g, |g| !g.items.is_empty());
        g.objects[t.0 as usize].controller = q;
        settle(&mut g);
        assert_eq!(tokens(&g, q, "Dragon Spirit"), [t], "{seats} seats");
    }
}

#[test]
fn the_dragon_spirit_goes_after_noncombat_damage_too() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = multi(seats);
        let t = put_token(&mut g, 0, "dragon_spirit_5_4_red_green");
        let bears = put(&mut g, q, "Grizzly Bears");
        let rebuke = hand(&mut g, 0, "Rocky Rebuke");
        cast_with(&mut g, rebuke, pick(vec![obj(t), obj(bears)]));
        assert_eq!(g.obj(bears).zone, Zone::Graveyard);
        assert!(tokens(&g, 0, "Dragon Spirit").is_empty(), "{seats} seats");
    }
}

/// Damage that destroys Vrondiss is still dealt to it.
#[test]
fn vrondiss_makes_a_dragon_spirit_as_it_dies() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = multi(seats);
        let v = put(&mut g, q, "Vrondiss, Rage of Ancients");
        g.objects[v.0 as usize].damage = 1;
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, |g| {
            let l = g.legal_actions();
            let want = [Action::Target(obj(v)), Action::Yes];
            want.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
        });
        assert_eq!(g.obj(v).zone, Zone::Graveyard);
        assert_eq!(tokens(&g, q, "Dragon Spirit").len(), 1, "{seats} seats");
    }
}

/// "One or more dice": two dice rolled together ask once.
#[test]
fn vrondiss_asks_once_for_two_dice() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let v = put(&mut g, 0, "Vrondiss, Rage of Ancients");
        let wild = hand(&mut g, 0, "Wild Endeavor");
        let mut asked = 0;
        cast_with(&mut g, wild, |g| {
            if matches!(g.decision, Some(bolt_core::Decision::May)) {
                asked += 1;
                return Action::No;
            }
            first(g)
        });
        assert_eq!(g.obj(wild).zone, Zone::Graveyard);
        assert_eq!((asked, g.obj(v).damage), (1, 0), "{seats} seats");
    }
}

#[test]
fn nettling_nuisance_gives_the_player_it_hits_a_goaded_pirate() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = multi(seats);
        let n = put(&mut g, 0, "Nettling Nuisance");
        let seer = put(&mut g, 0, "Faerie Seer");
        attack_with(&mut g, &[n, seer], q, first);
        finish_combat(&mut g);
        assert_eq!(life(&g)[q], 36);
        let made: Vec<usize> = (0..seats).map(|p| tokens(&g, p, "Pirate").len()).collect();
        let want: Vec<usize> = (0..seats).map(|p| usize::from(p == q)).collect();
        assert_eq!(made, want, "one, for the player hit");
        let pirate = tokens(&g, q, "Pirate")[0];
        assert_eq!((g.power(pirate), g.toughness(pirate)), (4, 2));
        assert_eq!(g.colors_of(pirate), R);
        // Goaded for good: still on that player's second turn from now, Nuisance gone.
        murder(&mut g, n);
        let turn = g.turn + (q + seats) as u32;
        let mut guard = 0;
        while (g.turn, g.pending) != (turn, Pending::DeclareAttackers(q)) {
            guard += 1;
            assert!(guard < 2000, "stuck at {:?}", g.pending);
            let l = g.legal_actions();
            let quiet = [Action::FinishAttacks, Action::FinishBlocks, Action::PassPriority];
            let a = quiet.into_iter().find(|a| l.contains(a)).unwrap_or(l[0]);
            act(&mut g, a);
        }
        assert!(g.is_goaded(pirate));
        let l = g.legal_actions();
        assert!(!l.contains(&Action::FinishAttacks), "it attacks if able");
        if seats > 2 {
            assert!(
                !l.contains(&Action::AttackPlayer(pirate, 0)),
                "a player other than you"
            );
            assert!(l.contains(&Action::AttackPlayer(pirate, 3)));
        }
    }
}

/// The hit that puts a player out of the game: they've left when the ability resolves, so nobody creates a
/// Pirate (CR 800.4b). With two players the game is over.
#[test]
fn nettling_nuisance_gives_nothing_to_a_player_who_has_left() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = multi(seats);
        let n = put(&mut g, 0, "Nettling Nuisance");
        g.players[q].life = 3;
        attack_with(&mut g, &[n], q, first);
        let mut guard = 0;
        while !g.is_over() && !(g.step == Step::Main2 && g.items.is_empty()) {
            guard += 1;
            assert!(guard < 300, "stuck at {:?}", g.pending);
            let l = g.legal_actions();
            let quiet = [Action::FinishBlocks, Action::PassPriority];
            act(&mut g, quiet.into_iter().find(|a| l.contains(a)).unwrap_or(l[0]));
        }
        assert_eq!(g.is_over(), seats == 2);
        if seats > 2 {
            assert!(g.has_left(q));
        }
        for p in 0..seats {
            assert!(tokens(&g, p, "Pirate").is_empty(), "seat {p} of {seats}");
        }
    }
}

#[test]
fn nettling_nuisance_triggers_for_each_player_hit_and_only_for_faeries() {
    let mut g = multi(4);
    let n = put(&mut g, 0, "Nettling Nuisance");
    let seer = put(&mut g, 0, "Faerie Seer");
    let bears = put(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for (a, q) in [(n, 1), (seer, 2), (bears, 3)] {
        act(&mut g, Action::AttackPlayer(a, q));
    }
    act(&mut g, Action::FinishAttacks);
    finish_combat(&mut g);
    let made: Vec<usize> = (0..4).map(|p| tokens(&g, p, "Pirate").len()).collect();
    assert_eq!(made, [0, 1, 1, 0], "the Bears aren't a Faerie");
}

#[test]
fn every_lane_tokens_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_TOKENS_SCRIPTED {
        supported(name);
    }
}
