//! Push 3 core, lane M: power-up abilities (bolt-core's game/w3c_m.rs) and their cards
//! (src/scripts/w3_c_m.rs). Helpers from lane S18's tests/w3_s18.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::w3c_m::discounts;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CommanderOptions, Decision, Game, Keywords, ManaCost, ObjId, Pending, Step, Target, Zone,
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

/// Passes to the declare attackers step, then attacks each `(creature, seat)`, stopping there.
fn declare(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance_to_attacks(g);
    for &(c, q) in attacks {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

fn advance_to_attacks(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

#[test]
fn every_lane_w3_c_m_card_is_supported() {
    for name in bolt_cards::scripts::W3_C_M_SCRIPTED {
        supported(name);
    }
}

fn counters(g: &Game, id: ObjId) -> i32 {
    g.objects[id.0 as usize].counters
}

fn t(id: ObjId) -> Vec<Target> {
    vec![Target::Object(id)]
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn has(g: &Game, id: ObjId, k: Keywords) -> bool {
    g.keywords(id).has(k)
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.def_of(x).types.land && g.obj(x).tapped)
        .count()
}

/// The number of `id`'s power-up ability.
fn power_up_of(g: &Game, id: ObjId) -> usize {
    g.def_of(id)
        .activated
        .iter()
        .position(|a| a.w3c_m_power_up)
        .expect("a power-up ability")
}

fn offers(g: &Game, id: ObjId) -> bool {
    can(g, Action::Activate(id, power_up_of(g, id)))
}

/// Activates `id`'s power-up ability, resolves it answering with `f`, and gives the lands it took.
fn power_up(g: &mut Game, id: ObjId, f: impl FnMut(&Game) -> Action) -> usize {
    let p = g.obj(id).controller;
    let before = tapped_lands(g, p);
    act(g, Action::Activate(id, power_up_of(g, id)));
    run(g, f);
    tapped_lands(g, p) - before
}

/// Casts `name` from `p`'s hand, so it entered this turn.
fn enter(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = hand(g, p, name);
    cast_with(g, c, first);
    assert_eq!(g.obj(c).zone, Zone::Battlefield, "{name}");
    c
}

/// What every power-up ability does: `full` mana, and `reduced` on the turn it entered, for `n` +1/+1
/// counters, once. Gives the game with the one that was already there.
fn both(name: &str, full: usize, reduced: usize, n: i32) -> (Game, ObjId) {
    let mut g = game_with(2, 8);
    let c = enter(&mut g, 0, name);
    assert!(offers(&g, c), "{name}");
    assert_eq!(power_up(&mut g, c, first), reduced, "{name} the turn it entered");
    assert_eq!(counters(&g, c), n, "{name}");
    assert!(!offers(&g, c), "{name}: only once");

    let mut g = game_n(2);
    let c = put(&mut g, 0, name);
    assert!(offers(&g, c), "{name}");
    assert_eq!(power_up(&mut g, c, first), full, "{name} later");
    assert_eq!(counters(&g, c), n, "{name}");
    assert!(!offers(&g, c), "{name}: only once");
    (g, c)
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

// ---- the ability itself ----

#[test]
fn a_used_mark_lasts_for_the_game_and_ends_with_the_object() {
    let mut g = game_n(2);
    let c = put(&mut g, 0, "Volcanic Villain");
    power_up(&mut g, c, first);
    // Saved, cloned and replayed games carry it.
    let saved = g.clone();
    assert!(!offers(&saved, c));
    turn_of(&mut g, 5, 0);
    assert!(!offers(&g, c), "not once each turn");
    // It leaves and returns: a new object, which entered this turn.
    let blink = hand(&mut g, 0, "Cloudshift");
    cast_with(&mut g, blink, pick(t(c)));
    assert_eq!((g.obj(c).zone, counters(&g, c)), (Zone::Battlefield, 0));
    assert!(offers(&g, c));
    assert_eq!(power_up(&mut g, c, first), 3, "{{5}}{{R}} less {{2}}{{R}}");
    assert!(!offers(&g, c));
}

#[test]
fn a_blinked_creature_gets_nothing_from_the_old_ones_ability() {
    let mut g = game_with(2, 8); // Plains pay generic mana first: enough for Cloudshift too
    let c = put(&mut g, 0, "Bold Biochemist");
    let blink = hand(&mut g, 0, "Cloudshift");
    let n = g.players[0].hand.len();
    act(&mut g, Action::Activate(c, 0));
    act(&mut g, Action::Cast(blink));
    run(&mut g, pick(t(c)));
    assert_eq!(counters(&g, c), 0, "it isn't the creature that powered up");
    assert_eq!(g.players[0].hand.len(), n - 1 + 2, "the cards are still drawn");
    assert!(offers(&g, c));
}

#[test]
fn a_token_copy_has_its_own_and_its_mana_cost() {
    let mut g = game_n(2);
    let c = put(&mut g, 0, "Volcanic Villain");
    power_up(&mut g, c, first);
    let rite = hand(&mut g, 0, "Rite of Replication");
    cast_with(&mut g, rite, pick(t(c)));
    let copy = tokens(&g, 0, "Volcanic Villain")[0];
    assert!(offers(&g, copy) && !offers(&g, c));
    assert_eq!(power_up(&mut g, copy, first), 3);
    assert_eq!((counters(&g, copy), counters(&g, c)), (2, 2));
}

#[test]
fn it_is_offered_only_when_affordable_and_the_discount_counts_colors() {
    // Six lands: Brave Brawler's {4}{W} with a Plains among them; without white mana, no.
    let mut g = game_with(2, 0);
    let old = put(&mut g, 0, "Brave Brawler");
    for _ in 0..5 {
        put(&mut g, 0, "Mountain");
    }
    assert!(!offers(&g, old), "no white mana");
    let plains = put(&mut g, 0, "Plains");
    assert!(offers(&g, old));
    // Entered this turn, {4}{W} less {1}{W} is {3}: no white mana needed.
    g.objects[plains.0 as usize].tapped = true;
    assert!(!offers(&g, old));
    g.objects[old.0 as usize].entered_turn = g.turn;
    assert!(offers(&g, old));
    assert_eq!(power_up(&mut g, old, first), 3);
}

#[test]
fn training_grounds_leaves_one_mana_and_then_the_discount_applies() {
    let mut g = game_n(2);
    put(&mut g, 0, "Training Grounds");
    let c = put(&mut g, 0, "Serpent Specialist");
    assert_eq!(power_up(&mut g, c, first), 2, "{{3}}{{G}} less {{2}}");
    let c = enter(&mut g, 0, "Serpent Specialist");
    assert_eq!(power_up(&mut g, c, first), 1, "and less {{G}}");
}

#[test]
fn at_instant_speed_on_another_players_turn_with_four_players() {
    let mut g = game_with(4, 8);
    let c = put(&mut g, 0, "Brave Brawler");
    turn_of(&mut g, 5, 2);
    act(&mut g, Action::PassPriority); // seat 2
    act(&mut g, Action::PassPriority); // seat 3
    assert_eq!(g.pending, Pending::Priority(0));
    assert_eq!(power_up(&mut g, c, first), 5);
    assert_eq!(counters(&g, c), 2);
    // Flash one in on that turn: it entered this turn, whoever's turn it is.
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    let marvel = enter(&mut g, 0, "Captain Marvel, Earth's Protector");
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    assert_eq!((g.turn, g.active), (5, 2));
    assert_eq!(power_up(&mut g, marvel, first), 2);
    // On the next turn it would have cost the full amount.
    let again = g.obj(marvel).entered_turn;
    turn_of(&mut g, 6, 3);
    assert_ne!(again, g.turn);
}

#[test]
fn no_other_card_has_any_of_this() {
    for code in ["CMD", "FDN", "TDM"] {
        let Some(s) = set(code) else { continue };
        for d in s.defs.iter() {
            if bolt_cards::scripts::W3_C_M_SCRIPTED.contains(&d.name.as_str()) {
                continue;
            }
            let faces = std::iter::once(d).chain(d.back.as_deref());
            for f in faces {
                assert_eq!(f.zones.w3c_m, bolt_core::W3cMExt::default(), "{}", f.name);
                let text = format!("{f:?}");
                assert!(
                    !text.contains("w3c_m_power_up: true") && !text.contains("LaneW3cM"),
                    "{}",
                    f.name
                );
            }
        }
    }
}

#[test]
fn an_exhaust_ability_and_a_plain_one_cost_what_they_did() {
    // Entered this turn, and with Hulk and Wonder Man there: neither touches another ability.
    let mut g = game_with(2, 10);
    put(&mut g, 0, "Hulk, Gamma Goliath");
    put(&mut g, 0, "Wonder Man, Hollywood Hero");
    let dragon = enter(&mut g, 0, "Shivan Dragon");
    for k in 1..=3 {
        let before = tapped_lands(&g, 0);
        act(&mut g, Action::Activate(dragon, 0));
        settle(&mut g);
        assert_eq!((tapped_lands(&g, 0) - before, g.power(dragon)), (1, 5 + k));
    }
    let monument = put(&mut g, 0, "Riverchurn Monument");
    let n = g
        .def_of(monument)
        .activated
        .iter()
        .position(|a| a.exhaust)
        .unwrap();
    let before = tapped_lands(&g, 0);
    act(&mut g, Action::Activate(monument, n));
    settle(&mut g);
    assert_eq!(tapped_lands(&g, 0) - before, 4);
    g.objects[monument.0 as usize].tapped = false;
    assert!(!can(&g, Action::Activate(monument, n)));
}

// ---- the cards ----

#[test]
fn aerial_doombot() {
    let (g, c) = both("Aerial Doombot", 6, 5, 3);
    assert!(pt(&g, c) == (4, 4) && has(&g, c, Keywords::FLYING));
}

#[test]
fn brave_brawler() {
    let (g, c) = both("Brave Brawler", 5, 3, 2);
    assert!(pt(&g, c) == (4, 3) && has(&g, c, Keywords::LIFELINK));
}

#[test]
fn serpent_specialist() {
    let (g, c) = both("Serpent Specialist", 4, 3, 2);
    assert!(pt(&g, c) == (3, 3) && has(&g, c, Keywords::DEATHTOUCH));
}

#[test]
fn volcanic_villain() {
    let (g, c) = both("Volcanic Villain", 6, 3, 2);
    assert!(pt(&g, c) == (5, 4) && has(&g, c, Keywords::HASTE));
}

#[test]
fn bold_biochemist() {
    both("Bold Biochemist", 6, 4, 1);
    let mut g = game2();
    let c = put(&mut g, 0, "Bold Biochemist");
    let n = g.players[0].hand.len();
    power_up(&mut g, c, first);
    assert_eq!((g.players[0].hand.len(), pt(&g, c)), (n + 2, (2, 4)));
}

#[test]
fn ninja_of_the_hand_at_four_seats() {
    both("Ninja of the Hand", 5, 2, 1);
    let mut g = game_n(4);
    let c = put(&mut g, 0, "Ninja of the Hand");
    for p in 0..4 {
        for _ in 0..2 {
            hand(&mut g, p, "Murder");
        }
    }
    let before: Vec<usize> = (0..4).map(|p| g.players[p].hand.len()).collect();
    let mut asked = Vec::new();
    power_up(&mut g, c, |g| {
        if let Pending::Decide(q) = g.pending {
            asked.push(q);
        }
        *g.legal_actions().last().unwrap()
    });
    let after: Vec<usize> = (0..4).map(|p| g.players[p].hand.len()).collect();
    assert_eq!(
        after,
        vec![before[0], before[1] - 1, before[2] - 1, before[3] - 1]
    );
    assert_eq!(asked, vec![1, 2, 3], "each chooses their own card");
    assert_eq!(counters(&g, c), 1);
}

#[test]
fn captain_marvel() {
    let (mut g, c) = both("Captain Marvel, Earth's Protector", 7, 2, 1);
    assert!(has(&g, c, Keywords::INDESTRUCTIBLE));
    turn_of(&mut g, 5, 0);
    assert!(
        has(&g, c, Keywords::INDESTRUCTIBLE),
        "a counter, not until end of turn"
    );
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(t(c)));
    assert_eq!((g.obj(c).zone, pt(&g, c)), (Zone::Battlefield, (6, 5)));
}

#[test]
fn hercules() {
    let (mut g, c) = both("Hercules, Prince of Power", 5, 2, 1);
    let gains = [Keywords::VIGILANCE, Keywords::INDESTRUCTIBLE, Keywords::HASTE];
    assert!(gains.iter().all(|&k| has(&g, c, k)));
    turn_of(&mut g, 4, 1);
    assert!(gains.iter().all(|&k| !has(&g, c, k)), "until end of turn");
    assert_eq!(pt(&g, c), (4, 4), "the counter stays");
}

#[test]
fn quicksilver() {
    let (mut g, c) = both("Quicksilver, Brash Blur", 5, 4, 1);
    assert!(has(&g, c, Keywords::HASTE) && has(&g, c, Keywords::DOUBLE_STRIKE));
    turn_of(&mut g, 5, 0);
    assert!(has(&g, c, Keywords::DOUBLE_STRIKE), "a counter");
}

/// "you may begin the game with him on the battlefield": asked, copy by copy, answered both ways.
#[test]
fn quicksilver_may_begin_the_game() {
    let q = cid("Quicksilver, Brash Blur");
    let plains = [cid("Plains"); 99];
    let blurs = [q; 99];
    for (seats, seat) in [(2, 0), (2, 1), (4, 2)] {
        let decks: Vec<&[usize]> = (0..seats)
            .map(|p| if p == seat { &blurs[..] } else { &plains[..] })
            .collect();
        let cmd = [cid("Bello, Bard of the Brambles")];
        let cmds: Vec<&[usize]> = vec![&cmd[..]; seats];
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [false; MAX_SEATS],
        };
        let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmds, options, 7, 0);
        g.auto_pass = false;
        let mut asked = 0;
        while g.turn == 0 {
            let a = match g.decision {
                Some(Decision::W3cMOpeningHand { card }) => {
                    assert_eq!((g.pending, g.obj(card).owner), (Pending::Decide(seat), seat));
                    assert_eq!(g.legal_actions(), vec![Action::Yes, Action::No]);
                    asked += 1;
                    // The second only: No is an answer too.
                    if asked == 2 {
                        Action::Yes
                    } else {
                        Action::No
                    }
                }
                _ => {
                    assert_eq!(asked, 0, "after the mulligans, before the first turn");
                    Action::Keep
                }
            };
            act(&mut g, a);
        }
        assert_eq!(asked, 7, "seat {seat} of {seats}");
        let there = named(&g, seat, "Quicksilver, Brash Blur");
        assert_eq!(there.len(), 1);
        assert_eq!((g.turn, g.active), (1, 0));
        assert_ne!(g.obj(there[0]).entered_turn, g.turn, "it didn't enter this turn");
    }
}

#[test]
fn abomination_at_four_seats() {
    both("Abomination, Terrifying Titan", 7, 3, 1);
    let mut g = game_n(4);
    let c = put(&mut g, 0, "Abomination, Terrifying Titan");
    let mine = put(&mut g, 0, "Runeclaw Bear");
    let near = put(&mut g, 1, "Runeclaw Bear");
    let far = put(&mut g, 2, "Shivan Dragon");
    act(&mut g, Action::Activate(c, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&near) && offered.contains(&far) && !offered.contains(&mine));
    assert!(can(&g, Action::No), "up to one");
    let mut other = g.clone();
    act(&mut g, Action::Target(Target::Object(far)));
    settle(&mut g);
    // The counter first: 5 damage each way, lethal to the Dragon and to the 5/5.
    assert_eq!(g.obj(far).zone, Zone::Graveyard);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(g.obj(near).zone, Zone::Battlefield);
    act(&mut other, Action::No);
    settle(&mut other);
    assert_eq!((pt(&other, c), other.obj(far).damage), ((5, 5), 0));
}

#[test]
fn she_hulk() {
    both("She-Hulk, Jade Defender", 6, 2, 1);
    let mut g = game2();
    let c = put(&mut g, 0, "She-Hulk, Jade Defender");
    let ring = put(&mut g, 1, "Sol Ring");
    act(&mut g, Action::Activate(c, 0));
    assert_eq!(object_targets(&g), vec![ring]);
    let mut other = g.clone();
    act(&mut g, Action::Target(Target::Object(ring)));
    settle(&mut g);
    assert_eq!((g.obj(ring).zone, pt(&g, c)), (Zone::Graveyard, (5, 5)));
    act(&mut other, Action::No);
    settle(&mut other);
    assert_eq!((other.obj(ring).zone, pt(&other, c)), (Zone::Battlefield, (5, 5)));
}

#[test]
fn unliving_legionnaire() {
    both("Unliving Legionnaire", 7, 3, 2);
    let mut g = game2();
    let c = put(&mut g, 0, "Unliving Legionnaire");
    let bear = graveyard(&mut g, 0, "Runeclaw Bear");
    let murder = graveyard(&mut g, 0, "Murder");
    let theirs = graveyard(&mut g, 1, "Runeclaw Bear");
    act(&mut g, Action::Activate(c, 0));
    assert_eq!(object_targets(&g), vec![bear]);
    assert!(can(&g, Action::No));
    act(&mut g, Action::Target(Target::Object(bear)));
    settle(&mut g);
    assert_eq!((g.obj(bear).zone, pt(&g, c)), (Zone::Hand, (5, 4)));
    assert!(g.obj(murder).zone == Zone::Graveyard && g.obj(theirs).zone == Zone::Graveyard);
}

#[test]
fn stature() {
    let xs = |g: &Game, c: ObjId| -> Vec<u8> {
        g.legal_actions()
            .into_iter()
            .filter_map(|a| match a {
                Action::ActivateX { id, x, .. } if id == c => Some(x),
                _ => None,
            })
            .collect()
    };
    let mut g = game_with(2, 1); // five lands, one of them an Island
    for _ in 0..2 {
        put(&mut g, 0, "Island");
    }
    let c = put(&mut g, 0, "Stature, Size Shifter");
    let bear = put(&mut g, 1, "Runeclaw Bear");
    assert_eq!(
        xs(&g, c),
        (0..=5).collect::<Vec<u8>>(),
        "{{X}}{{U}}{{U}} with seven lands"
    );
    // Entered this turn: {X}{U}.
    let mut new = g.clone();
    new.objects[c.0 as usize].entered_turn = new.turn;
    assert_eq!(xs(&new, c), (0..=6).collect::<Vec<u8>>());
    let block = Action::Block {
        blocker: bear,
        attacker: c,
    };
    // Power 1: she can't be blocked.
    let mut small = g.clone();
    declare(&mut small, &[(c, 1)]);
    advance(&mut small, |g| {
        matches!(g.pending, Pending::DeclareBlockers(_)) || g.step == Step::Main2
    });
    assert!(!can(&small, block));
    // X 3: 4/4, and she can be.
    let x3 = Action::ActivateX {
        id: c,
        n: 0,
        victim: None,
        x: 3,
    };
    act(&mut g, x3);
    settle(&mut g);
    assert_eq!((pt(&g, c), tapped_lands(&g, 0), xs(&g, c)), ((4, 4), 5, vec![]));
    declare(&mut g, &[(c, 1)]);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    assert!(can(&g, block));
}

#[test]
fn viv_vision() {
    let (mut g, c) = both("Viv Vision, Teen Synthezoid", 7, 4, 2);
    assert!(has(&g, c, Keywords::FLYING));
    let n = g.players[0].hand.len();
    declare(&mut g, &[(c, 1)]);
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), n + 1, "power 4");
    let mut g = game2();
    let c = put(&mut g, 0, "Viv Vision, Teen Synthezoid");
    let n = g.players[0].hand.len();
    declare(&mut g, &[(c, 1)]);
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), n, "power 2");
}

