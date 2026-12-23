//! Push 4 core, lane lastcopy: a trigger that copies "that creature" still does once it has left, with
//! its copiable values as it last existed (CR 608.2h, 707.2), also when the card is back as another
//! object (CR 400.7). Engine: bolt-core/src/game/w4c_lastcopy.rs. Helpers from
//! handoff/push4/test_helpers.rs.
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
    game_seeded(n, k, 7)
}

fn game_seeded(n: usize, k: usize, seed: u64) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, seed, 0);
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

fn at(id: ObjId) -> Target {
    Target::Object(id)
}

fn o(g: &Game, id: ObjId) -> &bolt_core::game::Object {
    g.obj(id)
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && o(g, x).tapped)
        .count()
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

/// Seat 0 kills `c`.
fn murder(g: &mut Game, c: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, pick(vec![at(c)]));
}

/// A planeswalker for `p` with this loyalty.
fn walker(g: &mut Game, p: usize, name: &str, loyalty: i32) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].loyalty = loyalty;
    id
}

/// Seat `p` activates ability `n` of `id` (any answers: the first legal one) and it resolves.
fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

/// Passes to the declare attackers step and attacks seat `q`; the attack triggers wait on the stack.
fn declare(g: &mut Game, attackers: &[ObjId], q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &x in attackers {
        let a = if g.multi_combat {
            Action::AttackPlayer(x, q)
        } else {
            Action::Attack(x)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// Passes to the declare blockers step and blocks `(blocker, attacker)`.
fn block(g: &mut Game, blocks: &[(ObjId, ObjId)]) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        guard += 1;
        assert!(guard < 100, "nobody blocks: {:?}", g.pending);
        act(g, Action::PassPriority);
    }
    for &(blocker, attacker) in blocks {
        act(g, Action::Block { blocker, attacker });
    }
    act(g, Action::FinishBlocks);
}

fn to_main2(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

/// Passes until seat `p` has priority.
fn priority_to(g: &mut Game, p: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(p) {
        guard += 1;
        assert!(guard < 50, "{:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// Puts a card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Picks the first of `want` that's offered, otherwise `No` (or the first legal answer).
fn take(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&c| Action::Pick(c))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| no_or_first(g))
    }
}

/// `e` is attached to `c`.
fn wear(g: &mut Game, e: ObjId, c: ObjId) {
    let zcc = o(g, c).zcc;
    g.objects[e.0 as usize].attached_to = Some((c, zcc));
}

/// Lands enough for a creature and an answer to it.
fn table(n: usize) -> Game {
    let mut g = game_with(n, 9);
    g.multi_combat = n > 2;
    g
}

/// Passes until `done`, answering targets with `f`.
fn until(g: &mut Game, done: impl Fn(&Game) -> bool, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 100, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Seat `p` casts `name`; it has entered with `more` +1/+1 counters, and what triggered on that waits
/// on the stack with seat 0 having priority.
fn enters(g: &mut Game, p: usize, name: &str, more: i32, f: impl FnMut(&Game) -> Action) -> ObjId {
    let c = hand(g, p, name);
    act(g, Action::Cast(c));
    let waits = |g: &Game| {
        zone(g, c) == Zone::Battlefield && !g.items.is_empty() && g.pending == Pending::Priority(0)
    };
    until(g, waits, f);
    g.objects[c.0 as usize].counters = more;
    c
}

/// Seat 0 casts `name` at `c` and everything resolves, "may" being answered yes.
fn respond(g: &mut Game, name: &str, c: ObjId) {
    let card = hand(g, 0, name);
    act(g, Action::Cast(card));
    let mut target = pick(vec![at(c)]);
    run(g, |g| {
        if g.legal_actions().contains(&Action::Yes) {
            Action::Yes
        } else {
            target(g)
        }
    });
}

fn cards(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// Every token `p` controls.
fn all_tokens(g: &Game, p: usize) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.is_token(x)).collect()
}

/// `Action::Pick(of)` when it's offered (what a creature enters as a copy of), otherwise yes.
fn copying(of: ObjId) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        if g.legal_actions().contains(&Action::Pick(of)) {
            Action::Pick(of)
        } else {
            yes_or_first(g)
        }
    }
}

