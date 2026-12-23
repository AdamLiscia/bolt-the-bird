//! Push 4 core, lane oldbugs2: two older faults. Replacement effects that exist more than once each
//! apply once (CR 614.5, 616.1f): Bloodletter of Aclazotz, Alhammarret's Archive with Teferi's Ageless
//! Insight, Academy Manufactor; and Vorinclex, Voice of Hunger's trigger adds one mana, for each
//! Vorinclex. Crawlspace leaves its two places to creatures that attack if able (CR 508.1d).
//! Helpers copied from tests/w4_c_blockedby.rs.
#![allow(dead_code)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Game, ObjId, Pending, Step, Target, Zone};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with `k` of each basic land. Every priority stop is visible.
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
    g.multi_combat = n > 2;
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

/// A permanent for `p`, there since before this turn (no summoning sickness).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn tokens(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .count()
}

/// Resolves everything on the stack, answering targets and decisions with `f`.
fn run(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_))
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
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

fn turn_of(g: &mut Game, turn: u32, q: usize) {
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
    });
}

/// `p` deals 2 damage to `q` with Burst Lightning; the life `q` lost.
fn burn(g: &mut Game, p: usize, q: usize) -> i32 {
    let before = g.players[q].life;
    let c = hand(g, p, "Burst Lightning");
    act(g, Action::Cast(c));
    run(g, |_| Action::Target(Target::Player(q)));
    before - g.players[q].life
}

// ---------------------------------------------------------------- each replacement once

#[test]
fn each_bloodletter_doubles_the_loss() {
    for n in [2, 4] {
        for (k, lost) in [(0, 2), (1, 4), (2, 8), (3, 16)] {
            let mut g = game_with(n, 5);
            for _ in 0..k {
                put(&mut g, 0, "Bloodletter of Aclazotz");
            }
            assert_eq!(burn(&mut g, 0, n - 1), lost, "{k} Bloodletters, {n} seats");
        }
    }
}

#[test]
fn bloodletters_count_only_on_their_controllers_turn_and_for_opponents() {
    for n in [2, 4] {
        let mut g = game_with(n, 5);
        for _ in 0..2 {
            put(&mut g, 0, "Bloodletter of Aclazotz");
        }
        put(&mut g, n - 1, "Bloodletter of Aclazotz");
        assert_eq!(burn(&mut g, 0, 0), 2, "not an opponent");
        assert_eq!(burn(&mut g, 0, n - 1), 8, "the other one isn't seat 0's");
        turn_of(&mut g, 4, n - 1);
        assert_eq!(burn(&mut g, n - 1, 0), 4, "only the active player's one");
    }
}

#[test]
fn each_draw_doubler_doubles_the_draw() {
    for n in [2, 4] {
        for (names, drawn) in [
            (&["Alhammarret's Archive"][..], 2),
            (&["Alhammarret's Archive", "Teferi's Ageless Insight"][..], 4),
        ] {
            let mut g = game_with(n, 5);
            for name in names {
                put(&mut g, 0, name);
            }
            let c = hand(&mut g, 0, "Think Twice");
            let before = g.players[0].hand.len();
            act(&mut g, Action::Cast(c));
            run(&mut g, first);
            assert_eq!(
                g.players[0].hand.len(),
                before - 1 + drawn,
                "{names:?}, {n} seats"
            );
            // The draw step's first card isn't replaced.
            let before = g.players[0].hand.len();
            turn_of(&mut g, 3 + n as u32, 0);
            assert_eq!(g.players[0].hand.len(), before + 1);
        }
    }
}

