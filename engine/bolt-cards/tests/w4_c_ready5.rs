//! Cards push 4, lane C_READY5. Scripts in src/scripts/w4_c_ready5.rs. Helpers copied from handoff/push4/test_helpers.rs.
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
    Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, When, Zone,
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

fn to_attackers(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
}

/// Attacks with `attackers`, each at the player given, from the active player's main phase.
fn attack(g: &mut Game, attackers: &[(ObjId, usize)]) {
    to_attackers(g);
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

/// Passes through combat (no blocks) to the second main phase.
fn finish_combat(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main2 && matches!(g.pending, Pending::Priority(_))
    });
}

fn power(g: &Game, c: ObjId) -> i32 {
    g.power(c)
}

/// The activated abilities `c` can use now.
fn usable(g: &Game, c: ObjId) -> Vec<usize> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Activate(x, n) if x == c => Some(n),
            _ => None,
        })
        .collect()
}

/// Passes until seat `p` has priority.
fn until_priority(g: &mut Game, p: usize) {
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
    }
}

/// Casts `name` from hand at `at` (each chosen in turn), and resolves everything.
fn cast_at(g: &mut Game, p: usize, name: &str, at: &[ObjId]) {
    let c = hand(g, p, name);
    act(g, Action::Cast(c));
    for &t in at {
        act(g, Action::Target(obj(t)));
    }
    run(g, first);
}

#[test]
fn every_lane_w4_c_ready5_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_READY5_SCRIPTED {
        supported(name);
    }
}

// ---- More helpers ----

/// Untaps every land, so that what a test paid before doesn't decide what it can pay now.
fn untap_lands(g: &mut Game) {
    for p in 0..g.n_players() {
        let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
        for x in lands {
            g.objects[x.0 as usize].tapped = false;
        }
    }
}

/// `owner`'s card on the battlefield under `p`'s control.
fn stolen(g: &mut Game, owner: usize, p: usize, name: &str) -> ObjId {
    let id = put(g, owner, name);
    g.objects[id.0 as usize].controller = p;
    id
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

fn monarch(g: &Game) -> Option<usize> {
    g.monarch.map(|(p, _)| p)
}

/// The colors `c` can make for seat `p` with one tap, once for each source it is.
fn colors_from(g: &Game, p: usize, c: ObjId) -> Vec<[bool; 5]> {
    let v = g.mana_sources(p).into_iter();
    v.filter(|s| s.0 == c).map(|s| s.1.colors).collect()
}

/// As `turn_of`, with creatures that must attack attacking the first player offered.
fn turn_of_attacking(g: &mut Game, turn: u32, q: usize) {
    let mut guard = 0;
    while (g.turn, g.active, g.step) != (turn, q, Step::Main1) || g.pending != Pending::Priority(q) {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let l = g.legal_actions();
        let a = [Action::FinishAttacks, Action::FinishBlocks, Action::PassPriority]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0]);
        act(g, a);
    }
}

// ---- Lane p2: abilities given to others ----

#[test]
fn karametras_favor_gives_the_mana_ability_to_the_creatures_controller() {
    for n in [2, 4] {
        for p in [0, far(n)] {
            let mut g = multi(n);
            let fire = put(&mut g, p, "Fire Elemental");
            let other = put(&mut g, p, "Fire Elemental");
            let cards: Vec<usize> = (0..n).map(|q| g.players[q].hand.len()).collect();
            cast_at(&mut g, 0, "Karametra's Favor", &[fire]);
            for q in 0..n {
                let drawn = g.players[q].hand.len() - cards[q];
                assert_eq!(drawn, (q == 0) as usize, "the Aura's controller draws");
            }
            for q in 0..n {
                let want = if q == p { vec![[true; 5]] } else { vec![] };
                assert_eq!(colors_from(&g, q, fire), want, "seat {q}");
            }
            assert!(colors_from(&g, p, other).is_empty());
            let aura = named(&g, 0, "Karametra's Favor")[0];
            cast_at(&mut g, 0, "Disenchant", &[aura]);
            assert!(colors_from(&g, p, fire).is_empty());
        }
    }
}

/// Rulings (2021-03-19): it triggers for itself, and the entering Sliver's controller controls the
/// trigger and chooses.
#[test]
fn harmonic_sliver_gives_it_to_everyones_slivers() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let ring = put(&mut g, q, "Sol Ring");
        let mine = put(&mut g, 0, "Sol Ring");
        let anthem = put(&mut g, 0, "Glorious Anthem");
        let bears = put(&mut g, q, "Grizzly Bears");
        let harmonic = hand(&mut g, 0, "Harmonic Sliver");
        act(&mut g, Action::Cast(harmonic));
        advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
        assert_eq!(g.pending, Pending::ChooseTarget(0));
        let l = object_targets(&g);
        assert!([ring, mine, anthem].iter().all(|x| l.contains(x)));
        assert!(!l.contains(&bears) && !l.contains(&harmonic));
        act(&mut g, Action::Target(obj(ring)));
        settle(&mut g);
        assert_eq!(zone(&g, ring), Zone::Graveyard);
        // Another creature doesn't have it.
        let c = hand(&mut g, 0, "Grizzly Bears");
        cast_with(&mut g, c, first);
        assert_eq!(
            (zone(&g, mine), zone(&g, anthem)),
            (Zone::Battlefield, Zone::Battlefield)
        );
        // An opponent's Sliver: theirs to choose.
        turn_of(&mut g, 3 + q as u32, q);
        let theirs = hand(&mut g, q, "Galerider Sliver");
        act(&mut g, Action::Cast(theirs));
        advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
        assert_eq!(g.pending, Pending::ChooseTarget(q), "\"All Slivers\"");
        act(&mut g, Action::Target(obj(anthem)));
        settle(&mut g);
        assert_eq!(
            (zone(&g, mine), zone(&g, anthem)),
            (Zone::Battlefield, Zone::Graveyard)
        );
    }
}