#[test]
fn human_torch_at_four_seats() {
    both("Human Torch, Johnny Storm", 7, 4, 3);
    let mut g = game_n(4);
    put(&mut g, 0, "Human Torch, Johnny Storm");
    let draw = hand(&mut g, 0, "Divination");
    let before = life(&g);
    cast_with(&mut g, draw, first);
    assert_eq!(life(&g), before, "no other Hero");
    put(&mut g, 0, "Brave Brawler");
    let draw = hand(&mut g, 0, "Divination");
    let mut offered = Vec::new();
    cast_with(&mut g, draw, |g| {
        offered = g.legal_actions();
        Action::Target(Target::Player(2))
    });
    assert_eq!(
        offered,
        [1, 2, 3].map(|q| Action::Target(Target::Player(q))).to_vec()
    );
    assert_eq!(
        life(&g),
        vec![before[0], before[1], before[2] - 2, before[3]],
        "once for each card"
    );
}

#[test]
fn hulk() {
    both("Hulk, Gamma Goliath", 8, 3, 5);
    let mut g = game_n(2);
    let hulk = put(&mut g, 0, "Hulk, Gamma Goliath");
    let c = put(&mut g, 0, "Volcanic Villain");
    assert_eq!(power_up(&mut g, c, first), 3, "{{5}}{{R}} less {{3}}");
    let d = enter(&mut g, 0, "Brave Brawler");
    assert_eq!(
        power_up(&mut g, d, first),
        0,
        "{{4}}{{W}} less {{3}} and {{1}}{{W}}"
    );
    assert_eq!(power_up(&mut g, hulk, first), 8, "other creatures");
    // An opponent's creature gets nothing from it.
    let theirs = put(&mut g, 1, "Volcanic Villain");
    act(&mut g, Action::PassPriority);
    assert_eq!(power_up(&mut g, theirs, first), 6);
}

