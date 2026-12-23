//! Cards push 4, lane fill8: Hatchery Sliver, Firja's Retribution, Aragorn, King of Gondor, Defenders
//! of Humanity, Ace, Fearless Rebel (bolt-core game/w4c_fill8.rs). Helpers as in w4_c_ones1.rs.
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

/// A seat that isn't next to seat 0: the only opponent, or seat 2 of four.
fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// Seat `p` attacks seat `q` with `c` at its next declare attackers step.
fn attack(g: &mut Game, p: usize, q: usize, c: ObjId) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(p));
    let a = if g.multi_combat {
        Action::AttackPlayer(c, q)
    } else {
        Action::Attack(c)
    };
    act(g, a);
    act(g, Action::FinishAttacks);
}

/// Attaches `aura` to `to`.
fn attach(g: &mut Game, aura: ObjId, to: ObjId) {
    g.objects[aura.0 as usize].attached_to = Some((to, g.obj(to).zcc));
}

/// Seat 0 activates `id`'s ability `k`, aiming at `at` if it asks, and everything resolves.
fn activate(g: &mut Game, id: ObjId, k: usize, at: Option<ObjId>) {
    act(g, Action::Activate(id, k));
    run(g, pick(at.map(Target::Object).into_iter().collect()));
}

/// Everything until the next turn begins, "until end of turn" effects included.
fn end_turn(g: &mut Game) {
    let turn = g.turn;
    advance(g, |g| g.turn > turn);
}

/// The cards or creatures offered as `Pick`s now.
fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

/// Passes priority until a question comes up or the stack is empty.
fn to_question(g: &mut Game) {
    while matches!(g.pending, Pending::Priority(_)) && !(g.items.is_empty() && g.triggered.is_empty()) {
        act(g, Action::PassPriority);
    }
}

/// `advance`, but creatures that must attack do.
fn advance_forced(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 4000, "stuck at {:?}", g.pending);
        let l = g.legal_actions();
        let want = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => l[0],
        };
        let a = if l.contains(&want) { want } else { l[0] };
        act(g, a);
    }
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// Taps every land of `p` but `keep` of the ones named `name`.
fn keep_lands(g: &mut Game, p: usize, name: &str, keep: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    let mut left = keep;
    for x in lands {
        if left > 0 && g.def_of(x).name == name {
            left -= 1;
        } else {
            g.objects[x.0 as usize].tapped = true;
        }
    }
}

const CARDS: [&str; 5] = [
    "Hatchery Sliver",
    "Firja's Retribution",
    "Aragorn, King of Gondor",
    "Defenders of Humanity",
    "Ace, Fearless Rebel",
];

#[test]
fn every_card_is_scripted() {
    for name in CARDS {
        supported(name);
    }
}

/// Answers `Amount(k)` to a question about how often a cost is paid, after checking that it could be
/// paid up to `max` times.
fn times(g: &mut Game, k: u8, max: u8) {
    assert!(
        matches!(g.decision, Some(Decision::ChooseKickCount { max: m, .. }) if m == max),
        "{:?}",
        g.decision
    );
    let offered: Vec<Action> = (0..=max).map(Action::Amount).collect();
    assert_eq!(g.legal_actions(), offered);
    act(g, Action::Amount(k));
}

/// Passes priority until seat `q` has it.
fn pass_to(g: &mut Game, q: usize) {
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
    }
}

/// Seat `q` casts `name` (in hand from nowhere) at `at` with what's on the stack still there.
fn respond(g: &mut Game, q: usize, name: &str, at: ObjId) {
    let c = hand(g, q, name);
    pass_to(g, q);
    act(g, Action::Cast(c));
    act(g, Action::Target(obj(at)));
    assert_eq!(g.items.last().map(|i| i.source), Some(c));
}

/// Passes until the topmost thing on the stack has resolved (and changed how much is there).
fn resolve_top(g: &mut Game) {
    let n = g.items.len();
    while g.items.len() == n {
        act(g, Action::PassPriority);
    }
}