/// `enters` for a card cast face down.
fn enters_face_down(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = hand(g, p, name);
    act(g, Action::CastAlternative(c));
    let waits = |g: &Game| {
        zone(g, c) == Zone::Battlefield && !g.items.is_empty() && g.pending == Pending::Priority(0)
    };
    until(g, waits, first);
    assert!(g.obj(c).face_down);
    c
}

/// `respond`, answering every "may" with `may`.
fn respond_may(g: &mut Game, name: &str, c: ObjId, may: Action) {
    let card = hand(g, 0, name);
    act(g, Action::Cast(card));
    let mut target = pick(vec![at(c)]);
    run(g, |g| {
        if g.legal_actions().contains(&may) {
            may
        } else {
            target(g)
        }
    });
}

fn sound(g: &Game) {
    assert_eq!(g.check_invariants(), Ok(()));
}

/// Seat 0 controls `card`; `name` enters under seat 0's control and `kill` destroys it before the
/// trigger resolves ("may" answered yes).
fn copied_after_death(n: usize, card: &str, name: &str, kill: &str) -> (Game, ObjId) {
    supported(card);
    supported(name);
    let mut g = table(n);
    let source = put(&mut g, 0, card);
    let c = enters(&mut g, 0, name, 0, first);
    respond(&mut g, kill, c);
    assert_eq!(zone(&g, c), Zone::Graveyard, "{card}: {name}");
    sound(&g);
    (g, source)
}

// ----- The nine -----

#[test]
fn miirym_copies_a_dragon_that_died_without_legendary() {
    for n in [2, 4] {
        let card = "Miirym, Sentinel Wyrm";
        let (g, _) = copied_after_death(n, card, "Kokusho, the Evening Star", "Murder");
        let t = tokens(&g, 0, "Kokusho, the Evening Star");
        assert_eq!(t.len(), 1, "{n} players");
        assert!(!g.types_of(t[0]).legendary);
        assert_eq!(pt(&g, t[0]), (5, 5));
        let (g, _) = copied_after_death(n, card, "Grizzly Bears", "Murder");
        assert!(all_tokens(&g, 0).is_empty(), "no Dragon");
    }
}

#[test]
fn miirym_copies_a_creature_that_was_a_dragon_by_maskwood_nexus() {
    for n in [2, 4] {
        let mut g = table(n);
        put(&mut g, 0, "Miirym, Sentinel Wyrm");
        put(&mut g, 0, "Maskwood Nexus");
        let c = enters(&mut g, 0, "Grizzly Bears", 0, first);
        respond(&mut g, "Murder", c);
        assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 1, "{n} players");
    }
}

#[test]
fn necroduality_copies_a_zombie_that_died() {
    for n in [2, 4] {
        let (g, _) = copied_after_death(n, "Necroduality", "Diregraf Ghoul", "Murder");
        assert_eq!(tokens(&g, 0, "Diregraf Ghoul").len(), 1, "{n} players");
        let (g, _) = copied_after_death(n, "Necroduality", "Grizzly Bears", "Murder");
        assert!(all_tokens(&g, 0).is_empty(), "no Zombie");
    }
}

#[test]
fn molten_echoes_copies_a_creature_of_the_chosen_type_that_died() {
    for n in [2, 4] {
        for (chosen, made) in [("Elf", 1), ("Goblin", 0)] {
            let mut g = table(n);
            let echoes = put(&mut g, 0, "Molten Echoes");
            g.objects[echoes.0 as usize].chosen_type = Some(chosen.to_string());
            let c = enters(&mut g, 0, "Llanowar Elves", 0, first);
            respond(&mut g, "Murder", c);
            let t = tokens(&g, 0, "Llanowar Elves");
            assert_eq!(t.len(), made, "{n} players: {chosen}");
            assert!(t.iter().all(|&x| g.keywords(x).has(Keywords::HASTE)));
            turn_of(&mut g, 4, 1);
            assert!(all_tokens(&g, 0).is_empty(), "exiled at the end step");
        }
    }
}