#[test]
fn wonder_man() {
    let mut g = game_with(2, 8);
    let wonder = put(&mut g, 0, "Wonder Man, Hollywood Hero");
    let c = put(&mut g, 0, "Serpent Specialist");
    for (id, cost, n) in [(wonder, 7, 2), (c, 4, 2)] {
        for k in 1..=2 {
            assert!(offers(&g, id));
            assert_eq!(power_up(&mut g, id, first), cost);
            assert_eq!(counters(&g, id), n * k);
        }
        assert!(!offers(&g, id), "one additional time");
    }
    // Only for the permanents of his controller, and only while he's there.
    let d = put(&mut g, 0, "Serpent Specialist");
    power_up(&mut g, d, first);
    assert!(offers(&g, d));
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(t(wonder)));
    assert_eq!(g.obj(wonder).zone, Zone::Graveyard);
    assert!(!offers(&g, d));
    // Entered this turn, both activations are cheaper.
    let mut g = game_with(2, 8);
    let wonder = enter(&mut g, 0, "Wonder Man, Hollywood Hero");
    assert_eq!(power_up(&mut g, wonder, first), 2);
    assert_eq!(power_up(&mut g, wonder, first), 2);
    assert!(!offers(&g, wonder));
}

#[test]
fn kang_at_four_seats() {
    both("Kang the Conqueror", 8, 4, 1);
    let mut g = game_n(4);
    let kang = put(&mut g, 0, "Kang the Conqueror");
    let mine = put(&mut g, 0, "Serpent Specialist");
    let theirs = put(&mut g, 2, "Serpent Specialist");
    assert_eq!(power_up(&mut g, kang, first), 8);
    assert_eq!((pt(&g, kang), g.turn), ((5, 6), 3));
    assert!(offers(&g, mine), "during that turn, not this one");
    turn_of(&mut g, 4, 0); // his extra turn
    assert!(!offers(&g, mine));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(2));
    assert!(!offers(&g, theirs), "nobody's");
    turn_of(&mut g, 5, 1); // then the turn order goes on
    advance(&mut g, |g| g.pending == Pending::Priority(2));
    assert!(offers(&g, theirs));
    turn_of(&mut g, 8, 0);
    assert!(offers(&g, mine) && !offers(&g, kang));
}