#[test]
fn regal_sliver_makes_you_the_monarch_or_grows_your_slivers() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let theirs = put(&mut g, q, "Galerider Sliver");
        let regal = hand(&mut g, 0, "Regal Sliver");
        assert_eq!(monarch(&g), None);
        cast_with(&mut g, regal, first);
        assert_eq!((monarch(&g), power(&g, regal)), (Some(0), 3), "no monarch yet");
        // Someone else is the monarch.
        g.monarch = Some((q, theirs));
        let a = hand(&mut g, 0, "Galerider Sliver");
        cast_with(&mut g, a, first);
        assert_eq!((monarch(&g), power(&g, regal), power(&g, a)), (Some(0), 3, 1));
        // You are.
        let b = hand(&mut g, 0, "Galerider Sliver");
        cast_with(&mut g, b, first);
        let all = [regal, a, b, theirs];
        assert_eq!(all.map(|c| power(&g, c)), [4, 2, 2, 1], "Slivers you control");
        assert_eq!(all.map(|c| g.toughness(c)), [4, 2, 2, 1]);
        assert_eq!(monarch(&g), Some(0));
        // "Sliver creatures you control": an opponent's doesn't have it.
        turn_of(&mut g, 3 + q as u32, q);
        assert_eq!(power(&g, regal), 3, "until end of turn");
        let c = hand(&mut g, q, "Galerider Sliver");
        act(&mut g, Action::Cast(c));
        settle(&mut g);
        assert_eq!(zone(&g, c), Zone::Battlefield);
        assert_eq!(
            (monarch(&g), power(&g, theirs), power(&g, regal)),
            (Some(0), 1, 3)
        );
    }
}

/// Slivers that enter together each have what the other gives as they enter (CR 603.6a), whichever is moved
/// first: two artifacts are destroyed, and the second of the two monarch triggers grows both.
#[test]
fn regal_and_harmonic_sliver_entering_together_each_have_both_abilities() {
    for names in [
        ["Regal Sliver", "Harmonic Sliver"],
        ["Harmonic Sliver", "Regal Sliver"],
    ] {
        let mut g = multi(4);
        let mut rings: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Sol Ring")).collect();
        let all = rings.clone();
        let slivers = names.map(|name| graveyard(&mut g, 0, name));
        let c = hand(&mut g, 0, "Return to the Light Realms");
        cast_with(&mut g, c, |g| {
            let targets = object_targets(g);
            match rings.iter().position(|r| targets.contains(r)) {
                Some(k) => Action::Target(obj(rings.remove(k))),
                None => first(g),
            }
        });
        for x in slivers {
            assert_eq!(zone(&g, x), Zone::Battlefield);
        }
        let gone = all.iter().filter(|&&r| zone(&g, r) == Zone::Graveyard).count();
        assert_eq!(gone, 2, "{names:?}: one for each Sliver");
        assert_eq!(monarch(&g), Some(0));
        let mut sizes = slivers.map(|x| (power(&g, x), g.toughness(x)));
        sizes.sort_unstable();
        assert_eq!(sizes, [(2, 2), (4, 4)], "{names:?}: crowned, then +1/+1 once");
    }
}

#[test]
fn taunting_sliver_goads_until_your_next_turn() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let mine = put(&mut g, 0, "Fire Elemental");
        let theirs: Vec<ObjId> = (1..n).map(|p| put(&mut g, p, "Fire Elemental")).collect();
        let it = theirs[q - 1];
        let taunting = hand(&mut g, 0, "Taunting Sliver");
        act(&mut g, Action::Cast(taunting));
        advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
        let mut l = object_targets(&g);
        l.sort_by_key(|x| x.0);
        assert_eq!(l, theirs, "a creature an opponent controls");
        act(&mut g, Action::Target(obj(it)));
        settle(&mut g);
        let goaded = |g: &Game| -> Vec<bool> { theirs.iter().map(|&c| g.is_goaded(c)).collect() };
        let want: Vec<bool> = theirs.iter().map(|&c| c == it).collect();
        assert_eq!(goaded(&g), want);
        assert!(!g.is_goaded(mine));
        for p in 1..n {
            turn_of_attacking(&mut g, 3 + p as u32, p);
            assert_eq!(goaded(&g), want, "still, on seat {p}'s turn");
            if p == q {
                // An opponent's Sliver doesn't have the ability.
                let c = hand(&mut g, q, "Galerider Sliver");
                act(&mut g, Action::Cast(c));
                settle(&mut g);
                assert_eq!(zone(&g, c), Zone::Battlefield);
                assert_eq!(goaded(&g), want);
                assert!(!g.is_goaded(mine) && !g.is_goaded(taunting));
                if n > 2 {
                    to_attackers(&mut g);
                    assert!(!can(&g, Action::AttackPlayer(it, 0)), "not the goader");
                    assert!(can(&g, Action::AttackPlayer(it, 1)));
                    assert!(!can(&g, Action::FinishAttacks), "it attacks if able");
                }
            }
        }
        turn_of_attacking(&mut g, 3 + n as u32, 0);
        assert!(!g.is_goaded(it), "until your next turn");
        // Another Sliver of yours has the ability too.
        let c = hand(&mut g, 0, "Galerider Sliver");
        cast_with(&mut g, c, pick(vec![obj(it)]));
        assert!(g.is_goaded(it));
    }
}