// ----------------------------------------------------------------- Hatchery Sliver

/// Its own replicate {1}{G}: paid twice, two copies that become tokens; not paid, no trigger.
#[test]
fn hatchery_sliver_replicates_itself() {
    for n in [2, 4] {
        for k in [0u8, 2] {
            let mut g = multi(n);
            let c = hand(&mut g, 0, "Hatchery Sliver");
            act(&mut g, Action::Cast(c));
            times(&mut g, k, 4); // five Forests: {1}{G} five times at the most
            assert_eq!(untapped_lands(&g, 0), 25 - 2 * (1 + k as usize), "{n} seats");
            assert_eq!(
                g.items.len(),
                1 + usize::from(k > 0),
                "CR 702.56a: only if it was paid"
            );
            if k > 0 {
                resolve_top(&mut g);
                assert_eq!(g.items.len(), 3, "the spell and two copies of it");
            }
            settle(&mut g);
            assert_eq!(named(&g, 0, "Hatchery Sliver").len(), 1 + k as usize);
            assert_eq!(tokens(&g, 0, "Hatchery Sliver").len(), k as usize);
            assert!(!g.is_token(c));
        }
    }
}

/// Each Sliver spell you cast has it too, for its own mana cost; other spells and other players' don't.
#[test]
fn hatchery_sliver_gives_your_sliver_spells_replicate() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        put(&mut g, 0, "Hatchery Sliver");
        let galerider = hand(&mut g, 0, "Galerider Sliver");
        act(&mut g, Action::Cast(galerider));
        times(&mut g, 3, 4); // {U}, from five Islands
        assert_eq!(untapped_lands(&g, 0), 21);
        settle(&mut g);
        assert_eq!(named(&g, 0, "Galerider Sliver").len(), 4);
        assert_eq!(tokens(&g, 0, "Galerider Sliver").len(), 3);
        // Not a Sliver.
        let elves = hand(&mut g, 0, "Llanowar Elves");
        act(&mut g, Action::Cast(elves));
        assert_eq!(g.pending, Pending::Priority(0), "nothing is asked");
        settle(&mut g);
        assert_eq!(named(&g, 0, "Llanowar Elves").len(), 1);
        // Another player's Sliver spell.
        let theirs = hand(&mut g, q, "Striking Sliver");
        let turn = if n == 2 { 4 } else { 5 };
        turn_of(&mut g, turn, q);
        act(&mut g, Action::Cast(theirs));
        assert_eq!(g.pending, Pending::Priority(q), "nothing is asked");
        settle(&mut g);
        assert_eq!(named(&g, q, "Striking Sliver").len(), 1);
    }
}

/// CR 702.56b: with another Hatchery Sliver it has replicate twice, each paid and triggering for
/// itself.
#[test]
fn two_replicate_abilities_are_paid_separately() {
    for n in [2, 4] {
        for (own, given) in [(1u8, 2u8), (0, 1), (2, 0)] {
            let mut g = multi(n);
            put(&mut g, 0, "Hatchery Sliver");
            let c = hand(&mut g, 0, "Hatchery Sliver");
            act(&mut g, Action::Cast(c));
            times(&mut g, own, 4);
            times(&mut g, given, 4 - own);
            let paid = usize::from(own > 0) + usize::from(given > 0);
            assert_eq!(g.items.len(), 1 + paid, "one trigger for each that was paid");
            settle(&mut g);
            assert_eq!(tokens(&g, 0, "Hatchery Sliver").len(), (own + given) as usize);
        }
    }
}

/// What it could be paid with is what's left: with no mana over, nothing is asked.
#[test]
fn replicate_is_not_asked_without_the_mana() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Hatchery Sliver");
        keep_lands(&mut g, 0, "Island", 1);
        let c = hand(&mut g, 0, "Galerider Sliver");
        act(&mut g, Action::Cast(c));
        assert_eq!(g.pending, Pending::Priority(0));
        settle(&mut g);
        assert_eq!(named(&g, 0, "Galerider Sliver").len(), 1);
    }
}

