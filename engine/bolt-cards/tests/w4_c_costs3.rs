//! Cards push 4, core lane costs3. Scripts in src/scripts/w4_c_costs3.rs. Helpers copied from
//! tests/w4_c_costs2.rs and tests/w4_c_actcost2.rs.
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
    if let Some(n) = g.def_of(id).loyalty {
        g.objects[id.0 as usize].loyalty = n;
    }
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

/// Passes until `done` (no blocks, and only the attacks it must make; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) if can(g, Action::FinishAttacks) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// Seat `q`'s next turn, at its first main phase with priority: every turn before it is played
/// through, cleanup steps included.
fn turn_of(g: &mut Game, q: usize) {
    let now = g.turn;
    advance(g, |g| {
        g.turn > now
            && (g.active, g.step) == (q, Step::Main1)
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

// ---- Helpers ----

/// The opponent of seat 0 a test looks at: the only one, or seat 2, who isn't next to seat 0.
fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

fn lands_untapped(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.def_of(x).types.land && !g.obj(x).tapped)
        .count()
}

/// Leaves `p` exactly these untapped lands (of the basics `game_n` gives them).
fn leave(g: &mut Game, p: usize, want: &[(&str, usize)]) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.def_of(x).types.land).collect();
    for &x in &lands {
        g.objects[x.0 as usize].tapped = true;
    }
    tap_rocks(g, p);
    for &(name, n) in want {
        let mut left = n;
        for &x in &lands {
            if left > 0 && g.def_of(x).name == name {
                g.objects[x.0 as usize].tapped = false;
                left -= 1;
            }
        }
        assert_eq!(left, 0, "{name}");
    }
}

/// Taps `p`'s nonland mana sources, which a count of lands doesn't see.
fn tap_rocks(g: &mut Game, p: usize) {
    let rocks: Vec<ObjId> = g
        .permanents(p)
        .filter(|&x| ["Llanowar Elves", "Sol Ring"].contains(&g.def_of(x).name.as_str()))
        .collect();
    for x in rocks {
        g.objects[x.0 as usize].tapped = true;
    }
}

fn untap(g: &mut Game, p: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.def_of(x).types.land).collect();
    for x in lands {
        g.objects[x.0 as usize].tapped = false;
    }
}

/// The mana it takes to cast `card` with `a` at `targets` (no more than those): what's tapped.
fn paid(g: &Game, p: usize, a: Action, targets: &[ObjId]) -> usize {
    let mut h = g.clone();
    tap_rocks(&mut h, p);
    let before = lands_untapped(&h, p);
    act(&mut h, a);
    for &t in targets {
        act(&mut h, Action::Target(obj(t)));
    }
    if matches!(h.pending, Pending::ChooseTarget(_)) && can(&h, Action::No) {
        act(&mut h, Action::No);
    }
    before - lands_untapped(&h, p)
}

/// `card`, untargeted, costs `p` exactly `n`: that's what's paid, `exact` lands are enough, and with
/// one land fewer (any one of them) it can't be cast.
fn costs(g: &Game, p: usize, card: ObjId, exact: &[(&str, usize)]) {
    let a = Action::Cast(card);
    let n: usize = exact.iter().map(|e| e.1).sum();
    assert_eq!(paid(g, p, a, &[]), n, "the mana paid");
    let mut h = g.clone();
    leave(&mut h, p, exact);
    assert!(can(&h, a), "castable with {exact:?}");
    for i in 0..exact.len() {
        if exact[i].1 == 0 {
            continue;
        }
        let mut less = exact.to_vec();
        less[i].1 -= 1;
        let mut h = g.clone();
        leave(&mut h, p, &less);
        assert!(!can(&h, a), "not castable with {less:?}");
    }
}

/// Passes until player `p` has priority.
fn until_priority(g: &mut Game, p: usize) {
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
    }
}