#[test]
fn giant_inheritance_puts_a_role_on_an_attacker() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let fire = put(&mut g, 0, "Fire Elemental");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let home = put(&mut g, 0, "Grizzly Bears");
        cast_at(&mut g, 0, "Giant Inheritance", &[fire]);
        let aura = named(&g, 0, "Giant Inheritance")[0];
        assert_eq!((power(&g, fire), g.toughness(fire)), (10, 9));
        attack(&mut g, &[(fire, q), (bears, n - 1)]);
        let mut l = object_targets(&g);
        l.sort_by_key(|x| x.0);
        assert_eq!(l, [fire, bears], "attacking creatures");
        assert!(can(&g, Action::No), "up to one");
        let mut none = g.clone();
        act(&mut none, Action::No);
        settle(&mut none);
        assert!(tokens(&none, 0, "Monster Role").is_empty(), "ruling, 2023-09-01");
        act(&mut g, Action::Target(obj(bears)));
        settle(&mut g);
        let role = tokens(&g, 0, "Monster Role");
        assert_eq!(role.len(), 1);
        assert_eq!(g.obj(role[0]).attached_to.map(|a| a.0), Some(bears));
        assert_eq!((power(&g, bears), power(&g, fire), power(&g, home)), (3, 10, 2));
        assert!(g.keywords(bears).has(Keywords::TRAMPLE));
        // The Aura comes back to its owner's hand.
        finish_combat(&mut g);
        cast_at(&mut g, 0, "Murder", &[fire]);
        assert_eq!((zone(&g, fire), zone(&g, aura)), (Zone::Graveyard, Zone::Hand));
        assert!(g.players[0].hand.contains(&aura));
    }
}

/// The enchanted creature has the ability, so its controller controls the trigger and the Role.
#[test]
fn giant_inheritance_on_an_opponents_creature_makes_the_role_theirs() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let fire = put(&mut g, q, "Fire Elemental");
        cast_at(&mut g, 0, "Giant Inheritance", &[fire]);
        turn_of(&mut g, 3 + q as u32, q);
        attack(&mut g, &[(fire, 0)]);
        assert_eq!(g.pending, Pending::ChooseTarget(q));
        act(&mut g, Action::Target(obj(fire)));
        settle(&mut g);
        assert!(tokens(&g, 0, "Monster Role").is_empty());
        assert_eq!(tokens(&g, q, "Monster Role").len(), 1);
        assert_eq!(power(&g, fire), 11);
    }
}

#[test]
fn dusk_legion_sergeant_gives_your_nontoken_vampires_persist() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let sergeant = put(&mut g, 0, "Dusk Legion Sergeant");
        for _ in 0..4 {
            put(&mut g, 0, "Swamp"); // for two Damnations
        }
        let mine = put(&mut g, 0, "Highborn Vampire");
        let borrowed = stolen(&mut g, q, 0, "Highborn Vampire");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, q, "Highborn Vampire");
        act(&mut g, Action::Activate(sergeant, 0));
        assert_eq!(zone(&g, sergeant), Zone::Graveyard, "a cost");
        settle(&mut g);
        let late = put(&mut g, 0, "Highborn Vampire");
        cast_at(&mut g, 0, "Damnation", &[]);
        for (c, owner) in [(mine, 0), (borrowed, q)] {
            assert_eq!(zone(&g, c), Zone::Battlefield);
            assert_eq!(
                (g.obj(c).controller, g.obj(c).counters),
                (owner, -1),
                "its owner's"
            );
        }
        for c in [sergeant, bears, theirs, late] {
            assert_eq!(zone(&g, c), Zone::Graveyard, "{}", g.def_of(c).name);
        }
        // New objects, without persist (its -1/-1 counter would stop persist too, so it goes first).
        g.objects[mine.0 as usize].counters = 0;
        cast_at(&mut g, 0, "Damnation", &[]);
        assert_eq!(zone(&g, mine), Zone::Graveyard);
    }
}