/// The copies are made even if the spell has been countered (it's copied as it was cast).
#[test]
fn replicate_copies_a_spell_that_was_countered() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let c = hand(&mut g, 0, "Hatchery Sliver");
        act(&mut g, Action::Cast(c));
        times(&mut g, 2, 4);
        respond(&mut g, q, "Counterspell", c);
        settle(&mut g);
        assert_eq!(zone(&g, c), Zone::Graveyard);
        assert_eq!(tokens(&g, 0, "Hatchery Sliver").len(), 2);
        assert_eq!(named(&g, 0, "Hatchery Sliver").len(), 2);
    }
}

/// An instant with changeling is a Sliver spell; each copy may have a new target.
#[test]
fn a_changeling_instant_is_replicated_with_new_targets() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        put(&mut g, 0, "Hatchery Sliver");
        let a = put(&mut g, q, "Grizzly Bears");
        let b = put(&mut g, 1, "Llanowar Elves");
        let swap = hand(&mut g, 0, "Crib Swap");
        act(&mut g, Action::Cast(swap));
        times(&mut g, 1, 4); // {2}{W}, from five Plains
        act(&mut g, Action::Target(obj(a)));
        assert_eq!(untapped_lands(&g, 0), 19);
        run(&mut g, pick(vec![obj(b)]));
        assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Exile, Zone::Exile));
        let shifters: usize = (0..n).map(|p| tokens(&g, p, "Shapeshifter").len()).sum();
        assert_eq!(shifters, 2);
    }
}

/// Cast without paying its mana cost, it still has replicate to pay for (CR 118.9d).
#[test]
fn a_free_sliver_spell_can_be_replicated() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Hatchery Sliver");
        put(&mut g, 0, "Omniscience");
        let c = hand(&mut g, 0, "Galerider Sliver");
        act(&mut g, Action::Cast(c));
        times(&mut g, 2, 5); // {U} each, from five Islands: the spell itself is free
        assert_eq!(untapped_lands(&g, 0), 23, "{n} seats");
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Galerider Sliver").len(), 2);
    }
}

// ----------------------------------------------------------------- Firja's Retribution

/// The abilities of `x` that can be activated now.
fn usable(g: &Game, x: ObjId) -> Vec<usize> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Activate(y, k) if y == x => Some(k),
            _ => None,
        })
        .collect()
}