#[test]
fn flameshadow_conjuring_still_asks_and_copies_a_creature_that_died() {
    for n in [2, 4] {
        for (answer, made) in [(Action::Yes, 1), (Action::No, 0)] {
            let mut g = table(n);
            put(&mut g, 0, "Flameshadow Conjuring");
            let c = enters(&mut g, 0, "Grizzly Bears", 0, first);
            let before = tapped_lands(&g, 0);
            respond_may(&mut g, "Murder", c, answer);
            let t = tokens(&g, 0, "Grizzly Bears");
            assert_eq!(t.len(), made, "{n} players: {answer:?}");
            assert_eq!(
                tapped_lands(&g, 0),
                before + 3 + made,
                "Murder, and {{R}} if paid"
            );
            assert!(t.iter().all(|&x| g.keywords(x).has(Keywords::HASTE)));
            turn_of(&mut g, 4, 1);
            assert!(all_tokens(&g, 0).is_empty(), "exiled at the end step");
        }
    }
}

#[test]
fn mirror_march_flips_and_copies_the_same_for_a_creature_that_died() {
    for n in [2, 4] {
        let mut copies = 0;
        for seed in 0..12 {
            let mut lives = game_seeded(n, 9, seed);
            put(&mut lives, 0, "Mirror March");
            let c = enters(&mut lives, 0, "Grizzly Bears", 0, first);
            let mut dies = lives.clone();
            settle(&mut lives);
            respond(&mut dies, "Murder", c);
            let t = tokens(&dies, 0, "Grizzly Bears");
            // The same flips either way.
            assert_eq!(t.len(), tokens(&lives, 0, "Grizzly Bears").len(), "seed {seed}");
            assert!(t.iter().all(|&x| dies.keywords(x).has(Keywords::HASTE)));
            sound(&dies);
            copies += t.len();
        }
        assert!(copies > 0, "{n} players: no flip won in twelve games");
    }
}

#[test]
fn riku_still_asks_and_copies_a_creature_that_died() {
    for n in [2, 4] {
        for (answer, made) in [(Action::Yes, 1), (Action::No, 0)] {
            let mut g = table(n);
            put(&mut g, 0, "Riku of Two Reflections");
            let c = enters(&mut g, 0, "Grizzly Bears", 3, first);
            // Riku's other ability triggers on Murder too: "no" to that one, whichever is asked.
            let card = hand(&mut g, 0, "Murder");
            act(&mut g, Action::Cast(card));
            until(
                &mut g,
                |g| zone(g, c) == Zone::Graveyard,
                |g| {
                    let l = g.legal_actions();
                    if l.contains(&Action::No) {
                        Action::No
                    } else {
                        pick(vec![at(c)])(g)
                    }
                },
            );
            run(&mut g, |g| {
                if g.legal_actions().contains(&answer) {
                    answer
                } else {
                    first(g)
                }
            });
            let t = tokens(&g, 0, "Grizzly Bears");
            assert_eq!(t.len(), made, "{n} players: {answer:?}");
            assert!(t.iter().all(|&x| pt(&g, x) == (2, 2)), "counters aren't copied");
        }
    }
}

#[test]
fn ondu_spiritdancer_copies_an_enchantment_that_left_once_each_turn() {
    for n in [2, 4] {
        let (mut g, _) = copied_after_death(n, "Ondu Spiritdancer", "Propaganda", "Disenchant");
        assert_eq!(tokens(&g, 0, "Propaganda").len(), 1, "{n} players");
        let c = enters(&mut g, 0, "Necroduality", 0, no_or_first);
        respond(&mut g, "Disenchant", c);
        assert!(tokens(&g, 0, "Necroduality").is_empty(), "only once each turn");
        // Declined, it makes none.
        let mut g = table(n);
        put(&mut g, 0, "Ondu Spiritdancer");
        let c = enters(&mut g, 0, "Propaganda", 0, first);
        respond_may(&mut g, "Disenchant", c, Action::No);
        assert!(all_tokens(&g, 0).is_empty());
    }
}

#[test]
fn inalla_copies_a_wizard_that_died() {
    for n in [2, 4] {
        let wizard = "Baral, Chief of Compliance";
        let (mut g, _) = copied_after_death(n, "Inalla, Archmage Ritualist", wizard, "Murder");
        let t = tokens(&g, 0, wizard);
        assert_eq!(t.len(), 1, "{n} players");
        assert!(g.keywords(t[0]).has(Keywords::HASTE) && g.types_of(t[0]).legendary);
        turn_of(&mut g, 4, 1);
        assert!(all_tokens(&g, 0).is_empty(), "exiled at the end step");
    }
}