/// With another extra turn taken first, only Kang's is without power-ups.
#[test]
fn kang_and_time_warp() {
    let mut g = game_with(2, 8);
    let kang = put(&mut g, 0, "Kang the Conqueror");
    let mine = put(&mut g, 0, "Serpent Specialist");
    power_up(&mut g, kang, first);
    let warp = hand(&mut g, 0, "Time Warp");
    cast_with(&mut g, warp, pick(vec![Target::Player(0)]));
    turn_of(&mut g, 4, 0); // Time Warp's: the latest one made is taken first
    assert!(offers(&g, mine));
    turn_of(&mut g, 5, 0); // Kang's
    assert!(!offers(&g, mine));
    turn_of(&mut g, 6, 1);
    turn_of(&mut g, 7, 0);
    assert!(offers(&g, mine));
}

#[test]
fn thanos_at_four_seats() {
    let mut g = game_n(4);
    let thanos = put(&mut g, 0, "Thanos, the Mad Titan");
    assert!(!offers(&g, thanos), "{{C}} needs colorless mana");
    put(&mut g, 0, "Wastes");
    let zero = put(&mut g, 1, "Ornithopter");
    let one = put(&mut g, 2, "Elvish Mystic");
    let two = put(&mut g, 3, "Runeclaw Bear");
    let three = put(&mut g, 0, "Volcanic Villain");
    let rock = put(&mut g, 2, "Sol Ring");
    act(&mut g, Action::Activate(thanos, 0));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(g.pending, Pending::Decide(0));
    assert_eq!(g.decision, Some(Decision::W3cMOddOrEven { source: thanos }));
    assert_eq!(g.legal_actions(), vec![Action::Mode(0), Action::Mode(1)]);
    assert_eq!(counters(&g, thanos), 2, "the counters first");
    for (m, dead, alive) in [(0, [one, three], [zero, two]), (1, [zero, two], [one, three])] {
        let mut g = g.clone();
        act(&mut g, Action::Mode(m));
        settle(&mut g);
        assert!(dead.iter().all(|&c| g.obj(c).zone == Zone::Graveyard), "mode {m}");
        assert!(
            alive.iter().all(|&c| g.obj(c).zone == Zone::Battlefield),
            "mode {m}"
        );
        assert_eq!((g.obj(thanos).zone, pt(&g, thanos)), (Zone::Battlefield, (6, 6)));
        assert_eq!(g.obj(rock).zone, Zone::Battlefield);
        assert!(!offers(&g, thanos));
    }
    // The turn he entered: {C}{U}{G}.
    let mut g = game_n(2);
    put(&mut g, 0, "Wastes");
    let thanos = enter(&mut g, 0, "Thanos, the Mad Titan");
    assert_eq!(power_up(&mut g, thanos, first), 3);
}