#[test]
fn order_of_sacred_dusk_and_your_other_vampires_are_exalted() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let order = put(&mut g, 0, "Order of Sacred Dusk");
        put(&mut g, 0, "Highborn Vampire");
        put(&mut g, q, "Highborn Vampire");
        let bears = put(&mut g, 0, "Grizzly Bears");
        attack(&mut g, &[(bears, q)]);
        settle(&mut g);
        assert_eq!(
            (power(&g, bears), g.toughness(bears)),
            (4, 4),
            "its own and the Vampire's"
        );
        assert_eq!(power(&g, order), 5);
        turn_of(&mut g, 3 + n as u32, 0);
        attack(&mut g, &[(bears, q), (order, q)]);
        settle(&mut g);
        assert_eq!((power(&g, bears), power(&g, order)), (2, 5), "not alone");
    }
}

#[test]
fn order_of_sacred_dusk_convokes() {
    // Five lands of the eight mana.
    let mut g = game_with(2, 1);
    let order = hand(&mut g, 0, "Order of Sacred Dusk");
    let mut bears: Vec<ObjId> = (0..2).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    assert!(!can(&g, Action::Cast(order)));
    bears.push(put(&mut g, 0, "Grizzly Bears"));
    cast_with(&mut g, order, first);
    assert_eq!(zone(&g, order), Zone::Battlefield);
    assert!(bears.iter().all(|&b| g.obj(b).tapped));
}

/// The equip abilities among those `c` can use now.
fn equips(g: &Game, c: ObjId) -> Vec<usize> {
    let v = usable(g, c).into_iter();
    v.filter(|&n| g.activated_of(c, n).sorcery).collect()
}

#[test]
fn arterial_alchemy_makes_blood_for_each_opponent_and_blood_equips() {
    for n in [2, 4] {
        let mut g = multi(n);
        let fire = put(&mut g, 0, "Fire Elemental");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, far(n), "Fire Elemental");
        let c = hand(&mut g, 0, "Arterial Alchemy");
        cast_with(&mut g, c, first);
        let blood = tokens(&g, 0, "Blood");
        assert_eq!(blood.len(), n - 1, "one for each opponent");
        assert!((1..n).all(|q| tokens(&g, q, "Blood").is_empty()));
        for &b in &blood {
            assert!(g.has_subtype(b, "Equipment") && g.has_subtype(b, "Blood"));
        }
        let b = blood[0];
        let e = equips(&g, b);
        assert_eq!(e.len(), 1);
        let untapped = |g: &Game| g.permanents(0).filter(|&x| !g.obj(x).tapped).count();
        let before = untapped(&g);
        act(&mut g, Action::Activate(b, e[0]));
        let mut l = object_targets(&g);
        l.sort_by_key(|x| x.0);
        assert_eq!(l, [fire, bears], "a creature you control");
        act(&mut g, Action::Target(obj(fire)));
        settle(&mut g);
        assert_eq!(before - untapped(&g), 2, "equip {{2}}");
        assert_eq!(g.obj(b).attached_to.map(|a| a.0), Some(fire));
        assert_eq!((power(&g, fire), power(&g, bears), power(&g, theirs)), (7, 2, 5));
        // It moves.
        let e = equips(&g, b);
        act(&mut g, Action::Activate(b, e[0]));
        run(&mut g, pick(vec![obj(bears)]));
        assert_eq!((power(&g, fire), power(&g, bears)), (5, 4));
        // Not at instant speed (CR 702.6a).
        turn_of(&mut g, 4, 1);
        until_priority(&mut g, 0);
        assert!(equips(&g, b).is_empty());
    }
}

/// Rulings (2021-11-19): +2/+0 for each Arterial Alchemy, and Blood comes off once it's no Equipment.
#[test]
fn two_arterial_alchemies_add_up_and_blood_comes_off_without_them() {
    let mut g = game2();
    let fire = put(&mut g, 0, "Fire Elemental");
    let c = hand(&mut g, 0, "Arterial Alchemy");
    cast_with(&mut g, c, first);
    let b = tokens(&g, 0, "Blood")[0];
    let e = equips(&g, b);
    act(&mut g, Action::Activate(b, e[0]));
    settle(&mut g);
    untap_lands(&mut g);
    let second = hand(&mut g, 0, "Arterial Alchemy");
    cast_with(&mut g, second, first);
    assert_eq!(power(&g, fire), 9);
    untap_lands(&mut g);
    cast_at(&mut g, 0, "Disenchant", &[second]);
    assert_eq!(power(&g, fire), 7);
    cast_at(&mut g, 0, "Disenchant", &[c]);
    assert_eq!((power(&g, fire), g.obj(b).attached_to), (5, None));
    assert!(!g.has_subtype(b, "Equipment") && g.has_subtype(b, "Blood"));
    assert!(equips(&g, b).is_empty());
}

/// The artifact types (CR 205.3g).
const ARTIFACT_TYPES: [&str; 24] = [
    "Attraction",
    "Blood",
    "Bobblehead",
    "Book",
    "Clue",
    "Communicator",
    "Contraption",
    "Equipment",
    "Food",
    "Fortification",
    "Gold",
    "Heartwood",
    "Incubator",
    "Infinity",
    "Junk",
    "Lander",
    "Map",
    "Mutagen",
    "Powerstone",
    "Spacecraft",
    "Stone",
    "Treasure",
    "Vehicle",
    "Vibranium",
];