/// Attacks with `attackers`, each at the player given, from the active player's main phase.
fn attack(g: &mut Game, attackers: &[(ObjId, usize)]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    for &(c, q) in attackers {
        let a = if g.n_players() == 2 {
            Action::Attack(c)
        } else {
            Action::AttackPlayer(c, q)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

fn alive(g: &Game, id: ObjId) -> bool {
    g.obj(id).zone == Zone::Battlefield
}

/// Casts `card` with `a`, then these targets in this order (any more slots: none).
fn cast_at(g: &mut Game, a: Action, targets: &[Target]) {
    act(g, a);
    for &t in targets {
        act(g, Action::Target(t));
    }
    if matches!(g.pending, Pending::ChooseTarget(_)) && can(g, Action::No) {
        act(g, Action::No);
    }
}

/// Seat 0 draws a card and discards `card` with Merfolk Looter.
fn loot(g: &mut Game, looter: ObjId, card: ObjId) {
    g.objects[looter.0 as usize].tapped = false;
    act(g, Action::Activate(looter, 0));
    run(g, |g| {
        let l = g.legal_actions();
        *l.iter()
            .find(|a| matches!(a, Action::Pick(x) | Action::Discard(x) if *x == card))
            .unwrap_or(&l[0])
    });
    assert_eq!(zone(g, card), Zone::Graveyard, "discarded");
}

fn commander(g: &Game, p: usize) -> ObjId {
    g.commanders[p].expect("a commander")
}

/// `p` has only these cards in its library, the last on top.
fn library(g: &mut Game, p: usize, names: &[&str]) -> Vec<ObjId> {
    g.players[p].library.clear();
    names
        .iter()
        .map(|n| g.add_card(p, cid(n), Zone::Library))
        .collect()
}

/// The objects ability `n` of `id` may be activated with.
fn offered(g: &Game, id: ObjId, n: usize) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::ActivateWith(i, k, x) if (i, k) == (id, n) => Some(x),
            _ => None,
        })
        .collect()
}

/// The values of X ability `n` of `id` can be activated with.
fn xs(g: &Game, id: ObjId, n: usize) -> Vec<u8> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::ActivateX { id: i, n: k, x, .. } if (i, k) == (id, n) => Some(x),
            _ => None,
        })
        .collect()
}

/// The objects offered by the question being asked.
fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

fn sorted(mut v: Vec<ObjId>) -> Vec<ObjId> {
    v.sort_by_key(|x| x.0);
    v
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

#[test]
fn every_lane_w4_c_costs3_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_COSTS3_SCRIPTED {
        supported(name);
    }
}

// ---- Korozda Guildmage ----

#[test]
fn korozda_guildmage_pumps_and_counts_the_toughness_it_had() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        let mage = put(&mut g, 0, "Korozda Guildmage");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, q, "Serra Angel");
        let before = lands_untapped(&g, 0);
        act(&mut g, Action::Activate(mage, 0));
        assert!(object_targets(&g).contains(&theirs), "any creature");
        run(&mut g, pick(vec![obj(bear)]));
        assert_eq!(before - lands_untapped(&g, 0), 3);
        assert_eq!(pt(&g, bear), (3, 3));
        assert!(g.keywords(bear).has(Keywords::INTIMIDATE));
        assert!(!g.keywords(mage).has(Keywords::INTIMIDATE));
        // The second: only your creatures, itself included; the toughness as it last was (CR 608.2h).
        assert_eq!(sorted(offered(&g, mage, 1)), sorted(vec![mage, bear]));
        assert!(!can(&g, Action::Activate(mage, 1)));
        act(&mut g, Action::ActivateWith(mage, 1, bear));
        assert_eq!(zone(&g, bear), Zone::Graveyard, "a cost");
        assert!(tokens(&g, 0, "Saproling").is_empty());
        settle(&mut g);
        assert_eq!(before - lands_untapped(&g, 0), 7);
        let saprolings = tokens(&g, 0, "Saproling");
        assert_eq!(saprolings.len(), 3);
        assert!(saprolings.iter().all(|&x| pt(&g, x) == (1, 1)));
        assert!((1..n).all(|p| tokens(&g, p, "Saproling").is_empty()));
        // A token can't be sacrificed to it; it may sacrifice itself.
        assert_eq!(offered(&g, mage, 1), vec![mage]);
        act(&mut g, Action::ActivateWith(mage, 1, mage));
        settle(&mut g);
        assert_eq!(zone(&g, mage), Zone::Graveyard);
        assert_eq!(tokens(&g, 0, "Saproling").len(), 5);
    }
}

// ---- Taigam, Sidisi's Hand ----

#[test]
fn taigam_looks_at_three_in_your_upkeep_and_skips_your_draw() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Taigam, Sidisi's Hand");
        // From the bottom to the top.
        let lib = library(
            &mut g,
            0,
            &["Island", "Grizzly Bears", "Shivan Dragon", "Serra Angel"],
        );
        turn_of(&mut g, 1);
        assert_eq!(g.players[0].library.len(), 4, "not in another player's upkeep");
        advance(&mut g, |g| {
            (g.active, g.step) == (0, Step::Upkeep) && matches!(g.pending, Pending::Decide(_))
        });
        assert_eq!(sorted(picks(&g)), sorted(lib[1..].to_vec()));
        assert!(!can(&g, Action::No), "one of them has to go to the hand");
        act(&mut g, Action::Pick(lib[2]));
        advance(&mut g, |g| (g.active, g.step) == (0, Step::Main1));
        assert_eq!(zone(&g, lib[2]), Zone::Hand);
        assert_eq!(
            (zone(&g, lib[1]), zone(&g, lib[3])),
            (Zone::Graveyard, Zone::Graveyard)
        );
        assert_eq!(zone(&g, lib[0]), Zone::Library, "no draw step");
    }
}