#[test]
fn loki() {
    both("Loki Laufeyson", 5, 3, 2);
    let mut g = game_with(2, 8);
    let loki = put(&mut g, 0, "Loki Laufeyson");
    let bear = put(&mut g, 1, "Runeclaw Bear");
    act(&mut g, Action::Activate(loki, 0));
    settle(&mut g);
    assert!(g.obj(loki).tapped);
    // Mana value 3 is more than his power: not copied, and he goes on waiting.
    let n = g.players[0].hand.len();
    let draw = hand(&mut g, 0, "Divination");
    cast_with(&mut g, draw, first);
    assert_eq!(g.players[0].hand.len(), n + 2);
    // An opponent's spell isn't yours.
    let theirs = hand(&mut g, 1, "Shock");
    act(&mut g, Action::PassPriority);
    let before = life(&g);
    cast_with(&mut g, theirs, pick(vec![Target::Player(0)]));
    assert_eq!(life(&g), vec![before[0] - 2, before[1]]);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    assert_eq!((g.turn, g.step), (3, Step::Main1));
    // Mana value 1: copied, with a new target.
    let shock = hand(&mut g, 0, "Shock");
    let before = life(&g);
    act(&mut g, Action::Cast(shock));
    act(&mut g, Action::Target(Target::Player(1)));
    run(&mut g, |g| {
        let l = g.legal_actions();
        let new = Action::Target(Target::Object(bear));
        if l.contains(&new) {
            new
        } else if l.contains(&Action::Yes) {
            Action::Yes
        } else {
            l[0]
        }
    });
    assert_eq!(life(&g), vec![before[0], before[1] - 2], "the spell");
    assert_eq!(g.obj(bear).zone, Zone::Graveyard, "the copy");
    // Once.
    let shock = hand(&mut g, 0, "Shock");
    let before = life(&g);
    cast_with(&mut g, shock, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![before[0], before[1] - 2]);
    // His power as the spell is cast: powered up, 4.
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Activate(loki, 0));
    settle(&mut g);
    power_up(&mut g, loki, first);
    let n = g.players[0].hand.len();
    let draw = hand(&mut g, 0, "Divination");
    cast_with(&mut g, draw, first);
    assert_eq!(g.players[0].hand.len(), n + 4);
    // "This turn."
    turn_of(&mut g, 7, 0);
    act(&mut g, Action::Activate(loki, 0));
    settle(&mut g);
    turn_of(&mut g, 9, 0);
    let n = g.players[0].hand.len();
    let draw = hand(&mut g, 0, "Divination");
    cast_with(&mut g, draw, first);
    assert_eq!(g.players[0].hand.len(), n + 2);
}