/// "Every creature type" has no artifact type in it (CR 205.3g, 702.73a).
#[test]
fn every_creature_type_is_no_artifact_type() {
    let mut g = game2();
    let changeling = put(&mut g, 0, "Universal Automaton");
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Maskwood Nexus");
    for c in [changeling, bears] {
        assert!(g.has_subtype(c, "Vampire") && g.has_subtype(c, "Sliver"));
        for s in ARTIFACT_TYPES {
            assert!(!g.has_subtype(c, s), "{} is no {s}", g.def_of(c).name);
        }
    }
}

/// "Blood tokens": not a changeling, and not a card that is a copy of one.
#[test]
fn arterial_alchemy_leaves_changelings_and_nontoken_blood_alone() {
    let mut g = game2();
    let changeling = put(&mut g, 0, "Universal Automaton");
    let c = hand(&mut g, 0, "Arterial Alchemy");
    cast_with(&mut g, c, first);
    let blood = tokens(&g, 0, "Blood")[0];
    untap_lands(&mut g);
    let steel = hand(&mut g, 0, "Sculpting Steel");
    act(&mut g, Action::Cast(steel));
    run(&mut g, |g| {
        let copy = Action::Pick(blood);
        if can(g, copy) {
            copy
        } else {
            yes_or_first(g)
        }
    });
    untap_lands(&mut g);
    assert!(
        g.has_subtype(steel, "Blood") && !g.is_token(steel),
        "a copy of it"
    );
    assert!(g.has_subtype(blood, "Equipment"));
    assert_eq!(equips(&g, blood).len(), 1);
    for x in [changeling, steel] {
        assert!(!g.has_subtype(x, "Equipment"), "{}", g.def_of(x).name);
        assert!(equips(&g, x).is_empty());
    }
}

/// Blood that is no Equipment any more as equip resolves doesn't become attached (CR 701.3b).
#[test]
fn blood_that_stopped_being_equipment_is_not_attached() {
    let mut g = game2();
    let fire = put(&mut g, 0, "Fire Elemental");
    let c = hand(&mut g, 0, "Arterial Alchemy");
    cast_with(&mut g, c, first);
    let b = tokens(&g, 0, "Blood")[0];
    untap_lands(&mut g);
    let e = equips(&g, b);
    act(&mut g, Action::Activate(b, e[0]));
    untap_lands(&mut g);
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::Target(obj(fire)));
    }
    assert_eq!(g.items.len(), 1, "equip waits");
    cast_at(&mut g, 0, "Disenchant", &[c]); // in response; then equip resolves
    assert_eq!((zone(&g, c), zone(&g, b)), (Zone::Graveyard, Zone::Battlefield));
    assert!(g.items.is_empty() && !g.has_subtype(b, "Equipment"));
    assert_eq!((g.obj(b).attached_to, power(&g, fire)), (None, 5));
}

#[test]
fn clan_crafter_gives_the_ability_to_commanders_you_own() {
    for n in [2, 4] {
        let q = far(n);
        for p in [0, q] {
            // Seat `p` controls seat 0's commander.
            let mut g = multi(n);
            put(&mut g, 0, "Clan Crafter");
            let c = stolen(&mut g, 0, p, "Fire Elemental");
            g.commanders[0] = Some(c);
            let theirs = put(&mut g, q, "Fire Elemental");
            g.commanders[q] = Some(theirs);
            let plain = put(&mut g, 0, "Fire Elemental");
            let rings = [0, q].map(|s| put(&mut g, s, "Sol Ring"));
            assert!(g.def_of(plain).activated.is_empty());
            assert!(g.def_of(theirs).activated.is_empty(), "you own");
            until_priority(&mut g, p);
            let ring = rings[(p != 0) as usize];
            let offers: Vec<Action> = g
                .legal_actions()
                .into_iter()
                .filter(|a| matches!(a, Action::ActivateWith(x, _, _) if *x == c))
                .collect();
            assert_eq!(offers.len(), 1, "one artifact of its controller's: {offers:?}");
            assert!(matches!(offers[0], Action::ActivateWith(_, _, v) if v == ring));
            let cards = g.players[p].hand.len();
            act(&mut g, offers[0]);
            assert_eq!(zone(&g, ring), Zone::Graveyard, "a cost");
            settle(&mut g);
            assert_eq!((g.obj(c).counters, power(&g, c)), (1, 6));
            assert_eq!(g.players[p].hand.len(), cards + 1, "its controller draws");
        }
    }
}

// ---- Bigger on the Inside ----

/// Seat 0 enchants `host` with Bigger on the Inside and uses the ability on seat `q`, who takes `color`.
fn bigger(g: &mut Game, host: ObjId, q: usize, color: u8) {
    if named(g, 0, "Bigger on the Inside").is_empty() {
        cast_at(g, 0, "Bigger on the Inside", &[host]);
        untap_lands(g); // `host` may be a land that paid for it
    }
    let l = usable(g, host);
    act(g, Action::Activate(host, l[0]));
    assert_eq!(g.pending, Pending::ChooseTarget(0));
    act(g, Action::Target(Target::Player(q)));
    advance(g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(g.pending, Pending::Decide(q), "they choose the color");
    assert_eq!(g.legal_actions(), (0..5).map(Action::Mode).collect::<Vec<_>>());
    act(g, Action::Mode(color));
    settle(g);
}

/// Seat `p` casts `name` at seat 0 or `at`: how many triggers that put on the stack. Nothing resolves.
fn cast_only(g: &mut Game, p: usize, name: &str, at: Target) -> usize {
    until_priority(g, p);
    let c = hand(g, p, name);
    let before = g.items.len() + g.triggered.len();
    act(g, Action::Cast(c));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(g, Action::Target(at));
    }
    g.items.len() + g.triggered.len() - before - 1
}