#[test]
fn firjas_retribution_makes_an_angel_and_arms_your_angels() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let saga = hand(&mut g, 0, "Firja's Retribution");
        cast_with(&mut g, saga, first);
        // I
        let made = tokens(&g, 0, "Angel Warrior");
        let [angel] = made[..] else {
            panic!("one token: {made:?}")
        };
        assert_eq!((g.power(angel), g.toughness(angel)), (4, 4));
        let kw = g.keywords(angel);
        assert!(kw.has(Keywords::FLYING) && kw.has(Keywords::VIGILANCE));
        assert_eq!(g.colors_of(angel), [true, false, false, false, false]);
        assert!(g.has_subtype(angel, "Angel") && g.has_subtype(angel, "Warrior"));
        g.objects[angel.0 as usize].since_turn = 0;
        assert!(usable(&g, angel).is_empty(), "nothing before II");
        let small = put(&mut g, q, "Grizzly Bears");
        let equal = put(&mut g, q, "Serra Angel");
        let mine = put(&mut g, 0, "Grizzly Bears");
        // II, on your next turn
        turn_of(&mut g, 3 + n as u32, 0);
        settle(&mut g);
        let late = put(&mut g, 0, "Serra Angel");
        assert!(
            usable(&g, late).is_empty(),
            "it wasn't there as II resolved (CR 611.2c)"
        );
        assert!(usable(&g, mine).is_empty(), "not an Angel");
        let armed = usable(&g, angel);
        assert_eq!(armed.len(), 1, "{n} seats");
        act(&mut g, Action::Activate(angel, armed[0]));
        let at = object_targets(&g);
        assert!(
            at.contains(&small) && at.contains(&mine),
            "less than 4 power, anyone's"
        );
        assert!(!at.contains(&equal) && !at.contains(&angel) && !at.contains(&late));
        act(&mut g, Action::Target(obj(small)));
        settle(&mut g);
        assert_eq!(zone(&g, small), Zone::Graveyard);
        assert!(g.obj(angel).tapped);
        end_turn(&mut g);
        assert!(!g.keywords(angel).has(Keywords::DOUBLE_STRIKE));
        // III
        turn_of(&mut g, 3 + 2 * n as u32, 0);
        settle(&mut g);
        assert!(usable(&g, angel).is_empty(), "II lasted until end of turn");
        for x in [angel, late] {
            assert!(g.keywords(x).has(Keywords::DOUBLE_STRIKE));
        }
        for x in [equal, mine] {
            assert!(
                !g.keywords(x).has(Keywords::DOUBLE_STRIKE),
                "not an Angel of yours"
            );
        }
        assert_eq!(zone(&g, saga), Zone::Graveyard, "sacrificed after III");
        end_turn(&mut g);
        assert!(!g.keywords(angel).has(Keywords::DOUBLE_STRIKE));
    }
}

/// The powers are compared again as the ability resolves.
#[test]
fn firjas_angels_compare_the_powers_again() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let saga = hand(&mut g, 0, "Firja's Retribution");
        cast_with(&mut g, saga, first);
        let angel = tokens(&g, 0, "Angel Warrior")[0];
        let bears = put(&mut g, q, "Grizzly Bears");
        turn_of(&mut g, 3 + n as u32, 0);
        settle(&mut g);
        let k = usable(&g, angel)[0];
        act(&mut g, Action::Activate(angel, k));
        act(&mut g, Action::Target(obj(bears)));
        g.objects[bears.0 as usize].counters = 2; // 4/4 now
        settle(&mut g);
        assert_eq!(zone(&g, bears), Zone::Battlefield, "not less than 4 any more");
    }
}

/// The Angel gone in response: its power as it last was (CR 608.2h).
#[test]
fn firjas_angel_that_died_destroys_with_its_last_power() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let saga = hand(&mut g, 0, "Firja's Retribution");
        cast_with(&mut g, saga, first);
        let angel = tokens(&g, 0, "Angel Warrior")[0];
        let bears = put(&mut g, q, "Grizzly Bears");
        turn_of(&mut g, 3 + n as u32, 0);
        settle(&mut g);
        let k = usable(&g, angel)[0];
        act(&mut g, Action::Activate(angel, k));
        act(&mut g, Action::Target(obj(bears)));
        respond(&mut g, q, "Murder", angel);
        resolve_top(&mut g);
        assert!(tokens(&g, 0, "Angel Warrior").is_empty());
        assert_eq!(zone(&g, bears), Zone::Battlefield);
        settle(&mut g);
        assert_eq!(zone(&g, bears), Zone::Graveyard, "{n} seats");
    }
}

// ----------------------------------------------------------------- Aragorn, King of Gondor

/// The creatures seat `q` may block with, at the declare blockers step of this combat (none if the
/// step has nothing to ask).
fn blockers(g: &mut Game, q: usize) -> Vec<ObjId> {
    advance(g, |g| {
        let over = matches!(g.step, Step::CombatDamage | Step::EndCombat | Step::Main2);
        over || g.pending == Pending::DeclareBlockers(q)
    });
    let mut v: Vec<ObjId> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Block { blocker, .. } => Some(blocker),
            _ => None,
        })
        .collect();
    v.sort_unstable();
    v.dedup();
    v
}