#[test]
fn each_academy_manufactor_makes_three_of_each_token() {
    for n in [2, 4] {
        for (k, season, each) in [(1, false, 1), (2, false, 3), (3, false, 9), (2, true, 6)] {
            let mut g = game_with(n, 5);
            for _ in 0..k {
                put(&mut g, 0, "Academy Manufactor");
            }
            if season {
                put(&mut g, 0, "Doubling Season");
            }
            put(&mut g, 1, "Academy Manufactor"); // an opponent's: nothing
            let hound = put(&mut g, 0, "Floodhound");
            act(&mut g, Action::Activate(hound, 0));
            run(&mut g, first);
            let made = ["Clue", "Food", "Treasure"].map(|t| tokens(&g, 0, t));
            assert_eq!(made, [each; 3], "{k} Manufactors, Doubling Season: {season}");
        }
    }
}

#[test]
fn each_vorinclex_adds_one_mana_to_a_lands() {
    for n in [2, 4] {
        // (land, Vorinclexes, mana in all)
        for (land, k, mana) in [
            ("Forest", 0, 1),
            ("Forest", 1, 2),
            ("Forest", 2, 3),
            ("Ancient Tomb", 0, 2),
            ("Ancient Tomb", 1, 3),
            ("Sol Ring", 1, 2),
        ] {
            let mut g = game_with(n, 0);
            let x = put(&mut g, 0, land);
            for _ in 0..k {
                put(&mut g, 0, "Vorinclex, Voice of Hunger");
            }
            let made = g.mana_sources(0).iter().filter(|e| e.0 == x).count();
            assert_eq!(made, mana, "{land} with {k}");
        }
    }
}

/// CR 106.12a: a land is "tapped for mana" only when its ability makes mana. Serra's Sanctum makes {W} for
/// each enchantment you control, Gaea's Cradle {G} for each creature.
#[test]
fn a_land_that_makes_no_mana_gets_none_added() {
    let count = |g: &Game, x: ObjId| g.mana_sources(0).iter().filter(|e| e.0 == x).count();
    for n in [2, 4] {
        for adder in [
            "Vorinclex, Voice of Hunger",
            "Regal Behemoth",
            "Groundchuck & Dirtbag",
        ] {
            let mut g = game_with(n, 0);
            let land = put(&mut g, 0, "Serra's Sanctum");
            let forest = put(&mut g, 0, "Forest");
            let x = put(&mut g, 0, adder);
            g.monarch = Some((0, x)); // Regal Behemoth's condition
            assert_eq!((count(&g, land), count(&g, forest)), (0, 2), "{adder}");
            put(&mut g, n - 1, "Crawlspace");
            put(&mut g, n - 1, "Mirari's Wake");
            assert_eq!(count(&g, land), 0, "{adder}: another player's enchantment");
            put(&mut g, 0, "Propaganda");
            assert_eq!(count(&g, land), 2, "{adder}: one enchantment");
            put(&mut g, 0, "Propaganda");
            assert_eq!(count(&g, land), 3, "{adder}: one mana more, not twice as much");
        }
        for adder in ["Mirari's Wake", "Dictate of Karametra"] {
            let mut g = game_with(n, 0);
            let land = put(&mut g, 0, "Gaea's Cradle");
            put(&mut g, 0, adder);
            assert_eq!(count(&g, land), 0, "{adder}");
            put(&mut g, 0, "Grizzly Bears");
            assert_eq!(count(&g, land), 2, "{adder}: one creature");
        }
    }
}