#[test]
fn faerie_artisans_copy_an_opponents_creature_that_died() {
    for n in [2, 4] {
        let mut g = table(n);
        put(&mut g, 0, "Faerie Artisans");
        turn_of(&mut g, 4, 1);
        let c = enters(&mut g, 1, "Grizzly Bears", 0, first);
        respond(&mut g, "Murder", c);
        let t = tokens(&g, 0, "Grizzly Bears");
        assert_eq!(t.len(), 1, "{n} players");
        assert!(g.types_of(t[0]).artifact && g.types_of(t[0]).creature);
        let c = enters(&mut g, 1, "Llanowar Elves", 0, first);
        respond(&mut g, "Murder", c);
        assert_eq!(
            all_tokens(&g, 0),
            tokens(&g, 0, "Llanowar Elves"),
            "the Bears exiled"
        );
        assert_eq!(all_tokens(&g, 0).len(), 1);
        sound(&g);
    }
}

// ----- More cards with the same words -----

#[test]
fn sarkhan_becomes_a_copy_of_a_dragon_that_died() {
    for n in [2, 4] {
        let mut g = table(n);
        let sarkhan = put(&mut g, 0, "Sarkhan, Soul Aflame");
        let was = pt(&g, sarkhan);
        let c = enters(&mut g, 0, "Shivan Dragon", 0, first);
        respond(&mut g, "Murder", c);
        assert_eq!(pt(&g, sarkhan), (5, 5), "{n} players");
        assert_eq!(g.name_of(sarkhan), "Sarkhan, Soul Aflame");
        turn_of(&mut g, 4, 1);
        assert_eq!(pt(&g, sarkhan), was, "until end of turn");
    }
}

#[test]
fn firion_copies_an_equipment_that_was_destroyed() {
    for n in [2, 4] {
        let name = "Loxodon Warhammer";
        let (mut g, _) = copied_after_death(n, "Firion, Wild Rose Warrior", name, "Disenchant");
        assert_eq!(tokens(&g, 0, name).len(), 1, "{n} players");
        turn_of(&mut g, 4, 1);
        assert!(tokens(&g, 0, name).is_empty(), "sacrificed at the next upkeep");
    }
}

#[test]
fn ultron_copies_an_artifact_that_was_destroyed_as_a_robot() {
    for n in [2, 4] {
        let card = "Ultron, Artificial Malevolence";
        let (g, _) = copied_after_death(n, card, "Mind Stone", "Disenchant");
        let t = tokens(&g, 0, "Mind Stone");
        assert_eq!(t.len(), 1, "{n} players");
        assert!(g.types_of(t[0]).creature && g.has_subtype(t[0], "Robot"));
        assert_eq!(pt(&g, t[0]), (2, 2));
    }
}

#[test]
fn kambal_copies_a_token_that_has_ceased_to_exist() {
    for n in [2, 4] {
        let mut g = table(n);
        put(&mut g, 0, "Kambal, Profiteering Mayor");
        let land = named(&g, 1, "Forest")[0];
        let within = hand(&mut g, 0, "Beast Within");
        act(&mut g, Action::Cast(within));
        let waits = |g: &Game| {
            zone(g, land) == Zone::Graveyard && !g.items.is_empty() && g.pending == Pending::Priority(0)
        };
        until(&mut g, waits, pick(vec![at(land)]));
        let beast = tokens(&g, 1, "Beast")[0];
        respond(&mut g, "Murder", beast);
        assert_eq!(zone(&g, beast), Zone::Gone);
        let t = tokens(&g, 0, "Beast");
        assert_eq!(t.len(), 1, "{n} players");
        assert!(o(&g, t[0]).tapped);
        assert_eq!(pt(&g, t[0]), (3, 3));
        sound(&g);
    }
}

