//! Push 5 core, lane scope: static scopes and keyword forms (bolt-core game/w5c_scope.rs), each
//! tested on a made-up card that opts in. The cards they unlock are in tests/w5_scope.rs. Helpers
//! copied from tests/w5_core_small.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAWho};
use bolt_core::game::MAX_SEATS;
use bolt_core::Filter;
use bolt_core::{
    Ability, Action, Activated, CardDef, CommanderOptions, Condition, Decision, Effect, Game, Keywords,
    ManaCost, ObjId, Pending, Pick, Scope, Static, StaticCondition, Step, Target, Trigger, W5cFlashFor,
    W5cScopeEffect, W5cScopeExt, W5cScopeOf as Of, W5cWhose, When, Who, Zone,
};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with five of each basic land. Every priority stop is visible.
fn game_n(n: usize) -> Game {
    game_k(n, 5)
}

/// As `game_n`, every player with `k` of each basic land.
fn game_k(n: usize, k: usize) -> Game {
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
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

/// A permanent for `p`, there since before this turn (no summoning sickness).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    put_def(g, p, cid(name))
}

fn put_def(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// Adds a made-up card to the game's definitions; its index.
fn made_up(g: &mut Game, d: CardDef) -> usize {
    let mut all = g.defs.to_vec();
    all.push(d);
    g.defs = std::sync::Arc::new(all);
    g.defs.len() - 1
}

fn creature(name: &str, cost: &str, p: i32, t: i32, k: Keywords, subtypes: &[&str]) -> CardDef {
    let mut d = CardDef::creature(name, cost, p, t, k);
    d.subtypes = subtypes.iter().map(|s| s.to_string()).collect();
    d
}

fn trigger(d: &mut CardDef, when: When, condition: Option<Condition>, effects: Vec<Effect>) {
    let mut ability = Ability::new(vec![], effects);
    ability.condition = condition;
    d.triggers.push(Trigger { when, ability });
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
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

fn cast_def(g: &mut Game, def: usize) -> ObjId {
    let c = g.add_card(0, def, Zone::Hand);
    act(g, Action::Cast(c));
    run(g, first);
    c
}

/// Passes to `step` of the active player's turn; no attacks or blocks.
fn drive(g: &mut Game, step: Step) {
    let mut guard = 0;
    while g.step != step || !matches!(g.pending, Pending::Priority(_)) || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 1000, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// Declares the attacks (creature, seat) and resolves what triggers.
fn attack(g: &mut Game, who: &[(ObjId, usize)]) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    for &(c, q) in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, first);
}

/// Passes until blockers are asked for; the blocks offered then (none if no block was possible,
/// so the defender was never asked).
fn blocks_offered(g: &mut Game) -> Vec<(ObjId, ObjId)> {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        let past = [
            Step::FirstStrikeDamage,
            Step::CombatDamage,
            Step::EndCombat,
            Step::Main2,
            Step::End,
        ];
        if past.contains(&g.step) {
            return vec![];
        }
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        act(g, Action::PassPriority);
    }
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Block { blocker, attacker } => Some((blocker, attacker)),
            _ => None,
        })
        .collect()
}