/// A mana ability something else gave the land still works when its own makes nothing: it makes one mana,
/// so what adds mana to a land tapped for mana adds some (CR 106.12a, 305.6).
#[test]
fn a_land_whose_own_ability_makes_nothing_has_its_second_one() {
    const G: [bool; 5] = [false, false, false, false, true];
    const B: [bool; 5] = [false, false, true, false, false];
    let made = |g: &Game, x: ObjId| -> Vec<[bool; 5]> {
        g.mana_sources(0)
            .iter()
            .filter(|e| e.0 == x)
            .map(|e| e.1.colors)
            .collect()
    };
    for n in [2, 4] {
        for (land, giver, colors) in [
            ("Gaea's Cradle", "Yavimaya, Cradle of Growth", G),
            ("Gaea's Cradle", "Urborg, Tomb of Yawgmoth", B),
            ("Serra's Sanctum", "Urborg, Tomb of Yawgmoth", B),
            ("Serra's Sanctum", "Yavimaya, Cradle of Growth", G),
            ("Serra's Sanctum", "Chromatic Lantern", [true; 5]),
        ] {
            let mut g = game_with(n, 0);
            let x = put(&mut g, 0, land);
            assert!(made(&g, x).is_empty(), "{land}: nothing to count");
            put(&mut g, 0, giver);
            assert_eq!(made(&g, x), [colors], "{land} with {giver}, {n} seats");
            // By hand: one mana of that color.
            let mut t = g.clone();
            t.manual_mana[0] = true;
            let c = colors.iter().position(|&b| b).unwrap() as u8;
            act(&mut t, Action::TapForMana(x, c));
            assert_eq!(t.players[0].pool.len(), 1, "{land} with {giver}");
            if land == "Gaea's Cradle" {
                // Not Serra's Sanctum: these are enchantments.
                for adder in ["Mirari's Wake", "Dictate of Karametra"] {
                    let mut g = g.clone();
                    put(&mut g, 0, adder);
                    assert_eq!(made(&g, x), [colors; 2], "{giver} and {adder}: the same color");
                }
            }
        }
        // With creatures its own ability makes as much as before.
        let mut g = game_with(n, 0);
        let x = put(&mut g, 0, "Gaea's Cradle");
        put(&mut g, 0, "Yavimaya, Cradle of Growth");
        for k in 1..4 {
            put(&mut g, 0, "Grizzly Bears");
            assert_eq!(made(&g, x), vec![G; k], "{n} seats");
        }
    }
}

#[test]
fn a_vorinclex_without_abilities_adds_no_mana() {
    for n in [2, 4] {
        let mut g = game_with(n, 0);
        let land = put(&mut g, 0, "Ancient Tomb");
        let v = put(&mut g, 0, "Vorinclex, Voice of Hunger");
        let made = |g: &Game| g.mana_sources(0).iter().filter(|e| e.0 == land).count();
        assert_eq!(made(&g), 3);
        let aura = put(&mut g, n - 1, "Noggle the Mind");
        let zcc = g.obj(v).zcc;
        g.objects[aura.0 as usize].attached_to = Some((v, zcc));
        assert_eq!(made(&g), 2, "{n} seats");
    }
}

// ---------------------------------------------------------------- Crawlspace

fn at(g: &Game, c: ObjId, q: usize) -> Action {
    if g.multi_combat {
        Action::AttackPlayer(c, q)
    } else {
        Action::Attack(c)
    }
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn to_attacks(g: &mut Game) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
}

/// Two seats, seat 1 with Crawlspace; seat 0's Juggernauts (they attack if able) and Bears.
fn crawl(must: usize, may: usize) -> (Game, Vec<ObjId>, Vec<ObjId>) {
    let mut g = game_with(2, 0);
    put(&mut g, 1, "Crawlspace");
    let must = (0..must).map(|_| put(&mut g, 0, "Juggernaut")).collect();
    let may = (0..may).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    (g, must, may)
}

#[test]
fn crawlspaces_places_are_kept_for_creatures_that_must_attack() {
    let (mut g, must, may) = crawl(2, 1);
    to_attacks(&mut g);
    for (i, &c) in must.iter().enumerate() {
        assert!(!can(&g, Action::Attack(may[0])), "{i} attacking");
        assert!(g.apply(Action::Attack(may[0])).is_err(), "refused too");
        assert!(!can(&g, Action::FinishAttacks));
        act(&mut g, Action::Attack(c));
    }
    assert_eq!(g.legal_actions(), [Action::FinishAttacks]);
}