#[test]
fn aragorn_makes_you_the_monarch() {
    for n in [2, 4] {
        let mut g = multi(n);
        let c = hand(&mut g, 0, "Aragorn, King of Gondor");
        cast_with(&mut g, c, first);
        assert_eq!(g.monarch.map(|m| m.0), Some(0));
        let kw = g.keywords(c);
        assert!(kw.has(Keywords::VIGILANCE) && kw.has(Keywords::LIFELINK));
        assert_eq!((g.power(c), g.toughness(c)), (4, 4));
    }
}

/// As the monarch: no creature can block, not even one that came after the ability resolved, and
/// only this turn.
#[test]
fn aragorn_as_the_monarch_stops_every_block() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let c = put(&mut g, 0, "Aragorn, King of Gondor");
        g.monarch = Some((0, c));
        let bears = put(&mut g, q, "Grizzly Bears");
        attack(&mut g, 0, q, c);
        assert!(g.legal_actions().contains(&Action::No), "up to one target");
        act(&mut g, Action::No);
        settle(&mut g);
        let late = put(&mut g, q, "Llanowar Elves");
        assert!(blockers(&mut g, q).is_empty(), "{n} seats");
        // The next turn is as usual, with Aragorn not attacking.
        end_turn(&mut g);
        turn_of(&mut g, 3 + n as u32, 0);
        g.monarch = None;
        let lions = put(&mut g, 0, "Savannah Lions");
        attack(&mut g, 0, q, lions);
        let mut both = vec![bears, late];
        both.sort_unstable();
        assert_eq!(blockers(&mut g, q), both);
    }
}

/// Another player (or nobody) is the monarch: only the target can't block.
#[test]
fn aragorn_otherwise_stops_only_the_target() {
    for n in [2, 4] {
        for monarch in [None, Some(1)] {
            let q = far(n);
            let mut g = multi(n);
            let c = put(&mut g, 0, "Aragorn, King of Gondor");
            g.monarch = monarch.map(|p| (p, c));
            let bears = put(&mut g, q, "Grizzly Bears");
            let elves = put(&mut g, q, "Llanowar Elves");
            attack(&mut g, 0, q, c);
            act(&mut g, Action::Target(obj(bears)));
            settle(&mut g);
            assert_eq!(blockers(&mut g, q), [elves], "{n} seats, {monarch:?}");
        }
    }
}

/// Who the monarch is counts as the ability resolves.
#[test]
fn aragorn_asks_who_the_monarch_is_on_resolution() {
    for n in [2, 4] {
        for (then, now) in [(0, 1), (1, 0)] {
            let q = far(n);
            let mut g = multi(n);
            let c = put(&mut g, 0, "Aragorn, King of Gondor");
            g.monarch = Some((then, c));
            let bears = put(&mut g, q, "Grizzly Bears");
            attack(&mut g, 0, q, c);
            act(&mut g, Action::No);
            assert_eq!(g.items.len(), 1);
            g.monarch = Some((now, c));
            settle(&mut g);
            let want = if now == 0 { vec![] } else { vec![bears] };
            assert_eq!(blockers(&mut g, q), want, "{n} seats, {then} then {now}");
        }
    }
}

/// Its only target illegal, the ability doesn't resolve at all (CR 608.2b): others can block.
#[test]
fn aragorns_ability_with_an_illegal_target_does_nothing() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let c = put(&mut g, 0, "Aragorn, King of Gondor");
        g.monarch = Some((0, c));
        let bears = put(&mut g, q, "Grizzly Bears");
        let elves = put(&mut g, q, "Llanowar Elves");
        attack(&mut g, 0, q, c);
        act(&mut g, Action::Target(obj(elves)));
        respond(&mut g, q, "Lightning Bolt", elves);
        settle(&mut g);
        assert_eq!(zone(&g, elves), Zone::Graveyard);
        assert_eq!(blockers(&mut g, q), [bears], "{n} seats");
    }
}