/// Seat `q`'s turn `turn`, at its first main phase with priority. Played through (cleanup
/// included), not `start_turn`.
fn turn_of(g: &mut Game, turn: u32, q: usize) {
    let mut guard = 0;
    while !((g.turn, g.active, g.step) == (turn, q, Step::Main1)
        && g.items.is_empty()
        && g.pending == Pending::Priority(q))
    {
        guard += 1;
        assert!(guard < 5000, "stuck at {:?}", g.pending);
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

const BLACK: u8 = 4;
const WHITE: u8 = 1;
const GREEN: u8 = 16;
const BLUE: u8 = 2;

/// A made-up creature of these colors (WUBRG bits).
fn colored(name: &str, p: i32, t: i32, colors: u8, subtypes: &[&str]) -> CardDef {
    let mut d = creature(name, "{1}", p, t, Keywords::NONE, subtypes);
    for c in 0..5 {
        d.colors[c] = colors & (1 << c) != 0;
    }
    d
}

/// A made-up enchantment with one static over `of`: +`p`/+`t` and `k`.
fn lord(g: &mut Game, of: &'static [Of], p: i32, t: i32, k: Keywords) -> usize {
    let mut d = CardDef::creature("Test Lord", "{1}", 0, 0, Keywords::NONE);
    d.types = Default::default();
    d.types.enchantment = true;
    d.statics.push(Static {
        scope: Scope::W5cScope(of),
        your_turn_only: false,
        condition: None,
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        power: p,
        toughness: t,
        keywords: k,
        set_colors: None,
        becomes_land: false,
    });
    made_up(g, d)
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn scope_ext(d: &mut CardDef) -> &mut W5cScopeExt {
    &mut d.lp_pb.w5c_scope
}

fn creature_token(g: &Game) -> usize {
    g.defs
        .iter()
        .position(|d| d.token && d.types.creature)
        .expect("a creature token")
}

// ---- the composable scope ----

/// "Black creatures get +1/+1." (Bad Moon): every player's black creatures, the source too if it's
/// one; four seats, the far seat's creature included.
#[test]
fn a_color_scope_reaches_every_players_creatures_of_that_color() {
    let mut g = game_n(4);
    let lord_def = {
        let mut d = colored("Test Black Lord", 2, 2, BLACK, &["Zombie"]);
        d.statics.push(Static {
            scope: Scope::W5cScope(&[Of {
                colors: BLACK,
                ..Of::CREATURES
            }]),
            your_turn_only: false,
            condition: None,
            subtype: None,
            lose_abilities: false,
            base_pt: None,
            protection: [false; 5],
            scale: None,
            power: 1,
            toughness: 1,
            keywords: Keywords::NONE,
            set_colors: None,
            becomes_land: false,
        });
        made_up(&mut g, d)
    };
    let black = made_up(&mut g, colored("Test Black", 2, 2, BLACK, &["Rat"]));
    let multi = made_up(&mut g, colored("Test Black Green", 2, 2, BLACK | GREEN, &["Rat"]));
    let white = made_up(&mut g, colored("Test White", 2, 2, WHITE, &["Cat"]));
    let l = put_def(&mut g, 0, lord_def);
    let far = put_def(&mut g, 2, black);
    let mine = put_def(&mut g, 0, multi);
    let w = put_def(&mut g, 2, white);
    assert_eq!(pt(&g, l), (3, 3), "the source is black");
    assert_eq!(pt(&g, far), (3, 3));
    assert_eq!(pt(&g, mine), (3, 3));
    assert_eq!(pt(&g, w), (2, 2));
}

/// "Other Zombie creatures get +1/+1." (anyone's, not the source), "other [color] creatures you
/// control" (the Lieges), and your opponents' only.
#[test]
fn other_and_whose_are_relative_to_the_source() {
    let mut g = game_n(4);
    let others = lord(
        &mut g,
        &[Of {
            subtypes: &["Zombie"],
            other: true,
            ..Of::CREATURES
        }],
        1,
        1,
        Keywords::NONE,
    );
    let zombie = made_up(&mut g, colored("Test Zombie", 2, 2, BLACK, &["Zombie"]));
    let src = put_def(&mut g, 0, others);
    let z0 = put_def(&mut g, 0, zombie);
    let z2 = put_def(&mut g, 2, zombie);
    assert_eq!(pt(&g, z0), (3, 3));
    assert_eq!(pt(&g, z2), (3, 3), "anyone's");
    assert_eq!(pt(&g, src), (0, 0), "a noncreature source isn't affected");

    // A creature lord: "other green creatures you control".
    let mut g = game_n(4);
    let mut liege = colored("Test Liege", 2, 2, GREEN, &["Horror"]);
    liege.statics.push(Static {
        scope: Scope::W5cScope(&[Of {
            colors: GREEN,
            other: true,
            ..Of::YOUR_CREATURES
        }]),
        your_turn_only: false,
        condition: None,
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        power: 1,
        toughness: 1,
        keywords: Keywords::NONE,
        set_colors: None,
        becomes_land: false,
    });
    let liege = made_up(&mut g, liege);
    let green = made_up(&mut g, colored("Test Green", 2, 2, GREEN, &["Elf"]));
    let l = put_def(&mut g, 0, liege);
    let mine = put_def(&mut g, 0, green);
    let theirs = put_def(&mut g, 2, green);
    assert_eq!(pt(&g, l), (2, 2), "not itself");
    assert_eq!(pt(&g, mine), (3, 3));
    assert_eq!(pt(&g, theirs), (2, 2), "not an opponent's");

    // Your opponents' creatures only.
    let mut g = game_n(4);
    let opp = lord(
        &mut g,
        &[Of {
            whose: W5cWhose::Opponents,
            ..Of::CREATURES
        }],
        -1,
        -1,
        Keywords::NONE,
    );
    let bear = made_up(&mut g, colored("Test Bear", 2, 2, GREEN, &["Bear"]));
    put_def(&mut g, 0, opp);
    let mine = put_def(&mut g, 0, bear);
    let far = put_def(&mut g, 2, bear);
    let near = put_def(&mut g, 1, bear);
    assert_eq!(pt(&g, mine), (2, 2));
    assert_eq!(pt(&g, far), (1, 1));
    assert_eq!(pt(&g, near), (1, 1));
}

/// "Skeletons you control and other Zombies you control get +1/+1" (Death Baron): a Zombie
/// Skeleton is pumped once; the Zombie source isn't, a Skeleton source would be.
#[test]
fn a_union_of_parts_counts_a_creature_once() {
    let mut g = game_n(2);
    let mut baron = colored("Test Baron", 2, 2, BLACK, &["Zombie", "Wizard"]);
    baron.statics.push(Static {
        scope: Scope::W5cScope(&[
            Of {
                subtypes: &["Skeleton"],
                ..Of::YOUR_CREATURES
            },
            Of {
                subtypes: &["Zombie"],
                other: true,
                ..Of::YOUR_CREATURES
            },
        ]),
        your_turn_only: false,
        condition: None,
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        power: 1,
        toughness: 1,
        keywords: Keywords::DEATHTOUCH,
        set_colors: None,
        becomes_land: false,
    });
    let baron = made_up(&mut g, baron);
    let both = made_up(
        &mut g,
        colored("Test Zombie Skeleton", 2, 2, BLACK, &["Zombie", "Skeleton"]),
    );
    let skel = made_up(&mut g, colored("Test Skeleton", 1, 1, BLACK, &["Skeleton"]));
    let b = put_def(&mut g, 0, baron);
    let zs = put_def(&mut g, 0, both);
    let s = put_def(&mut g, 0, skel);
    let theirs = put_def(&mut g, 1, both);
    assert_eq!(pt(&g, b), (2, 2), "not the source Zombie");
    assert!(!g.keywords(b).has(Keywords::DEATHTOUCH));
    assert_eq!(pt(&g, zs), (3, 3), "once, not twice");
    assert!(g.keywords(zs).has(Keywords::DEATHTOUCH));
    assert_eq!(pt(&g, s), (2, 2));
    assert_eq!(pt(&g, theirs), (2, 2));
}

/// A changeling creature has every creature type, so a subtype scope takes it.
#[test]
fn a_changeling_is_in_a_subtype_scope() {
    let mut g = game_n(2);
    let elves = lord(
        &mut g,
        &[Of {
            subtypes: &["Elf"],
            other: true,
            ..Of::CREATURES
        }],
        1,
        1,
        Keywords::NONE,
    );
    let mut shape = colored("Test Shapeshifter", 1, 1, GREEN, &["Shapeshifter"]);
    shape.changeling = true;
    let shape = made_up(&mut g, shape);
    put_def(&mut g, 0, elves);
    let c = put_def(&mut g, 1, shape);
    assert_eq!(pt(&g, c), (2, 2));
}

/// "(Other) nontoken creatures you control", "commander creatures you control", "commanders you
/// control" (any permanent), "other tapped legendary creatures you control", "attacking Vampires
/// you control".
#[test]
fn nontoken_commander_tapped_legendary_and_attacking_parts() {
    // Nontoken.
    let mut g = game_n(2);
    let nontoken = lord(
        &mut g,
        &[Of {
            nontoken: true,
            ..Of::YOUR_CREATURES
        }],
        1,
        1,
        Keywords::VIGILANCE,
    );
    put_def(&mut g, 0, nontoken);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let token_def = creature_token(&g);
    let tok = g.add_card(0, token_def, Zone::Battlefield);
    assert!(g.is_token(tok));
    let base = (g.def_of(tok).power, g.def_of(tok).toughness);
    assert_eq!(pt(&g, bear), (3, 3));
    assert!(g.keywords(bear).has(Keywords::VIGILANCE));
    assert_eq!(pt(&g, tok), base, "a token isn't");

    // Commander creatures you control; commanders you control (a noncreature one too).
    let mut g = game_n(2);
    let cmdr = lord(
        &mut g,
        &[Of {
            commander: true,
            ..Of::YOUR_CREATURES
        }],
        2,
        2,
        Keywords::NONE,
    );
    let hex = lord(
        &mut g,
        &[Of {
            permanents: true,
            commander: true,
            ..Of::YOUR_CREATURES
        }],
        0,
        0,
        Keywords::HEXPROOF,
    );
    put_def(&mut g, 0, cmdr);
    put_def(&mut g, 0, hex);
    let c = put(&mut g, 0, "Grizzly Bears");
    let not = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let rock = put(&mut g, 0, "Sol Ring");
    g.commanders[0] = Some(c);
    g.commanders[1] = Some(theirs);
    g.partners[0] = Some(rock);
    assert_eq!(pt(&g, c), (4, 4));
    assert!(g.keywords(c).has(Keywords::HEXPROOF));
    assert_eq!(pt(&g, not), (2, 2));
    assert_eq!(pt(&g, theirs), (2, 2), "an opponent's commander");
    assert!(
        g.keywords(rock).has(Keywords::HEXPROOF),
        "a noncreature commander"
    );

    // Other tapped legendary creatures you control.
    let mut g = game_n(2);
    let tl = lord(
        &mut g,
        &[Of {
            legendary: true,
            tapped: true,
            other: true,
            ..Of::YOUR_CREATURES
        }],
        0,
        0,
        Keywords::INDESTRUCTIBLE,
    );
    put_def(&mut g, 0, tl);
    let mut legend = colored("Test Legend", 2, 2, WHITE, &["Human"]);
    legend.types.legendary = true;
    let legend = made_up(&mut g, legend);
    let a = put_def(&mut g, 0, legend);
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert!(!g.keywords(a).has(Keywords::INDESTRUCTIBLE), "untapped");
    g.objects[a.0 as usize].tapped = true;
    g.objects[bear.0 as usize].tapped = true;
    assert!(g.keywords(a).has(Keywords::INDESTRUCTIBLE));
    assert!(!g.keywords(bear).has(Keywords::INDESTRUCTIBLE), "not legendary");

    // Attacking Vampires you control, only while attacking.
    let mut g = game_n(4);
    let att = lord(
        &mut g,
        &[Of {
            subtypes: &["Vampire"],
            attacking: true,
            ..Of::YOUR_CREATURES
        }],
        1,
        0,
        Keywords::LIFELINK,
    );
    put_def(&mut g, 0, att);
    let vamp = made_up(&mut g, colored("Test Vampire", 2, 2, BLACK, &["Vampire"]));
    let v = put_def(&mut g, 0, vamp);
    let home = put_def(&mut g, 0, vamp);
    assert_eq!(pt(&g, v), (2, 2));
    attack(&mut g, &[(v, 2)]);
    assert_eq!(pt(&g, v), (3, 2));
    assert!(g.keywords(v).has(Keywords::LIFELINK));
    assert_eq!(pt(&g, home), (2, 2), "not attacking");
}

/// "Lands you control have hexproof", "Artifacts and enchantments you control have shroud":
/// permanents of those card types, any of them.
#[test]
fn a_permanents_scope_takes_its_card_types() {
    let mut g = game_n(2);
    let lands = lord(
        &mut g,
        &[Of {
            permanents: true,
            land: true,
            ..Of::YOUR_CREATURES
        }],
        0,
        0,
        Keywords::HEXPROOF,
    );
    let ae = lord(
        &mut g,
        &[Of {
            permanents: true,
            artifact: true,
            enchantment: true,
            ..Of::YOUR_CREATURES
        }],
        0,
        0,
        Keywords::SHROUD,
    );
    let l = put_def(&mut g, 0, lands);
    put_def(&mut g, 0, ae);
    let forest = put(&mut g, 0, "Forest");
    let theirs = put(&mut g, 1, "Forest");
    let rock = put(&mut g, 0, "Sol Ring");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert!(g.keywords(forest).has(Keywords::HEXPROOF));
    assert!(!g.keywords(theirs).has(Keywords::HEXPROOF));
    assert!(g.keywords(rock).has(Keywords::SHROUD));
    assert!(g.keywords(l).has(Keywords::SHROUD), "an enchantment");
    assert!(!g.keywords(bear).has(Keywords::SHROUD) && !g.keywords(bear).has(Keywords::HEXPROOF));
}

// ---- mountainwalk ----

/// "Other Goblins get +1/+1 and have mountainwalk." (Goblin King): an attacker in the scope can't
/// be blocked while the defending player (the far seat, at four seats) controls a Mountain.
#[test]
fn landwalk_without_a_keyword_needs_the_defenders_land() {
    for mountain in [true, false] {
        let mut g = game_k(4, 0);
        let mut king = colored("Test King", 2, 2, 8, &["Goblin"]);
        scope_ext(&mut king).landwalk = Some((
            &[Of {
                subtypes: &["Goblin"],
                other: true,
                ..Of::CREATURES
            }],
            "Mountain",
        ));
        let king = made_up(&mut g, king);
        let goblin = made_up(&mut g, colored("Test Goblin", 1, 1, 8, &["Goblin"]));
        assert!(!g.w5csc.on);
        let k = put_def(&mut g, 0, king);
        assert!(g.w5csc.on);
        let gob = put_def(&mut g, 0, goblin);
        let blocker = put(&mut g, 2, "Grizzly Bears");
        put(&mut g, 1, "Mountain"); // a Mountain of another player doesn't count
        if mountain {
            put(&mut g, 2, "Mountain");
        }
        attack(&mut g, &[(gob, 2), (k, 2)]);
        let offered = blocks_offered(&mut g);
        assert_eq!(!offered.contains(&(blocker, gob)), mountain, "{offered:?}");
        assert!(
            offered.contains(&(blocker, k)),
            "the source isn't in its own scope"
        );
    }
}

// ---- can't be blocked by creatures with greater power ----

/// Ant-Man, Prehistoric Pet: a blocker with greater power can't block it; equal or less can.
#[test]
fn a_creature_not_blocked_by_greater_power() {
    let mut g = game_n(2);
    let mut ant = colored("Test Ant", 2, 2, BLUE, &["Rogue"]);
    scope_ext(&mut ant).not_blocked_by_greater_power = true;
    let ant = made_up(&mut g, ant);
    let three = made_up(&mut g, colored("Test Three", 3, 3, GREEN, &["Bear"]));
    let a = put_def(&mut g, 0, ant);
    let other = put_def(&mut g, 0, three);
    let big = put_def(&mut g, 1, three);
    let bear = put(&mut g, 1, "Grizzly Bears");
    attack(&mut g, &[(a, 1), (other, 1)]);
    let offered = blocks_offered(&mut g);
    assert!(!offered.contains(&(big, a)), "{offered:?}");
    assert!(offered.contains(&(bear, a)), "equal power");
    assert!(offered.contains(&(big, other)), "only the creature with the text");
}

/// "Creatures you control have skulk." (Behind the Scenes): the scope's creatures can't be
/// blocked by creatures with greater power.
#[test]
fn a_skulk_grant_over_a_scope() {
    let mut g = game_n(4);
    let mut scenes = CardDef::creature("Test Scenes", "{1}", 0, 0, Keywords::NONE);
    scenes.types = Default::default();
    scenes.types.enchantment = true;
    scope_ext(&mut scenes).skulk = Some(&[Of::YOUR_CREATURES]);
    let scenes = made_up(&mut g, scenes);
    put_def(&mut g, 0, scenes);
    let small = made_up(&mut g, colored("Test Small", 1, 1, BLACK, &["Rogue"]));
    let three = made_up(&mut g, colored("Test Three", 3, 3, GREEN, &["Bear"]));
    let a = put_def(&mut g, 0, small);
    let big = put_def(&mut g, 2, three);
    let one = put_def(&mut g, 2, small);
    attack(&mut g, &[(a, 2)]);
    let offered = blocks_offered(&mut g);
    assert!(!offered.contains(&(big, a)), "{offered:?}");
    assert!(offered.contains(&(one, a)));
}

// ---- flash for a kind of spell ----

fn can_cast(g: &Game, c: ObjId) -> bool {
    g.legal_actions().contains(&Action::Cast(c))
}

/// "You may cast artifact spells as though they had flash." (Shimmer Myr): at instant speed (the
/// beginning of combat), artifacts only, and only for the permanent's controller; "Any player may
/// cast Sliver spells ..." (Quick Sliver) for every player.
#[test]
fn a_flash_grant_for_a_kind_of_spell() {
    let mut g = game_n(4);
    let mut myr = CardDef::creature("Test Myr", "{3}", 2, 2, Keywords::NONE);
    myr.types.artifact = true;
    scope_ext(&mut myr).flash = Some(W5cFlashFor::Artifact);
    let myr = made_up(&mut g, myr);
    put_def(&mut g, 0, myr);
    let ring = g.add_card(0, cid("Sol Ring"), Zone::Hand);
    let bear = g.add_card(0, cid("Grizzly Bears"), Zone::Hand);
    drive(&mut g, Step::BeginCombat);
    assert!(can_cast(&g, ring));
    assert!(!can_cast(&g, bear));

    // Opponents' artifacts aren't, at their own instant-speed window.
    let mut g = game_n(4);
    let mut myr = CardDef::creature("Test Myr", "{3}", 2, 2, Keywords::NONE);
    myr.types.artifact = true;
    scope_ext(&mut myr).flash = Some(W5cFlashFor::Artifact);
    let myr = made_up(&mut g, myr);
    put_def(&mut g, 0, myr);
    let theirs = g.add_card(2, cid("Sol Ring"), Zone::Hand);
    turn_of(&mut g, 5, 2);
    drive(&mut g, Step::BeginCombat);
    assert!(!can_cast(&g, theirs), "not the grant's controller");

    // Any player: the far seat casts a Sliver at instant speed on its own turn.
    let mut g = game_n(4);
    let mut quick = colored("Test Quick", 1, 1, GREEN, &["Sliver"]);
    scope_ext(&mut quick).flash = Some(W5cFlashFor::Subtype("Sliver"));
    scope_ext(&mut quick).flash_any_player = true;
    let quick = made_up(&mut g, quick);
    let sliver = made_up(&mut g, colored("Test Sliver", 1, 1, GREEN, &["Sliver"]));
    put_def(&mut g, 0, quick);
    let s = g.add_card(2, sliver, Zone::Hand);
    let b = g.add_card(2, cid("Grizzly Bears"), Zone::Hand);
    turn_of(&mut g, 5, 2);
    drive(&mut g, Step::BeginCombat);
    assert!(can_cast(&g, s));
    assert!(!can_cast(&g, b));
}

/// Historic (artifact, legendary or Saga) and sorcery grants; a changeling card is every creature
/// type for a subtype grant.
#[test]
fn historic_sorcery_and_changeling_flash() {
    let mut g = game_n(2);
    let mut raff = colored("Test Raff", 3, 3, WHITE | BLUE, &["Wizard"]);
    scope_ext(&mut raff).flash = Some(W5cFlashFor::Historic);
    let raff = made_up(&mut g, raff);
    put_def(&mut g, 0, raff);
    let mut legend = colored("Test Legend", 2, 2, WHITE, &["Human"]);
    legend.types.legendary = true;
    let legend = made_up(&mut g, legend);
    let l = g.add_card(0, legend, Zone::Hand);
    let ring = g.add_card(0, cid("Sol Ring"), Zone::Hand);
    let bear = g.add_card(0, cid("Grizzly Bears"), Zone::Hand);
    drive(&mut g, Step::BeginCombat);
    assert!(can_cast(&g, l));
    assert!(can_cast(&g, ring));
    assert!(!can_cast(&g, bear));

    let mut g = game_n(2);
    let mut dragon = colored("Test Dragon", 4, 4, BLUE, &["Dragon"]);
    scope_ext(&mut dragon).flash = Some(W5cFlashFor::Sorcery);
    let dragon = made_up(&mut g, dragon);
    put_def(&mut g, 0, dragon);
    let sorcery = g.add_card(0, cid("Divination"), Zone::Hand);
    drive(&mut g, Step::BeginCombat);
    assert!(can_cast(&g, sorcery));

    let mut g = game_n(2);
    let mut chains = colored("Test Chains", 2, 1, BLUE, &["Spirit"]);
    scope_ext(&mut chains).flash = Some(W5cFlashFor::Subtype("Spirit"));
    let chains = made_up(&mut g, chains);
    put_def(&mut g, 0, chains);
    let mut shape = colored("Test Shapeshifter", 1, 1, BLUE, &["Shapeshifter"]);
    shape.changeling = true;
    let shape = made_up(&mut g, shape);
    let c = g.add_card(0, shape, Zone::Hand);
    drive(&mut g, Step::BeginCombat);
    assert!(can_cast(&g, c));
}

// ---- untap during each other player's untap step ----

/// Murkfiend Liege: "Untap all green and/or blue creatures you control during each other player's
/// untap step."
#[test]
fn untap_a_scope_during_other_players_untap_steps() {
    let mut g = game_n(4);
    let mut liege = colored("Test Liege", 4, 4, GREEN | BLUE, &["Horror"]);
    scope_ext(&mut liege).untap_on_others = Some(&[Of {
        colors: GREEN | BLUE,
        ..Of::YOUR_CREATURES
    }]);
    let liege = made_up(&mut g, liege);
    let green = made_up(&mut g, colored("Test Green", 2, 2, GREEN, &["Elf"]));
    let red = made_up(&mut g, colored("Test Red", 2, 2, 8, &["Goblin"]));
    let l = put_def(&mut g, 0, liege);
    let gr = put_def(&mut g, 0, green);
    let rd = put_def(&mut g, 0, red);
    let theirs = put_def(&mut g, 2, green);
    for x in [l, gr, rd] {
        g.objects[x.0 as usize].tapped = true;
    }
    turn_of(&mut g, 4, 1);
    assert!(!g.obj(l).tapped);
    assert!(!g.obj(gr).tapped);
    assert!(g.obj(rd).tapped, "not green or blue");
    g.objects[theirs.0 as usize].tapped = true;
    turn_of(&mut g, 5, 2);
    assert!(!g.obj(theirs).tapped, "its own untap step");
}

// ---- monstrosity N ----

fn monstrosity_def(g: &mut Game, n: u8, count: Option<&'static bolt_core::game::w3c_a::W3cACount>) -> usize {
    let mut d = colored("Test Monster", 2, 2, GREEN, &["Beast"]);
    d.activated.push(Activated {
        mana: ManaCost::parse("{1}").unwrap(),
        ability: Ability::new(
            vec![],
            vec![Effect::LaneW5cScope(W5cScopeEffect::Monstrosity { n, count })],
        ),
        ..Activated::default()
    });
    trigger(
        &mut d,
        When::LpHBecomesMonstrous,
        None,
        vec![Effect::GainLife { who: Who::You, n: 1 }],
    );
    d.statics.push(Static {
        scope: Scope::This,
        your_turn_only: false,
        condition: Some(StaticCondition::W5cScopeMonstrous),
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        power: 0,
        toughness: 0,
        keywords: Keywords::HEXPROOF,
        set_colors: None,
        becomes_land: false,
    });
    made_up(g, d)
}

/// "Monstrosity 3.": three +1/+1 counters and it becomes monstrous, once; its becomes-monstrous
/// trigger fires; "as long as this creature is monstrous" turns on.
#[test]
fn monstrosity_n_puts_n_counters_once() {
    let mut g = game_n(2);
    let def = monstrosity_def(&mut g, 3, None);
    let m = put_def(&mut g, 0, def);
    assert!(!g.keywords(m).has(Keywords::HEXPROOF));
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, first);
    assert_eq!(g.obj(m).counters, 3);
    assert_eq!(pt(&g, m), (5, 5));
    assert_eq!(g.players[0].life, 41, "the becomes-monstrous trigger");
    assert!(g.keywords(m).has(Keywords::HEXPROOF));
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, first);
    assert_eq!(g.obj(m).counters, 3, "already monstrous");
    assert_eq!(g.players[0].life, 41);
}

/// "Monstrosity X, where X is ...": the count as the ability resolves.
#[test]
fn monstrosity_by_a_count() {
    use bolt_core::game::w3c_a::{W3cAWhat, W3cAWho};
    let mut g = game_n(2);
    let count = &W3cACount::Permanents(
        W3cAWho::You,
        W3cAWhat {
            creature: true,
            ..W3cAWhat::ANY
        },
    );
    let def = monstrosity_def(&mut g, 0, Some(count));
    let m = put_def(&mut g, 0, def);
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, first);
    assert_eq!(g.obj(m).counters, 2, "two creatures you control");
}