#[test]
fn crawlspace_leaves_a_free_place_to_any_creature() {
    let (mut g, must, may) = crawl(1, 2);
    to_attacks(&mut g);
    assert!(can(&g, Action::Attack(may[1])));
    act(&mut g, Action::Attack(may[0]));
    assert_eq!(g.legal_actions(), [Action::Attack(must[0])], "the last place");
    act(&mut g, Action::Attack(must[0]));
    assert_eq!(g.legal_actions(), [Action::FinishAttacks]);
    // The other way around: both places are open to the Bears' choice of one.
    let (mut g, must, may) = crawl(1, 2);
    to_attacks(&mut g);
    act(&mut g, Action::Attack(must[0]));
    assert!(can(&g, Action::Attack(may[0])) && can(&g, Action::Attack(may[1])));
    assert!(can(&g, Action::FinishAttacks));
}

#[test]
fn more_creatures_must_attack_than_crawlspace_lets() {
    let (mut g, must, may) = crawl(3, 1);
    to_attacks(&mut g);
    assert!(
        must.iter().all(|&c| can(&g, Action::Attack(c))),
        "any two of them"
    );
    act(&mut g, Action::Attack(must[2]));
    assert!(!can(&g, Action::Attack(may[0])));
    act(&mut g, Action::Attack(must[0]));
    assert_eq!(g.legal_actions(), [Action::FinishAttacks]);
}

/// CR 508.1d counts requirements: a goaded creature that also attacks each combat obeys more.
#[test]
fn the_creature_with_more_requirements_comes_first() {
    let (mut g, must, _) = crawl(3, 0);
    for &c in &must[..2] {
        let zcc = g.obj(c).zcc;
        g.goaded.push((c, zcc, u32::MAX, 1));
    }
    to_attacks(&mut g);
    assert!(!can(&g, Action::Attack(must[2])));
    assert!(can(&g, Action::Attack(must[0])) && can(&g, Action::Attack(must[1])));
}

/// No creature is required to attack where its controller would have to pay (CR 508.1d).
#[test]
fn a_tax_leaves_no_place_to_keep() {
    let (mut g, _, may) = crawl(2, 1);
    put(&mut g, 1, "Ghostly Prison");
    for _ in 0..6 {
        put(&mut g, 0, "Plains");
    }
    to_attacks(&mut g);
    assert!(can(&g, Action::Attack(may[0])));
    assert!(can(&g, Action::FinishAttacks));
}

/// Crawlspace doesn't count attacks on a planeswalker, so these creatures can attack there.
#[test]
fn a_planeswalker_can_take_the_creatures_that_must_attack() {
    let (mut g, _, may) = crawl(2, 1);
    let jace = put(&mut g, 1, "Jace Beleren");
    g.objects[jace.0 as usize].loyalty = 3;
    to_attacks(&mut g);
    assert!(can(&g, Action::Attack(may[0])));
}

#[test]
fn other_players_can_take_the_creatures_that_must_attack() {
    let mut g = game_with(4, 0);
    put(&mut g, 2, "Crawlspace");
    let must: Vec<ObjId> = (0..2).map(|_| put(&mut g, 0, "Juggernaut")).collect();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let second = put(&mut g, 0, "Grizzly Bears");
    to_attacks(&mut g);
    act(&mut g, Action::AttackPlayer(bear, 2));
    act(&mut g, Action::AttackPlayer(second, 2));
    assert!(!can(&g, Action::FinishAttacks));
    act(&mut g, Action::AttackPlayer(must[0], 1));
    act(&mut g, Action::AttackPlayer(must[1], 3));
    assert!(can(&g, Action::FinishAttacks));
}