// ----------------------------------------------------------------- Defenders of Humanity

/// The X values its ability can be activated for now.
fn defenders_x(g: &Game, c: ObjId) -> Vec<u8> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::ActivateX { id, x, .. } if id == c => Some(x),
            _ => None,
        })
        .collect()
}

fn defenders_activate(g: &mut Game, c: ObjId, want: u8) {
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::ActivateX { id, x, .. } if *id == c && *x == want));
    act(g, a.expect("offered"));
}

#[test]
fn defenders_of_humanity_makes_x_warriors() {
    for n in [2, 4] {
        let mut g = multi(n);
        let c = hand(&mut g, 0, "Defenders of Humanity");
        act(&mut g, Action::CastX(c, 2));
        settle(&mut g);
        let made = tokens(&g, 0, "Astartes Warrior");
        assert_eq!(made.len(), 2);
        assert_eq!((g.power(made[0]), g.toughness(made[0])), (2, 2));
        assert!(g.keywords(made[0]).has(Keywords::VIGILANCE));
        assert_eq!(untapped_lands(&g, 0), 20);
        assert!(defenders_x(&g, c).is_empty(), "only if you control no creatures");
    }
}

/// Its ability: only during your turn with no creatures of yours; exiled as the cost.
#[test]
fn defenders_of_humanity_can_be_exiled_for_x_more() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let c = put(&mut g, 0, "Defenders of Humanity");
        put(&mut g, q, "Grizzly Bears"); // another player's creature doesn't matter
        assert!(defenders_x(&g, c).contains(&4));
        let turn = if n == 2 { 4 } else { 5 };
        turn_of(&mut g, turn, q);
        pass_to(&mut g, 0);
        assert!(defenders_x(&g, c).is_empty(), "only during your turn");
        turn_of(&mut g, 3 + n as u32, 0);
        defenders_activate(&mut g, c, 4);
        assert_eq!(zone(&g, c), Zone::Exile, "the cost");
        assert!(tokens(&g, 0, "Astartes Warrior").is_empty());
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Astartes Warrior").len(), 4);
    }
}

/// The ruling: activated in response to the first ability, each has its own X.
#[test]
fn defenders_of_humanity_exiled_in_response_keeps_both_xs() {
    for n in [2, 4] {
        let mut g = multi(n);
        let c = hand(&mut g, 0, "Defenders of Humanity");
        act(&mut g, Action::CastX(c, 2));
        while zone(&g, c) != Zone::Battlefield {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(g.items.len(), 1, "its enters ability");
        assert_eq!(g.pending, Pending::Priority(0));
        defenders_activate(&mut g, c, 3);
        assert_eq!(zone(&g, c), Zone::Exile);
        resolve_top(&mut g);
        assert_eq!(tokens(&g, 0, "Astartes Warrior").len(), 3);
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Astartes Warrior").len(), 5, "{n} seats");
    }
}

// ----------------------------------------------------------------- Ace, Fearless Rebel

/// Ace attacks seat `far(n)`, who has Grizzly Bears, with a Sol Ring to sacrifice: (Ace, the ring, the
/// Bears), asked about the sacrifice.
fn ace_attacks(g: &mut Game, n: usize) -> (ObjId, ObjId, ObjId) {
    let q = far(n);
    let ace = put(g, 0, "Ace, Fearless Rebel");
    let ring = put(g, 0, "Sol Ring");
    let bears = put(g, q, "Grizzly Bears");
    attack(g, 0, q, ace);
    to_question(g);
    assert_eq!(picks(g), [ring]);
    assert!(g.legal_actions().contains(&Action::No), "you may");
    (ace, ring, bears)
}

#[test]
fn ace_sacrifices_an_artifact_to_grow_and_fight() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let elves = put(&mut g, q, "Llanowar Elves");
        let others: Vec<ObjId> = (0..n)
            .filter(|&p| p != q)
            .map(|p| put(&mut g, p, "Savannah Lions"))
            .collect();
        let (ace, ring, bears) = ace_attacks(&mut g, n);
        act(&mut g, Action::Pick(ring));
        assert_eq!(zone(&g, ring), Zone::Graveyard);
        assert_eq!(g.obj(ace).counters, 0, "the rest is a trigger of its own");
        while !matches!(g.pending, Pending::ChooseTarget(_)) {
            act(&mut g, Action::PassPriority);
        }
        let at = object_targets(&g);
        assert!(at.contains(&bears) && at.contains(&elves));
        assert!(
            others.iter().all(|x| !at.contains(x)),
            "{n} seats: only the player Ace attacks"
        );
        act(&mut g, Action::Target(obj(elves)));
        settle(&mut g);
        assert_eq!(g.obj(ace).counters, 1);
        assert_eq!(zone(&g, elves), Zone::Graveyard);
        assert_eq!(g.obj(ace).damage, 1, "it fought");
        assert_eq!(zone(&g, bears), Zone::Battlefield);
    }
}