#[test]
fn nick_fury() {
    both("Nick Fury, Agent of S.H.I.E.L.D.", 5, 4, 2);
    let mut g = game2();
    let fury = put(&mut g, 0, "Nick Fury, Agent of S.H.I.E.L.D.");
    let deep = library(&mut g, 0, "Volcanic Villain");
    let hero = library(&mut g, 0, "Jennifer Walters // The Sensational She-Hulk");
    let equipment = library(&mut g, 0, "Lightning Greaves");
    let bear = library(&mut g, 0, "Runeclaw Bear");
    for _ in 0..4 {
        library(&mut g, 0, "Murder");
    }
    let size = g.players[0].library.len();
    act(&mut g, Action::Activate(fury, 0));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    let l = g.legal_actions();
    assert!(l.contains(&Action::Pick(hero)) && l.contains(&Action::Pick(equipment)));
    assert!(l.contains(&Action::No), "you may");
    assert!(!l.contains(&Action::Pick(bear)) && !l.contains(&Action::Pick(deep)));
    assert_eq!(counters(&g, fury), 2, "the counters first");
    // A double-faced card: transform it, or not.
    for (a, name) in [
        (Action::Yes, "The Sensational She-Hulk"),
        (Action::No, "Jennifer Walters"),
    ] {
        let mut g = g.clone();
        act(&mut g, Action::Pick(hero));
        assert_eq!(g.decision, Some(Decision::W3cMTransform { card: hero }));
        assert_eq!(g.pending, Pending::Decide(0));
        assert_eq!(g.legal_actions(), vec![Action::Yes, Action::No]);
        act(&mut g, a);
        settle(&mut g);
        assert_eq!(g.obj(hero).zone, Zone::Battlefield);
        assert!(g.def_of(hero).name.starts_with(name), "{}", g.def_of(hero).name);
        let lib = &g.players[0].library;
        assert_eq!((lib.len(), *lib.last().unwrap()), (size - 1, deep));
        assert!(lib[..6].contains(&bear) && lib[..6].contains(&equipment));
    }
    // An ordinary card: nothing to transform.
    let mut other = g.clone();
    act(&mut other, Action::Pick(equipment));
    assert!(!matches!(other.pending, Pending::Decide(_)));
    assert_eq!(other.obj(equipment).zone, Zone::Battlefield);
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(g.players[0].library.len(), size);
    assert!(g.obj(hero).zone == Zone::Library && g.obj(equipment).zone == Zone::Library);
}