/// Goaded by seats 1 and 3, a creature obeys the most by attacking seat 2, who has Crawlspace.
#[test]
fn four_seats_keep_crawlspaces_places_for_goaded_creatures() {
    for goaded in 1..=3 {
        let mut g = game_with(4, 0);
        put(&mut g, 2, "Crawlspace");
        let must: Vec<ObjId> = (0..goaded).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
        let free = [0; 2].map(|_| put(&mut g, 0, "Memnite"));
        for &c in &must {
            let zcc = g.obj(c).zcc;
            g.goaded.push((c, zcc, u32::MAX, 1));
            g.goaded.push((c, zcc, u32::MAX, 3));
        }
        to_attacks(&mut g);
        assert!(can(&g, at(&g, free[0], 1)), "seat 1 has no Crawlspace");
        assert_eq!(can(&g, at(&g, free[0], 2)), goaded == 1);
        if goaded == 1 {
            act(&mut g, Action::AttackPlayer(free[0], 2));
            assert!(!can(&g, at(&g, free[1], 2)), "the last place");
        }
        for &c in must.iter().take(2) {
            assert!(can(&g, at(&g, c, 2)));
            act(&mut g, Action::AttackPlayer(c, 2));
        }
        if goaded == 3 {
            // No place left at seat 2: it still has to attack someone.
            assert!(!can(&g, Action::FinishAttacks));
            act(&mut g, Action::AttackPlayer(must[2], 1));
        }
        assert!(can(&g, Action::FinishAttacks));
    }
}

/// Two players with Crawlspace: both have places, so together they take four.
#[test]
fn two_crawlspaces_share_the_creatures_that_must_attack() {
    let mut g = game_with(4, 0);
    for q in 1..4 {
        put(&mut g, q, "Crawlspace");
    }
    let must: Vec<ObjId> = (0..5).map(|_| put(&mut g, 0, "Juggernaut")).collect();
    let bears = [0; 2].map(|_| put(&mut g, 0, "Grizzly Bears"));
    to_attacks(&mut g);
    // Six places, five Juggernauts: one Bear may attack, anyone.
    assert!((1..4).all(|q| can(&g, Action::AttackPlayer(bears[0], q))));
    act(&mut g, Action::AttackPlayer(bears[0], 1));
    assert!((1..4).all(|q| !can(&g, Action::AttackPlayer(bears[1], q))));
    for (&c, q) in must.iter().zip([1, 2, 2, 3, 3]) {
        assert!(!can(&g, Action::FinishAttacks));
        act(&mut g, Action::AttackPlayer(c, q));
    }
    assert_eq!(g.legal_actions(), [Action::FinishAttacks]);
}

/// Two creatures goaded by seat 1, whose own Crawlspace is full: they can't attack there any more, so all of
/// what they must obey needs the two places at seat 2, and the last Juggernaut gets none.
#[test]
fn a_goaded_creature_has_no_way_out_at_a_full_crawlspace() {
    for n in [3, 4] {
        let mut g = game_with(n, 0);
        for q in 1..n {
            put(&mut g, q, "Crawlspace");
        }
        let goaded = [0; 2].map(|_| put(&mut g, 0, "Grizzly Bears"));
        for c in goaded {
            let zcc = g.obj(c).zcc;
            g.goaded.push((c, zcc, u32::MAX, 1));
        }
        let last = put(&mut g, 0, "Juggernaut");
        let others: Vec<usize> = (1..n).filter(|&q| q != 2).flat_map(|q| [q, q]).collect();
        let must: Vec<ObjId> = others.iter().map(|_| put(&mut g, 0, "Juggernaut")).collect();
        to_attacks(&mut g);
        if n == 4 {
            // Seat 3 would do as well for the goaded ones while it has a place.
            assert!(can(&g, Action::AttackPlayer(goaded[0], 3)));
        }
        for (&c, &q) in must.iter().zip(&others) {
            assert!(
                can(&g, Action::AttackPlayer(c, q)),
                "{n} seats: seat {q} has a place"
            );
            act(&mut g, Action::AttackPlayer(c, q));
        }
        assert!(
            (1..n).all(|q| !can(&g, Action::AttackPlayer(last, q))),
            "{n} seats: seat 2's places are the goaded creatures'"
        );
        for c in goaded {
            assert!(!can(&g, Action::AttackPlayer(c, 1)));
            act(&mut g, Action::AttackPlayer(c, 2));
        }
        assert_eq!(g.legal_actions(), [Action::FinishAttacks]);
    }
}