#[test]
fn ace_may_decline_or_choose_no_creature() {
    for n in [2, 4] {
        // No sacrifice: nothing.
        let mut g = multi(n);
        let (ace, ring, bears) = ace_attacks(&mut g, n);
        act(&mut g, Action::No);
        settle(&mut g);
        assert_eq!(zone(&g, ring), Zone::Battlefield);
        assert_eq!((g.obj(ace).counters, g.obj(bears).damage), (0, 0));
        // No target: just the counter.
        let mut g = multi(n);
        let (ace, ring, bears) = ace_attacks(&mut g, n);
        act(&mut g, Action::Pick(ring));
        while !matches!(g.pending, Pending::ChooseTarget(_)) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::No);
        settle(&mut g);
        assert_eq!((g.obj(ace).counters, g.obj(ace).damage), (1, 0));
        assert_eq!(g.obj(bears).damage, 0);
        // No artifact: nothing is asked.
        let mut g = multi(n);
        let ace = put(&mut g, 0, "Ace, Fearless Rebel");
        attack(&mut g, 0, far(n), ace);
        to_question(&mut g);
        assert!(g.items.is_empty() && picks(&g).is_empty());
        assert_eq!(g.obj(ace).counters, 0);
    }
}

/// The ruling: with its target illegal, no counter either.
#[test]
fn ace_gets_no_counter_if_the_target_is_gone() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let (ace, ring, bears) = ace_attacks(&mut g, n);
        act(&mut g, Action::Pick(ring));
        while !matches!(g.pending, Pending::ChooseTarget(_)) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::Target(obj(bears)));
        respond(&mut g, q, "Lightning Bolt", bears);
        settle(&mut g);
        assert_eq!(zone(&g, bears), Zone::Graveyard);
        assert_eq!(g.obj(ace).counters, 0, "{n} seats");
    }
}

/// Ace gone before the attack trigger resolves: the artifact may still be sacrificed, for nothing.
#[test]
fn ace_that_died_gets_no_counter_and_fights_nothing() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let ace = put(&mut g, 0, "Ace, Fearless Rebel");
        let ring = put(&mut g, 0, "Sol Ring");
        let bears = put(&mut g, q, "Grizzly Bears");
        let mut others = Vec::new();
        for p in (0..n).filter(|&p| p != q) {
            others.push(put(&mut g, p, "Savannah Lions"));
        }
        attack(&mut g, 0, q, ace);
        respond(&mut g, q, "Lightning Bolt", ace);
        resolve_top(&mut g);
        assert_eq!(zone(&g, ace), Zone::Graveyard);
        run(&mut g, |g| {
            let at = object_targets(g);
            assert!(
                others.iter().all(|x| !at.contains(x)),
                "still the player Ace attacked"
            );
            let l = g.legal_actions();
            let want = [Action::Pick(ring), Action::Target(obj(bears))];
            want.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
        });
        assert_eq!(zone(&g, ring), Zone::Graveyard);
        assert_eq!((g.obj(ace).counters, g.obj(bears).damage), (0, 0), "{n} seats");
    }
}