#[test]
fn taigam_exiles_x_cards_for_minus_x() {
    for n in [2, 4] {
        for x in [0u8, 2, 4] {
            let mut g = multi(n);
            let q = far(n);
            let taigam = put(&mut g, 0, "Taigam, Sidisi's Hand");
            let angel = put(&mut g, q, "Serra Angel");
            graveyard(&mut g, q, "Shivan Dragon"); // not yours
            let names = ["Island", "Grizzly Bears", "Lightning Bolt", "Sol Ring"];
            let cards: Vec<ObjId> = names.iter().map(|c| graveyard(&mut g, 0, c)).collect();
            assert_eq!(xs(&g, taigam, 0), vec![0, 1, 2, 3, 4]);
            let before = lands_untapped(&g, 0);
            let victim = None;
            act(
                &mut g,
                Action::ActivateX {
                    id: taigam,
                    n: 0,
                    victim,
                    x,
                },
            );
            if x > 0 {
                assert_eq!(sorted(picks(&g)), cards);
            }
            let mut want = cards.iter().take(x as usize);
            run(&mut g, |g| match g.pending {
                Pending::ChooseTarget(_) => Action::Target(obj(angel)),
                _ => Action::Pick(*want.next().expect("no more than X cards")),
            });
            assert_eq!(before - lands_untapped(&g, 0), 1);
            assert!(g.obj(taigam).tapped);
            for (i, &c) in cards.iter().enumerate() {
                let to = if i < x as usize {
                    Zone::Exile
                } else {
                    Zone::Graveyard
                };
                assert_eq!(zone(&g, c), to, "X {x}, card {i}");
            }
            if x == 4 {
                assert_eq!(zone(&g, angel), Zone::Graveyard);
            } else {
                assert_eq!(pt(&g, angel), (4 - x as i32, 4 - x as i32));
                assert!(xs(&g, taigam, 0).is_empty(), "tapped");
            }
        }
    }
}

// ---- Fireball ----

#[test]
fn fireball_divides_x_evenly_rounded_down() {
    // (X, targets, damage to each). {1} more for each target beyond the first.
    for (x, k, each) in [(5u8, 1usize, 5), (5, 2, 2), (5, 3, 1), (2, 3, 0)] {
        let mut g = game_n(4);
        let card = hand(&mut g, 0, "Fireball");
        let targets: Vec<Target> = (1..=k).map(Target::Player).collect();
        let before = lands_untapped(&g, 0);
        cast_at(&mut g, Action::CastX(card, x), &targets);
        assert_eq!(before - lands_untapped(&g, 0), x as usize + 1 + (k - 1));
        settle(&mut g);
        for p in 0..4 {
            let hit = (1..=k).contains(&p);
            assert_eq!(
                g.players[p].life,
                40 - if hit { each } else { 0 },
                "X {x}, {k} targets, seat {p}"
            );
        }
    }
}

#[test]
fn fireball_divides_among_the_targets_still_legal() {
    let mut g = game_n(4);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let card = hand(&mut g, 0, "Fireball");
    cast_at(&mut g, Action::CastX(card, 5), &[Target::Player(2), obj(bear)]);
    until_priority(&mut g, 1);
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    cast_at(&mut g, Action::Cast(bolt), &[obj(bear)]);
    settle(&mut g);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(life(&g), [40, 40, 35, 40], "all five to the one left");
}

#[test]
fn fireball_offers_only_targets_that_can_be_paid_for() {
    let mut g = game_n(4);
    let card = hand(&mut g, 0, "Fireball");
    leave(&mut g, 0, &[("Mountain", 3)]);
    assert!(can(&g, Action::CastX(card, 2)) && !can(&g, Action::CastX(card, 3)));
    act(&mut g, Action::CastX(card, 1));
    assert!((0..4).all(|p| can(&g, Action::Target(Target::Player(p)))));
    act(&mut g, Action::Target(Target::Player(1)));
    assert!(
        !can(&g, Action::Target(Target::Player(1))),
        "not the same one twice"
    );
    act(&mut g, Action::Target(Target::Player(3)));
    // X = 1, {R} and one more: a third target would be a fourth mana.
    assert!((0..4).all(|p| !can(&g, Action::Target(Target::Player(p)))));
    settle(&mut g);
    assert_eq!(lands_untapped(&g, 0), 0);
    assert_eq!(life(&g), [40; 4], "1 between two is 0 each");
}