#[test]
fn twilight_diviner_copies_a_reanimated_creature_that_died_again() {
    for n in [2, 4] {
        let mut g = table(n);
        put(&mut g, 0, "Twilight Diviner");
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        let zombify = hand(&mut g, 0, "Zombify");
        act(&mut g, Action::Cast(zombify));
        let waits = |g: &Game| {
            zone(g, bears) == Zone::Battlefield && !g.items.is_empty() && g.pending == Pending::Priority(0)
        };
        until(&mut g, waits, pick(vec![at(bears)]));
        respond(&mut g, "Murder", bears);
        assert_eq!(zone(&g, bears), Zone::Graveyard);
        assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 1, "{n} players");
        sound(&g);
    }
}

// ----- Already right: lane C's -----

#[test]
fn mirrorworks_and_bramble_sovereign_copy_what_left() {
    for n in [2, 4] {
        let (g, _) = copied_after_death(n, "Mirrorworks", "Mind Stone", "Disenchant");
        assert_eq!(tokens(&g, 0, "Mind Stone").len(), 1, "{n} players");
        let mut g = table(n);
        put(&mut g, 0, "Bramble Sovereign");
        turn_of(&mut g, 4, 1);
        let c = enters(&mut g, 1, "Grizzly Bears", 0, first);
        respond(&mut g, "Murder", c);
        assert!(all_tokens(&g, 0).is_empty(), "{n} players");
        assert_eq!(tokens(&g, 1, "Grizzly Bears").len(), 1, "its controller's");
    }
}

#[test]
fn theoretical_duplication_copies_what_left() {
    for n in [2, 4] {
        let mut g = table(n);
        turn_of(&mut g, 4, 1);
        priority_to(&mut g, 0);
        let spell = hand(&mut g, 0, "Theoretical Duplication");
        cast_with(&mut g, spell, first);
        priority_to(&mut g, 1);
        let c = enters(&mut g, 1, "Grizzly Bears", 0, first);
        respond(&mut g, "Murder", c);
        assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 1, "{n} players");
    }
}

#[test]
fn impostor_syndrome_copies_an_attacker_that_died() {
    for n in [2, 4] {
        let mut g = table(n);
        put(&mut g, 0, "Impostor Syndrome");
        let c = put(&mut g, 0, "Grizzly Bears");
        declare(&mut g, &[c], 1);
        let waits =
            |g: &Game| g.players[1].life == 38 && !g.items.is_empty() && g.pending == Pending::Priority(0);
        until(&mut g, waits, |g| match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => first(g),
        });
        respond(&mut g, "Murder", c);
        assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 1, "{n} players");
    }
}

// ----- What it was as it left -----

#[test]
fn a_creature_that_was_itself_a_copy_is_copied_as_that() {
    for n in [2, 4] {
        for card in ["Flameshadow Conjuring", "Bramble Sovereign"] {
            let mut g = table(n);
            put(&mut g, 0, card);
            let baral = put(&mut g, 0, "Baral, Chief of Compliance");
            let c = enters(&mut g, 0, "Spark Double", 0, copying(baral));
            respond(&mut g, "Murder", c);
            assert_eq!(g.def_of(c).name, "Spark Double", "its own card again");
            let t = tokens(&g, 0, "Baral, Chief of Compliance");
            assert_eq!(t.len(), 1, "{n} players: {card}");
            // "It isn't legendary" is one of its copiable values (CR 707.9b).
            assert!(!g.types_of(t[0]).legendary, "{card}");
            assert_eq!(zone(&g, baral), Zone::Battlefield);
            sound(&g);
        }
    }
}

#[test]
fn a_creature_that_left_and_came_back_is_copied_as_each_object_was() {
    for n in [2, 4] {
        for card in ["Flameshadow Conjuring", "Bramble Sovereign"] {
            let mut g = table(n);
            put(&mut g, 0, card);
            let dragon = put(&mut g, 0, "Shivan Dragon");
            let bears = put(&mut g, 0, "Grizzly Bears");
            let c = enters(&mut g, 0, "Spark Double", 0, copying(dragon));
            // Back as a copy of the Bears, with a trigger of its own.
            let shift = hand(&mut g, 0, "Cloudshift");
            act(&mut g, Action::Cast(shift));
            let mut target = pick(vec![at(c)]);
            run(&mut g, |g| {
                let l = g.legal_actions();
                [Action::Pick(bears), Action::Yes]
                    .into_iter()
                    .find(|a| l.contains(a))
                    .unwrap_or_else(|| target(g))
            });
            assert_eq!(g.def_of(c).name, "Grizzly Bears");
            assert_eq!(tokens(&g, 0, "Shivan Dragon").len(), 1, "{n} players: {card}");
            assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 1, "{n} players: {card}");
            sound(&g);
        }
    }
}