/// The defending player controls no creature: just the counter.
#[test]
fn ace_grows_without_a_creature_to_fight() {
    for n in [2, 4] {
        let mut g = multi(n);
        let ace = put(&mut g, 0, "Ace, Fearless Rebel");
        let ring = put(&mut g, 0, "Sol Ring");
        attack(&mut g, 0, far(n), ace);
        run(&mut g, |g| {
            assert!(object_targets(g).is_empty());
            let l = g.legal_actions();
            let want = [Action::Pick(ring), Action::No];
            want.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
        });
        assert_eq!((g.obj(ace).counters, g.obj(ace).damage), (1, 0), "{n} seats");
    }
}

/// The player Ace attacked has left the game: no other player is the defending player (CR 508.5). With two
/// players the game would be over.
#[test]
fn ace_fights_nobody_elses_creature_when_the_defending_player_has_left() {
    for q in [1, 2, 3] {
        let mut g = multi(4);
        let ace = put(&mut g, 0, "Ace, Fearless Rebel");
        let ring = put(&mut g, 0, "Sol Ring");
        let all: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
        attack(&mut g, 0, q, ace);
        assert_eq!(g.items.len(), 1, "the attack trigger");
        g.concede(q);
        assert!(g.has_left(q) && !g.is_over());
        run(&mut g, |g| {
            assert!(object_targets(g).is_empty(), "seat {q} has left");
            let l = g.legal_actions();
            let want = [Action::Pick(ring), Action::No];
            want.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
        });
        assert_eq!(zone(&g, ring), Zone::Graveyard);
        assert_eq!((g.obj(ace).counters, g.obj(ace).damage), (1, 0), "seat {q}");
        for p in (0..4).filter(|&p| p != q) {
            assert_eq!(g.obj(all[p]).damage, 0);
        }
    }
}

// ----------------------------------------------------------------- Games without these cards

/// The gate turned on by cards that stay in a library changes nothing: a turn with a Sliver and a
/// kicked spell cast, an attack and a block goes the same.
#[test]
fn games_without_these_cards_in_play_go_the_same() {
    for n in [2, 4] {
        let run_one = |gate: bool| {
            let q = far(n);
            let mut g = multi(n);
            if gate {
                for name in CARDS {
                    g.add_card(1, cid(name), Zone::Library);
                    let bottom = g.players[1].library.pop().expect("just added");
                    g.players[1].library.insert(0, bottom);
                }
            }
            assert_eq!(g.fill8.on, gate);
            let bears = put(&mut g, 0, "Grizzly Bears");
            let theirs = put(&mut g, q, "Llanowar Elves");
            let sliver = hand(&mut g, 0, "Galerider Sliver");
            let mut seen = Vec::new();
            act(&mut g, Action::Cast(sliver));
            assert_eq!(g.pending, Pending::Priority(0), "no replicate");
            settle(&mut g);
            seen.push(untapped_lands(&g, 0));
            attack(&mut g, 0, q, bears);
            assert_eq!(blockers(&mut g, q), [theirs]);
            act(
                &mut g,
                Action::Block {
                    blocker: theirs,
                    attacker: bears,
                },
            );
            act(&mut g, Action::FinishBlocks);
            end_turn(&mut g);
            seen.extend(life(&g).iter().map(|&l| l as usize));
            seen.push(g.permanents(0).count());
            seen.push(g.permanents(q).count());
            (seen, zone(&g, theirs), zone(&g, bears), zone(&g, sliver))
        };
        assert_eq!(run_one(false), run_one(true), "{n} seats");
    }
}