#[test]
fn bigger_on_the_inside_gives_another_player_mana_and_cascade() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let forest = named(&g, 0, "Forest")[0];
        let bears = put(&mut g, 0, "Grizzly Bears");
        assert_eq!(cast_only(&mut g, 0, "Lightning Bolt", Target::Player(q)), 0);
        settle(&mut g);
        bigger(&mut g, forest, q, 2);
        assert!(g.obj(forest).tapped);
        let pools: Vec<usize> = (0..n).map(|p| g.players[p].pool.len()).collect();
        let want: Vec<usize> = (0..n).map(|p| if p == q { 2 } else { 0 }).collect();
        assert_eq!(pools, want);
        assert_eq!(
            g.players[q].pool[0].colors,
            [false, false, true, false, false],
            "black"
        );
        // "They": your own next spell has no cascade, and doesn't use theirs up.
        assert_eq!(cast_only(&mut g, 0, "Lightning Bolt", Target::Player(q)), 0);
        settle(&mut g);
        // Their library: two lands, then a card that costs less than Murder.
        let elves = g.add_card(q, cid("Llanowar Elves"), Zone::Library);
        for _ in 0..2 {
            g.add_card(q, cid("Plains"), Zone::Library);
        }
        let mine = g.players[0].library.len();
        let theirs = g.players[q].library.len();
        assert_eq!(cast_only(&mut g, q, "Murder", obj(bears)), 1, "cascade");
        advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(_)));
        assert_eq!(g.pending, Pending::FreeCast(q), "theirs to cast");
        assert!(can(&g, Action::Cast(elves)));
        act(&mut g, Action::Cast(elves));
        settle(&mut g);
        assert_eq!(zone(&g, bears), Zone::Graveyard, "Murder resolved too");
        assert_eq!((zone(&g, elves), g.obj(elves).controller), (Zone::Battlefield, q));
        assert_eq!(g.players[0].library.len(), mine, "their library, not yours");
        assert_eq!(
            g.players[q].library.len(),
            theirs - 1,
            "the lands went to the bottom"
        );
        // Only the next one.
        assert_eq!(cast_only(&mut g, q, "Lightning Bolt", Target::Player(0)), 0);
    }
}

#[test]
fn bigger_on_the_inside_is_for_this_turn_only() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let ring = put(&mut g, 0, "Sol Ring");
        bigger(&mut g, ring, q, 3);
        turn_of(&mut g, 3 + q as u32, q);
        assert!(g.players[q].pool.is_empty());
        assert_eq!(cast_only(&mut g, q, "Lightning Bolt", Target::Player(0)), 0);
        settle(&mut g);
        assert!(g.w4cready5.next_cascades.is_empty());
    }
}

/// Two effects, one next spell: two instances of cascade, each triggers (ruling, 2023-10-13). On yourself.
#[test]
fn bigger_on_the_inside_twice_cascades_twice() {
    let mut g = game2();
    let ring = put(&mut g, 0, "Sol Ring");
    bigger(&mut g, ring, 0, 3);
    g.objects[ring.0 as usize].tapped = false;
    bigger(&mut g, ring, 0, 3);
    assert_eq!(g.players[0].pool.len(), 4);
    assert_eq!(cast_only(&mut g, 0, "Lightning Bolt", Target::Player(1)), 2);
    run(&mut g, no_or_first);
    assert_eq!(life(&g)[1], 37);
}

/// Seat 0 uses Bigger on the Inside on themself, with `library` on top of their library, first card on top.
fn bigger_over(library: &[&str]) -> (Game, Vec<ObjId>) {
    let mut g = game2();
    let ring = put(&mut g, 0, "Sol Ring");
    bigger(&mut g, ring, 0, 2);
    put(&mut g, 1, "Grizzly Bears"); // a target for Murder
    let from_the_bottom = library.iter().rev();
    let mut cards: Vec<ObjId> = from_the_bottom
        .map(|name| g.add_card(0, cid(name), Zone::Library))
        .collect();
    cards.reverse();
    (g, cards)
}

/// The cards the next cascade offers.
fn cascades_into(g: &mut Game) -> Vec<ObjId> {
    advance(g, |g| matches!(g.pending, Pending::FreeCast(_)));
    let l = g.legal_actions().into_iter();
    l.filter_map(|a| match a {
        Action::Cast(c) => Some(c),
        _ => None,
    })
    .collect()
}