#[test]
fn pet_avengers() {
    let (g, c) = both("Pet Avengers", 7, 3, 1);
    assert!(pt(&g, c) == (5, 5) && has(&g, c, Keywords::REACH));
    let heroes = tokens(&g, 0, "Hero");
    assert_eq!((heroes.len(), tokens(&g, 1, "Hero").len()), (1, 0));
    let hero = heroes[0];
    assert!(pt(&g, hero) == (3, 2) && has(&g, hero, Keywords::VIGILANCE));
    assert_eq!(g.colors_of(hero), [true, false, false, false, false]);
    // Blinked in response: the new creature gets no counter, and the token is still made.
    let mut g = game_with(2, 10);
    let c = put(&mut g, 0, "Pet Avengers");
    let blink = hand(&mut g, 0, "Cloudshift");
    act(&mut g, Action::Activate(c, 0));
    act(&mut g, Action::Cast(blink));
    run(&mut g, pick(t(c)));
    assert_eq!((counters(&g, c), tokens(&g, 0, "Hero").len()), (0, 1));
    assert!(offers(&g, c));
}

#[test]
fn white_tiger() {
    let (mut g, c) = both("White Tiger, Ava Ayala", 6, 4, 1);
    assert_eq!(pt(&g, c), (3, 3));
    let god = tokens(&g, 0, "The Tiger God")[0];
    assert_eq!((pt(&g, god), tokens(&g, 0, "The Tiger God").len()), ((4, 4), 1));
    assert!(g.def_of(god).types.legendary && g.colors_of(god) == [false, false, false, false, true]);
    // It can't be blocked by more than one creature.
    let bears = [put(&mut g, 1, "Runeclaw Bear"), put(&mut g, 1, "Runeclaw Bear")];
    turn_of(&mut g, 5, 0);
    declare(&mut g, &[(god, 1)]);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    let block = |blocker| Action::Block {
        blocker,
        attacker: god,
    };
    assert!(bears.iter().all(|&b| can(&g, block(b))), "either one");
    act(&mut g, block(bears[0]));
    assert!(!can(&g, block(bears[1])), "not both");
}

#[test]
fn ultron_drone() {
    let (g, c) = both("Ultron Drone", 6, 3, 2);
    assert_eq!(pt(&g, c), (4, 5));
    let robots = tokens(&g, 0, "Robot Villain");
    assert_eq!((robots.len(), tokens(&g, 1, "Robot Villain").len()), (1, 0));
    let robot = robots[0];
    assert_eq!((pt(&g, robot), g.colors_of(robot)), ((2, 2), [false; 5]));
    let types = g.types_of(robot);
    assert!(types.artifact && types.creature);
    assert!(g.has_subtype(robot, "Robot") && g.has_subtype(robot, "Villain"));
}

// ---- hybrid symbols and the discount ----

