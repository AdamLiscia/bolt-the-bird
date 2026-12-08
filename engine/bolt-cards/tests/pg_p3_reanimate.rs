//! Part 3, family "Reanimation spells" (lane PB). Scripts in src/scripts/pg_p3_reanimate.rs.
#![allow(dead_code, unused_imports, clippy::needless_range_loop)]

// Parked: Writ of Return (cipher), Cauldron Dance, Unfinished Business (Auras/Equipment attached
// on return), Coiling Rebirth (gift, a 1/1 copy), Thwart the Grave (party), Prison Break (mayhem),
// Graveyard Shift (flash by graveyard mana values), Heroic Return (cost by a creature attacking
// you, Hero counters).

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
fn every_reanimation_spell_is_supported() {
    for &name in bolt_cards::scripts::PG_P3_REANIMATE_SCRIPTED {
        assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
    }
}

/// Seat 0 casts `spell` choosing the Serra Angel in its graveyard (the Grizzly Bears there and
/// seat 1's Angel aren't the choice); returns the Angel.
fn reanimate(g: &mut Game, spell: &str) -> ObjId {
    let angel = g.add_card(0, cid("Serra Angel"), Zone::Graveyard);
    g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
    let theirs = g.add_card(1, cid("Serra Angel"), Zone::Graveyard);
    let c = hand(g, 0, spell);
    act(g, Action::Cast(c));
    assert!(
        !g.legal_actions().contains(&Action::Target(obj(theirs))),
        "{spell}: your graveyard"
    );
    assert!(!g.legal_actions().contains(&Action::Target(player(0))));
    act(g, Action::Target(obj(angel)));
    settle(g);
    assert_eq!(g.obj(angel).zone, Zone::Battlefield, "{spell}");
    assert_eq!(g.obj(angel).controller, 0);
    angel
}

#[test]
fn plain_reanimation() {
    for spell in ["Rise Again", "Breath of Life", "Unburial Rites", "Late to Dinner"] {
        let mut g = game(2);
        let a = reanimate(&mut g, spell);
        assert_eq!(g.power(a), 4, "{spell}");
    }
}

#[test]
fn late_to_dinner_makes_food_and_unburial_rites_flashes_back() {
    let mut g = game(2);
    reanimate(&mut g, "Late to Dinner");
    assert_eq!(named(&g, 0, "Food"), 1);
    let mut g = game(2);
    reanimate(&mut g, "Unburial Rites");
    let rites = *g.players[0]
        .graveyard
        .iter()
        .find(|&&c| g.def_of(c).name == "Unburial Rites")
        .unwrap();
    assert!(g.legal_actions().contains(&Action::CastFlashback(rites)));
}

#[test]
fn reanimation_with_counters() {
    let mut g = game(2);
    let a = reanimate(&mut g, "Evil Reawakened");
    assert_eq!((g.power(a), g.toughness(a)), (6, 6));
    let mut g = game(2);
    let a = reanimate(&mut g, "Unbreakable Bond");
    assert!(g.keywords(a).has(Keywords::LIFELINK));
}

#[test]
fn persist_returns_nonlegendary_with_a_minus_counter() {
    let mut g = game(2);
    let legend = g.add_card(0, cid("Alesha, Who Laughs at Fate"), Zone::Graveyard);
    let angel = g.add_card(0, cid("Serra Angel"), Zone::Graveyard);
    let p = hand(&mut g, 0, "Persist");
    act(&mut g, Action::Cast(p));
    assert!(
        !g.legal_actions().contains(&Action::Target(obj(legend))),
        "nonlegendary"
    );
    act(&mut g, Action::Target(obj(angel)));
    settle(&mut g);
    assert_eq!(g.obj(angel).zone, Zone::Battlefield);
    assert_eq!((g.power(angel), g.toughness(angel)), (3, 3));
}

#[test]
fn defy_death_counters_only_for_an_angel() {
    let mut g = game(2);
    let a = reanimate(&mut g, "Defy Death");
    assert_eq!((g.power(a), g.toughness(a)), (6, 6));
    let mut g = game(2);
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
    let dd = hand(&mut g, 0, "Defy Death");
    play(&mut g, Action::Cast(dd), &[obj(bears)]);
    assert_eq!((g.obj(bears).zone, g.power(bears)), (Zone::Battlefield, 2));
}

#[test]
fn return_upon_the_tide_elf_warriors_for_an_elf() {
    let mut g = game(2);
    reanimate(&mut g, "Return Upon the Tide");
    assert_eq!(named(&g, 0, "Elf Warrior"), 0);
    let elf = g.add_card(0, cid("Elvish Archdruid"), Zone::Graveyard);
    let r = hand(&mut g, 0, "Return Upon the Tide");
    play(&mut g, Action::Cast(r), &[obj(elf)]);
    assert_eq!(g.obj(elf).zone, Zone::Battlefield);
    assert_eq!(named(&g, 0, "Elf Warrior"), 2);
    let f = hand(&mut g, 0, "Return Upon the Tide");
    assert!(g.legal_actions().contains(&Action::Activate(f, 0)), "foretell");
}