/// The mana value is that of the spell as it was cast: a split card's half (CR 202.3d), an Adventure
/// (CR 716.3b), a prototyped spell (CR 719.3b), and X as chosen (CR 202.3e).
#[test]
fn bigger_on_the_inside_cascades_by_the_mana_value_of_what_was_cast() {
    let raid = "Midgar, City of Mako // Reactor Raid";
    type Cast = fn(ObjId) -> Action;
    let cases: [(&str, Cast, [&str; 2], usize); 6] = [
        // Fire and Ice are 2 each, the card is 4.
        (
            "Fire // Ice",
            Action::Cast,
            ["Grizzly Bears", "Llanowar Elves"],
            1,
        ),
        (
            "Fire // Ice",
            Action::CastOmen,
            ["Grizzly Bears", "Llanowar Elves"],
            1,
        ),
        // {2}{B}; the land is 0.
        (raid, Action::CastOmen, ["Murder", "Grizzly Bears"], 1),
        // {2}{G}; the card is {6}.
        (
            "Cradle Clearcutter",
            Action::CastAlternative,
            ["Murder", "Grizzly Bears"],
            1,
        ),
        // {X}{B}{B}
        (
            "Exsanguinate",
            |c| Action::CastX(c, 2),
            ["Murder", "Grizzly Bears"],
            0,
        ),
        (
            "Exsanguinate",
            |c| Action::CastX(c, 1),
            ["Murder", "Grizzly Bears"],
            1,
        ),
    ];
    for (name, cast, library, want) in cases {
        let (mut g, cards) = bigger_over(&library);
        let c = hand(&mut g, 0, name);
        act(&mut g, cast(c));
        assert_eq!(cascades_into(&mut g), [cards[want]], "{name}");
    }
}

/// ... and stays that once the spell has left the stack.
#[test]
fn bigger_on_the_inside_cascades_by_a_countered_spells_mana_value() {
    let (mut g, cards) = bigger_over(&["Murder", "Llanowar Elves"]);
    let c = hand(&mut g, 0, "Exsanguinate");
    let counter = hand(&mut g, 1, "Counterspell");
    act(&mut g, Action::CastX(c, 2));
    until_priority(&mut g, 1);
    act(&mut g, Action::Cast(counter));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::Target(obj(c)));
    }
    let before = g.items.len();
    while g.items.len() == before {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(zone(&g, c), Zone::Graveyard, "countered first");
    assert_eq!(cascades_into(&mut g), [cards[0]], "X was 2: less than 4");
}

// ---- Arvad ----

#[test]
fn arvad_grows_your_other_legendary_creatures() {
    for n in [2, 4] {
        let mut g = multi(n);
        let krenko = put(&mut g, 0, "Krenko, Mob Boss");
        let elves = put(&mut g, 0, "Llanowar Elves");
        let theirs = put(&mut g, far(n), "Krenko, Mob Boss");
        let arvad = hand(&mut g, 0, "Arvad the Cursed");
        cast_with(&mut g, arvad, first);
        assert_eq!((power(&g, krenko), g.toughness(krenko)), (5, 5));
        assert_eq!((power(&g, arvad), g.toughness(arvad)), (3, 3), "other");
        assert_eq!((power(&g, elves), power(&g, theirs)), (1, 3));
        // Ruling (2018-04-27): damage that wasn't lethal is once Arvad has left.
        cast_at(&mut g, 0, "Lightning Bolt", &[krenko]);
        assert_eq!(zone(&g, krenko), Zone::Battlefield);
        cast_at(&mut g, 0, "Murder", &[arvad]);
        assert_eq!(zone(&g, krenko), Zone::Graveyard);
        assert_eq!(power(&g, theirs), 3);
    }
}

// ---- Lane mass: effects on many permanents ----

#[test]
fn crippling_fear_spares_the_chosen_type() {
    let mut g = multi(4);
    let bears = put(&mut g, 1, "Grizzly Bears");
    let elves = put(&mut g, 2, "Llanowar Elves");
    let serra = put(&mut g, 3, "Serra Angel");
    let own = put(&mut g, 0, "Fire Elemental");
    let c = hand(&mut g, 0, "Crippling Fear");
    act(&mut g, Action::Cast(c));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(g.pending, Pending::Decide(0), "chosen as it resolves");
    let Some(Decision::ChooseCreatureType { options, .. }) = g.decision.clone() else {
        panic!("{:?}", g.decision);
    };
    let elf = options.iter().position(|s| s == "Elf").expect("offered");
    act(&mut g, Action::Mode(elf as u8));
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!((power(&g, elves), g.toughness(elves)), (1, 1));
    assert_eq!((power(&g, serra), g.toughness(serra)), (1, 1));
    assert_eq!((power(&g, own), g.toughness(own)), (2, 1), "yours too");
    let late = put(&mut g, 1, "Grizzly Bears");
    assert_eq!(power(&g, late), 2, "only those there as it resolves");
    turn_of(&mut g, 4, 1);
    assert_eq!((power(&g, serra), power(&g, own)), (4, 5), "until end of turn");
}