#[test]
fn a_face_down_creature_is_copied_as_a_2_2_without_a_name() {
    for n in [2, 4] {
        for card in ["Flameshadow Conjuring", "Bramble Sovereign", "Mirror March"] {
            for dies in [true, false] {
                let mut g = game_seeded(n, 9, 3);
                put(&mut g, 0, card);
                let c = enters_face_down(&mut g, 0, "Exalted Angel");
                if dies {
                    respond(&mut g, "Murder", c);
                } else {
                    run(&mut g, yes_or_first);
                }
                assert_eq!(zone(&g, c) == Zone::Graveyard, dies);
                let t = all_tokens(&g, 0);
                if card != "Mirror March" {
                    assert_eq!(t.len(), 1, "{n} players: {card}, dies: {dies}");
                }
                for x in t {
                    assert_eq!(pt(&g, x), (2, 2));
                    assert_eq!(g.def_of(x).name, "", "{card}");
                    assert!(!g.keywords(x).has(Keywords::FLYING));
                    assert_ne!(g.obj(x).def, cid("Exalted Angel"), "the card doesn't show");
                }
                sound(&g);
            }
        }
    }
}

#[test]
fn faerie_artisans_copy_a_face_down_creature_as_a_2_2() {
    for n in [2, 4] {
        for dies in [true, false] {
            let mut g = table(n);
            put(&mut g, 0, "Faerie Artisans");
            turn_of(&mut g, 4, 1);
            let c = enters_face_down(&mut g, 1, "Exalted Angel");
            if dies {
                respond(&mut g, "Murder", c);
            } else {
                settle(&mut g);
            }
            let t = all_tokens(&g, 0);
            assert_eq!(t.len(), 1, "{n} players, dies: {dies}");
            assert_eq!(pt(&g, t[0]), (2, 2));
            assert!(g.types_of(t[0]).artifact && g.def_of(t[0]).name.is_empty());
            assert_ne!(g.obj(t[0]).def, cid("Exalted Angel"), "the card doesn't show");
        }
    }
}

#[test]
fn a_melded_creature_that_died_is_copied_melded() {
    for n in [2, 4] {
        let mut g = table(n);
        put(&mut g, 0, "Flameshadow Conjuring");
        put(&mut g, 0, "Gisela, the Broken Blade");
        put(&mut g, 0, "Bruna, the Fading Light");
        let name = "Brisela, Voice of Nightmares";
        advance(&mut g, |g| {
            !named(g, 0, name).is_empty() && !g.items.is_empty() && g.pending == Pending::Priority(0)
        });
        let c = named(&g, 0, name)[0];
        respond(&mut g, "Murder", c);
        assert_eq!(zone(&g, c), Zone::Graveyard);
        let t = tokens(&g, 0, name);
        assert_eq!(t.len(), 1, "{n} players");
        assert_eq!(pt(&g, t[0]), (9, 10));
        sound(&g);
    }
}

#[test]
fn twice_as_many_tokens_of_a_creature_that_died() {
    for n in [2, 4] {
        let mut g = table(n);
        put(&mut g, 0, "Flameshadow Conjuring");
        put(&mut g, 0, "Anointed Procession");
        let c = enters(&mut g, 0, "Grizzly Bears", 0, first);
        respond(&mut g, "Murder", c);
        assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 2, "{n} players");
    }
}

#[test]
fn a_creature_bounced_or_exiled_is_copied_too() {
    for n in [2, 4] {
        for (spell, to) in [("Unsummon", Zone::Hand), ("Swords to Plowshares", Zone::Exile)] {
            let mut g = table(n);
            put(&mut g, 0, "Flameshadow Conjuring");
            let c = enters(&mut g, 0, "Grizzly Bears", 0, first);
            respond(&mut g, spell, c);
            assert_eq!(zone(&g, c), to);
            assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 1, "{n} players: {spell}");
        }
    }
}

// ----- As before -----