/// No power-up ability of this lane needs a pick for its own card's discount: every payment that any
/// pick for the hybrid symbols allows is one the engine's single price allows, whatever other effects
/// did to the generic part first (Hulk, Training Grounds, a tax, {X}).
#[test]
fn every_own_discount_has_one_price() {
    let mut hybrid = Vec::new();
    for name in bolt_cards::scripts::W3_C_M_SCRIPTED {
        let d = &set("CMD").unwrap().defs[cid(name)];
        let mut seen = 0;
        for a in d.activated.iter().filter(|a| a.w3c_m_power_up) {
            seen += 1;
            for generic in 0..=60 {
                let mut cost = a.mana.with_x(0);
                cost.generic = generic;
                let prices = discounts(&cost, &d.cost);
                assert_eq!(prices.len(), 1, "{name} at {generic}: {prices:?}");
            }
            if [a.mana, d.cost]
                .iter()
                .any(|c| c.hybrid != [0; 10] || c.twobrid != [0; 5])
            {
                hybrid.push(*name);
                // {5}{R/G}{R/G} less {3}{R/G}: {2} and a symbol the player pays as they like.
                assert_eq!(
                    discounts(&a.mana, &d.cost),
                    [ManaCost::parse("{2}{R/G}").unwrap()]
                );
            }
        }
        assert_eq!(seen, 1, "{name}");
    }
    assert_eq!(
        hybrid,
        ["Abomination, Terrifying Titan"],
        "no other has one at all"
    );
}

/// Seat 0 with `name` exiled with Hazel's Brewmaster, Ygra making every other creature a Food, and
/// `with` cast this turn: it has `name`'s power-up ability, whose number is given.
fn lent(name: &str, with: &str) -> (Game, ObjId, usize) {
    for n in [name, with, "Hazel's Brewmaster", "Ygra, Eater of All"] {
        supported(n);
    }
    let mut g = game_with(2, 10);
    let card = graveyard(&mut g, 0, name);
    let brew = hand(&mut g, 0, "Hazel's Brewmaster");
    cast_with(&mut g, brew, pick(t(card)));
    assert_eq!(g.obj(card).zone, Zone::Exile);
    put(&mut g, 0, "Ygra, Eater of All");
    let c = enter(&mut g, 0, with);
    let n = g
        .legal_actions()
        .into_iter()
        .find_map(|a| match a {
            Action::Activate(x, n) if x == c && g.activated_of(x, n).w3c_m_power_up => Some(n),
            _ => None,
        })
        .expect("the lent ability");
    (g, c, n)
}

#[test]
fn a_lent_ability_whose_prices_differ_asks_which() {
    // Human Torch's {6}{R} less Reigning Victor's {2/R}{2/W}{2/B}: {R}, or {2} of any color.
    let (g, c, n) = lent("Human Torch, Johnny Storm", "Reigning Victor");
    let price = |s: &str| ManaCost::parse(s).unwrap();
    let before = tapped_lands(&g, 0);
    for (k, paid) in [(0, 1), (1, 2)] {
        let mut g = g.clone();
        act(&mut g, Action::Activate(c, n));
        assert_eq!(g.pending, Pending::Decide(0));
        assert_eq!(
            g.decision,
            Some(Decision::W3cMDiscount {
                source: c,
                options: vec![price("{R}"), price("{2}")]
            })
        );
        assert_eq!(g.legal_actions(), vec![Action::Mode(0), Action::Mode(1)]);
        act(&mut g, Action::Mode(k));
        assert_eq!(g.items.len(), 1);
        settle(&mut g);
        assert_eq!((tapped_lands(&g, 0) - before, counters(&g, c)), (paid, 3));
        assert!(!can(&g, Action::Activate(c, n)), "once");
    }
    // Without red mana there's one way, and nothing to ask.
    let mut g = g.clone();
    for m in named(&g, 0, "Mountain") {
        g.objects[m.0 as usize].tapped = true;
    }
    let before = tapped_lands(&g, 0);
    act(&mut g, Action::Activate(c, n));
    assert!(g.decision.is_none() && g.items.len() == 1);
    settle(&mut g);
    assert_eq!((tapped_lands(&g, 0) - before, counters(&g, c)), (2, 3));
}

/// The same with a target: the price is picked after it.
#[test]
fn a_lent_ability_with_a_target_asks_after_the_target() {
    // {5}{R/G}{R/G} less Temur Tawnyback's {2/G}{2/U}{2/R}.
    let (mut g, c, n) = lent("Abomination, Terrifying Titan", "Temur Tawnyback");
    let bear = put(&mut g, 1, "Runeclaw Bear");
    let before = tapped_lands(&g, 0);
    act(&mut g, Action::Activate(c, n));
    act(&mut g, Action::Target(Target::Object(bear)));
    let Some(Decision::W3cMDiscount { options, .. }) = g.decision.clone() else {
        panic!("{:?}", g.decision)
    };
    assert_eq!(options.len(), 3);
    for s in ["{1}{R}", "{1}{G}", "{3}"] {
        assert!(options.contains(&ManaCost::parse(s).unwrap()), "{s}: {options:?}");
    }
    assert_eq!(options[2], ManaCost::parse("{3}").unwrap(), "cheapest first");
    act(&mut g, Action::Mode(2));
    settle(&mut g);
    assert_eq!((tapped_lands(&g, 0) - before, counters(&g, c)), (3, 1));
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
}