/// A changeling is of the chosen type, whichever it is, one that no other creature here has included
/// (CR 702.73a).
#[test]
fn crippling_fear_spares_changelings() {
    let mut g = multi(4);
    let changeling = put(&mut g, 1, "Universal Automaton");
    let elves = put(&mut g, 2, "Llanowar Elves");
    let bears = put(&mut g, 3, "Grizzly Bears");
    let c = hand(&mut g, 0, "Crippling Fear");
    act(&mut g, Action::Cast(c));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    let Some(Decision::ChooseCreatureType { options, .. }) = g.decision.clone() else {
        panic!("{:?}", g.decision);
    };
    // "" is a type that no creature here has by name.
    for (choice, spares_elves) in [("Elf", true), ("", false)] {
        let mut g = g.clone();
        let n = options.iter().position(|s| s == choice).expect("offered");
        act(&mut g, Action::Mode(n as u8));
        settle(&mut g);
        assert_eq!(zone(&g, changeling), Zone::Battlefield, "{choice:?}");
        assert_eq!((power(&g, changeling), g.toughness(changeling)), (1, 1));
        assert_eq!(zone(&g, elves) == Zone::Battlefield, spares_elves, "{choice:?}");
        assert_eq!(zone(&g, bears), Zone::Graveyard, "{choice:?}");
    }
}

#[test]
fn knights_charge_drains_each_opponent_for_each_knight() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        put(&mut g, 0, "Knights' Charge");
        let a = put(&mut g, 0, "Knight of Grace");
        let b = put(&mut g, 0, "Knight of the White Orchid");
        let bears = put(&mut g, 0, "Grizzly Bears");
        attack(&mut g, &[(a, q), (b, 1), (bears, n - 1)]);
        settle(&mut g);
        let mut want = vec![38; n];
        want[0] = 42;
        assert_eq!(life(&g), want, "{n} seats");
        // An opponent's Knight isn't yours.
        let mut g = multi(n);
        put(&mut g, 0, "Knights' Charge");
        let k = put(&mut g, 1, "Knight of Grace");
        turn_of(&mut g, 4, 1);
        attack(&mut g, &[(k, 0)]);
        settle(&mut g);
        assert_eq!(life(&g), vec![40; n]);
    }
}

#[test]
fn knights_charge_returns_your_knights() {
    let mut g = multi(4);
    let charge = put(&mut g, 0, "Knights' Charge");
    let a = graveyard(&mut g, 0, "Knight of Grace");
    let b = graveyard(&mut g, 0, "Highborn Vampire");
    let theirs = graveyard(&mut g, 2, "Knight of Grace");
    let c = graveyard(&mut g, 0, "Order of Sacred Dusk");
    act(&mut g, Action::Activate(charge, 0));
    assert_eq!(zone(&g, charge), Zone::Graveyard, "a cost");
    settle(&mut g);
    for x in [a, c] {
        assert_eq!((zone(&g, x), g.obj(x).controller), (Zone::Battlefield, 0));
    }
    assert_eq!(
        (zone(&g, b), zone(&g, theirs)),
        (Zone::Graveyard, Zone::Graveyard)
    );
}

#[test]
fn thundermaw_hellkite_hits_and_taps_every_opponents_fliers() {
    let mut g = multi(4);
    let serra = put(&mut g, 1, "Serra Angel");
    let small = put(&mut g, 2, "Galerider Sliver"); // 1/1, gives itself flying
    let nighthawk = put(&mut g, 3, "Vampire Nighthawk");
    let bears = put(&mut g, 3, "Grizzly Bears");
    let own = put(&mut g, 0, "Serra Angel");
    for _ in 0..3 {
        put(&mut g, 0, "Mountain"); // for the Bolts
    }
    let c = hand(&mut g, 0, "Thundermaw Hellkite");
    cast_with(&mut g, c, first);
    assert_eq!(zone(&g, small), Zone::Graveyard);
    assert!(g.obj(serra).tapped && g.obj(nighthawk).tapped);
    for x in [bears, own, c] {
        assert!(!g.obj(x).tapped, "{}", g.def_of(x).name);
    }
    // 1 damage each: a Bolt finishes the opponent's Angel, not yours.
    for (x, z) in [(serra, Zone::Graveyard), (own, Zone::Battlefield)] {
        cast_at(&mut g, 0, "Lightning Bolt", &[x]);
        assert_eq!(zone(&g, x), z);
    }
}

#[test]
fn angel_of_glorys_rise_exiles_zombies_and_returns_your_humans() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Carrion Feeder");
    let theirs = put(&mut g, 2, "Hungry Ghoul");
    let bears = put(&mut g, 3, "Grizzly Bears");
    let buried = graveyard(&mut g, 0, "Carrion Feeder");
    let human = graveyard(&mut g, 0, "Avacyn's Pilgrim");
    let knight = graveyard(&mut g, 0, "Knight of Grace");
    let not = graveyard(&mut g, 0, "Llanowar Elves");
    let other = graveyard(&mut g, 2, "Avacyn's Pilgrim");
    let c = hand(&mut g, 0, "Angel of Glory's Rise");
    cast_with(&mut g, c, first);
    for x in [mine, theirs] {
        assert_eq!(zone(&g, x), Zone::Exile);
    }
    for x in [human, knight] {
        assert_eq!((zone(&g, x), g.obj(x).controller), (Zone::Battlefield, 0));
    }
    // Zombie cards elsewhere stay (ruling, 2012-05-01), and so do other players' Humans.
    for x in [buried, not, other] {
        assert_eq!(zone(&g, x), Zone::Graveyard);
    }
    assert_eq!(zone(&g, bears), Zone::Battlefield);
}