#[test]
fn a_creature_that_stays_is_copied_as_before() {
    for n in [2, 4] {
        for card in [
            "Necroduality",
            "Flameshadow Conjuring",
            "Riku of Two Reflections",
            "Bramble Sovereign",
        ] {
            let mut g = table(n);
            put(&mut g, 0, card);
            enters(&mut g, 0, "Diregraf Ghoul", 0, first);
            let gone = g.gone.len();
            run(&mut g, yes_or_first);
            assert_eq!(tokens(&g, 0, "Diregraf Ghoul").len(), 1, "{n} players: {card}");
            assert_eq!(g.gone.len(), gone, "nothing stood in for it");
        }
    }
}

#[test]
fn nothing_stands_in_for_a_creature_no_ability_will_copy() {
    for n in [2, 4] {
        for card in [None, Some("Flameshadow Conjuring")] {
            let mut g = table(n);
            if let Some(card) = card {
                put(&mut g, 0, card);
            }
            let c = put(&mut g, 0, "Grizzly Bears");
            let (objects, gone) = (g.objects.len(), g.gone.len());
            murder(&mut g, c);
            assert_eq!(zone(&g, c), Zone::Graveyard);
            assert_eq!(
                (g.objects.len(), g.gone.len()),
                (objects + 1, gone),
                "only Murder"
            );
        }
    }
}

#[test]
fn a_player_who_leaves_is_copied_from_all_the_same() {
    // CR 800.4a: what the player owned leaves the game with them.
    let mut g = table(4);
    put(&mut g, 0, "Kambal, Profiteering Mayor");
    let land = named(&g, 1, "Forest")[0];
    let within = hand(&mut g, 0, "Beast Within");
    act(&mut g, Action::Cast(within));
    let waits = |g: &Game| {
        zone(g, land) == Zone::Graveyard && !g.items.is_empty() && g.pending == Pending::Priority(0)
    };
    until(&mut g, waits, pick(vec![at(land)]));
    assert_eq!(tokens(&g, 1, "Beast").len(), 1);
    g.concede(1);
    settle(&mut g);
    let t = tokens(&g, 0, "Beast");
    assert_eq!(t.len(), 1, "Kambal");
    assert_eq!(pt(&g, t[0]), (3, 3));
    sound(&g);

    let mut g = table(4);
    put(&mut g, 0, "Faerie Artisans");
    priority_to(&mut g, 1);
    let c = enters(&mut g, 1, "Spectral Sailor", 0, first);
    g.concede(1);
    assert_eq!(zone(&g, c), Zone::Left);
    settle(&mut g);
    let t = tokens(&g, 0, "Spectral Sailor");
    assert_eq!(t.len(), 1, "Faerie Artisans");
    assert!(g.types_of(t[0]).artifact && g.types_of(t[0]).creature);
    sound(&g);
}

#[test]
fn a_phased_out_creature_is_copied_too() {
    // Treated as though it doesn't exist (CR 702.26b), but no target of these abilities.
    for card in [
        "Necroduality",
        "Flameshadow Conjuring",
        "Riku of Two Reflections",
        "Bramble Sovereign",
    ] {
        let mut g = table(4);
        put(&mut g, 0, card);
        let c = enters(&mut g, 0, "Diregraf Ghoul", 0, first);
        respond(&mut g, "Slip Out the Back", c);
        assert!(g.phased_out_now(c), "{card}");
        let t = tokens(&g, 0, "Diregraf Ghoul");
        assert_eq!(t.len(), 1, "{card}");
        assert!(!g.phased_out_now(t[0]));
        assert_eq!(pt(&g, t[0]), (2, 2), "{card}: without the counter");
        sound(&g);
    }
}

#[test]
fn mirror_march_flips_with_krarks_thumb_for_a_creature_that_died() {
    let mut copies = 0;
    for seed in 0..12 {
        let mut g = game_seeded(4, 9, seed);
        put(&mut g, 0, "Mirror March");
        put(&mut g, 0, "Krark's Thumb");
        let c = enters(&mut g, 0, "Grizzly Bears", 0, first);
        respond(&mut g, "Murder", c);
        assert!(!g.w3cg.last.is_empty(), "seed {seed}: a coin flip like any other");
        copies += tokens(&g, 0, "Grizzly Bears").len();
        sound(&g);
    }
    assert!(copies > 0, "no flip won in twelve games");
}