// ---- destroy target creature if it's tapped ----

#[test]
fn destroy_target_creature_only_if_its_tapped() {
    for tapped in [true, false] {
        let mut g = game_n(4);
        let mut d = CardDef::creature("Test Liege", "{1}", 1, 1, Keywords::NONE);
        d.activated.push(Activated {
            mana: ManaCost::parse("{1}").unwrap(),
            ability: Ability::new(
                vec![bolt_core::Filter::CREATURE],
                vec![Effect::LaneW5cScope(W5cScopeEffect::DestroyTappedSlot(0))],
            ),
            ..Activated::default()
        });
        let def = made_up(&mut g, d);
        let src = put_def(&mut g, 0, def);
        let far = put(&mut g, 2, "Grizzly Bears");
        g.objects[far.0 as usize].tapped = tapped;
        act(&mut g, Action::Activate(src, 0));
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            if l.contains(&Action::Target(Target::Object(far))) {
                Action::Target(Target::Object(far))
            } else {
                l[0]
            }
        });
        assert_eq!(g.obj(far).zone == Zone::Battlefield, !tapped);
    }
}

/// Nothing turns on without a card that has the text.
#[test]
fn the_gate_is_off_without_the_lane() {
    let mut g = game_n(4);
    put(&mut g, 0, "Grizzly Bears");
    assert!(!g.w5csc.on);
}
