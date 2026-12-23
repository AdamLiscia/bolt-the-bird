//! Cards push 4, lane P2B. Scripts in src/scripts/w4_c_p2b.rs. Helpers copied from w4_c_p2.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::{Chosen, StackKind, MAX_SEATS};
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

#[test]
fn every_lane_w4_c_p2b_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_P2B_SCRIPTED {
        supported(name);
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

/// Attacks seat `q` with `a`, blocked by `b`, and resolves what that triggers.
fn attack_blocked(g: &mut Game, a: ObjId, q: usize, b: ObjId) {
    attack(g, &[(a, q)]);
    advance(g, |g| g.pending == Pending::DeclareBlockers(q));
    act(
        g,
        Action::Block {
            blocker: b,
            attacker: a,
        },
    );
    act(g, Action::FinishBlocks);
    settle(g);
}

/// Casts the Aura `name` of seat `p` on `at`; the Aura.
fn enchant(g: &mut Game, p: usize, name: &str, at: ObjId) -> ObjId {
    let c = hand(g, p, name);
    cast_with(g, c, pick(vec![obj(at)]));
    assert_eq!(g.obj(c).attached_to.map(|a| a.0), Some(at));
    c
}

// ---- Clues ----

#[test]
fn armed_with_proof_makes_clues_equipment() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let c = hand(&mut g, 0, "Armed with Proof");
        cast_with(&mut g, c, first);
        let clues = tokens(&g, 0, "Clue");
        assert_eq!(clues.len(), 2, "investigate twice");
        let equips = |g: &Game, x: ObjId| -> Vec<usize> {
            let l = usable(g, x).into_iter();
            l.filter(|&n| g.activated_of(x, n).sorcery).collect()
        };
        for &x in &clues {
            assert!(g.has_subtype(x, "Equipment") && g.has_subtype(x, "Clue"));
            let e = equips(&g, x);
            assert_eq!(e.len(), 1);
            act(&mut g, Action::Activate(x, e[0]));
            run(&mut g, pick(vec![obj(bears)]));
            assert_eq!(g.obj(x).attached_to.map(|a| a.0), Some(bears), "the Clue itself");
        }
        assert_eq!((power(&g, bears), g.toughness(bears)), (6, 2), "each gives +2/+0");
        // It's still a Clue: {2}, sacrifice it, draw a card.
        let own: Vec<usize> = usable(&g, clues[0])
            .into_iter()
            .filter(|&n| !g.activated_of(clues[0], n).sorcery)
            .collect();
        let before = g.players[0].hand.len();
        act(&mut g, Action::Activate(clues[0], own[0]));
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), before + 1);
        assert_eq!(power(&g, bears), 4);
        // Without the enchantment it's no Equipment, and comes off (CR 704.5n).
        let sage = hand(&mut g, 0, "Reclamation Sage");
        cast_with(&mut g, sage, |g| {
            let l = g.legal_actions();
            let at = Action::Target(obj(c));
            if l.contains(&at) {
                at
            } else {
                yes_or_first(g)
            }
        });
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
        assert!(!g.has_subtype(clues[1], "Equipment"));
        assert_eq!((power(&g, bears), g.obj(clues[1]).attached_to), (2, None));
    }
}

// ---- Myriad ----

#[test]
fn ironwill_forger_gives_a_nonlegendary_creature_myriad_with_your_commander() {
    for n in [2, 4] {
        for commander in [true, false] {
            let mut g = multi(n);
            put(&mut g, 0, "Ironwill Forger");
            let chief = put(&mut g, 0, "Adriana, Captain of the Guard"); // legendary
            if commander {
                g.commanders[0] = Some(chief);
            }
            let fire = put(&mut g, 0, "Fire Elemental");
            let theirs = put(&mut g, 1, "Fire Elemental");
            let mut offered = Vec::new();
            while !matches!(g.pending, Pending::DeclareAttackers(_)) {
                let a = match g.pending {
                    Pending::ChooseTarget(_) => {
                        offered = object_targets(&g);
                        Action::Target(obj(fire))
                    }
                    _ => Action::PassPriority,
                };
                act(&mut g, a);
            }
            let given = u8::from(commander);
            assert_eq!(g.def_of(fire).mana_ext.myriad, given);
            assert_eq!(offered.contains(&fire), commander);
            assert!(
                !offered.contains(&chief) && !offered.contains(&theirs),
                "{offered:?}"
            );
            attack(&mut g, &[(fire, far(n))]);
            run(&mut g, yes_or_first);
            // One copy for each opponent other than the defending player.
            let copies = if commander { n - 2 } else { 0 };
            assert_eq!(tokens(&g, 0, "Fire Elemental").len(), copies);
            finish_combat(&mut g);
            assert!(
                tokens(&g, 0, "Fire Elemental").is_empty(),
                "exiled at end of combat"
            );
            turn_of(&mut g, 4, 1);
            assert_eq!(g.def_of(fire).mana_ext.myriad, 0, "until end of turn");
        }
    }
}

// ---- Auras and Equipment ----

#[test]
fn idolized_grows_a_creature_that_attacks_alone() {
    for n in [2, 4] {
        let mut g = multi(n);
        let fire = put(&mut g, 0, "Fire Elemental");
        let lions = put(&mut g, 0, "Savannah Lions");
        put(&mut g, far(n), "Memnite");
        enchant(&mut g, 0, "Idolized", fire);
        let mut two = g.clone();
        attack(&mut g, &[(fire, far(n))]);
        settle(&mut g);
        // The Elemental, the Lions and the Aura; no lands, and nothing of an opponent's.
        assert_eq!((power(&g, fire), g.toughness(fire)), (8, 7));
        finish_combat(&mut g);
        turn_of(&mut g, 4, 1);
        assert_eq!(power(&g, fire), 5, "until end of turn");
        attack(&mut two, &[(fire, far(n)), (lions, n - 1)]);
        settle(&mut two);
        assert_eq!(power(&two, fire), 5, "not alone");
    }
}

#[test]
fn idolized_counts_the_permanents_of_the_creatures_controller() {
    for n in [2, 4] {
        let q = 1;
        let mut g = multi(n);
        let theirs = put(&mut g, q, "Fire Elemental");
        put(&mut g, q, "Memnite");
        for _ in 0..3 {
            put(&mut g, 0, "Memnite");
        }
        enchant(&mut g, 0, "Idolized", theirs);
        turn_of(&mut g, 4, q);
        attack(&mut g, &[(theirs, 0)]);
        settle(&mut g);
        assert_eq!(power(&g, theirs), 7, "their two nonland permanents (CR 109.5)");
    }
}

#[test]
fn power_fist_gives_trample_and_counters_for_the_damage() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let fist = put(&mut g, 0, "Power Fist");
        let l = usable(&g, fist);
        assert_eq!(l.len(), 1);
        act(&mut g, Action::Activate(fist, l[0]));
        run(&mut g, pick(vec![obj(bears)]));
        assert!(g.keywords(bears).has(Keywords::TRAMPLE));
        attack(&mut g, &[(bears, q)]);
        finish_combat(&mut g);
        assert_eq!(life(&g)[q], 38);
        assert_eq!(g.obj(bears).counters, 2, "that many");
        assert_eq!(g.obj(fist).counters, 0);
    }
}

#[test]
fn sticky_fingers_makes_treasure_for_the_creatures_controller() {
    for n in [2, 4] {
        // Your creature, and one of an opponent's.
        for p in [0, 1] {
            let mut g = multi(n);
            let bears = put(&mut g, p, "Grizzly Bears");
            enchant(&mut g, 0, "Sticky Fingers", bears);
            assert!(g.keywords(bears).has(Keywords::MENACE));
            if p == 1 {
                turn_of(&mut g, 4, 1);
            }
            let q = if p == 1 { 0 } else { far(n) };
            attack(&mut g, &[(bears, q)]);
            finish_combat(&mut g);
            assert_eq!(life(&g)[q], 38);
            assert_eq!(tokens(&g, p, "Treasure").len(), 1);
            assert_eq!(
                tokens(&g, 1 - p, "Treasure").len(),
                0,
                "the creature's controller (CR 109.5)"
            );
            // The Aura's controller draws as it dies.
            until_priority(&mut g, 0);
            let before = g.players[0].hand.len();
            cast_at(&mut g, 0, "Lightning Bolt", &[bears]);
            assert_eq!(g.obj(bears).zone, Zone::Graveyard);
            assert_eq!(g.players[0].hand.len(), before + 1);
        }
    }
}

#[test]
fn verdant_embrace_makes_a_saproling_each_upkeep() {
    for n in [2, 4] {
        for p in [0, 1] {
            let mut g = multi(n);
            let bears = put(&mut g, p, "Grizzly Bears");
            let aura = enchant(&mut g, 0, "Verdant Embrace", bears);
            assert_eq!((power(&g, bears), g.toughness(bears)), (5, 5));
            turn_of(&mut g, 4, 1);
            assert_eq!(tokens(&g, p, "Saproling").len(), 1);
            turn_of(&mut g, 5, 2 % n);
            let made = tokens(&g, p, "Saproling");
            assert_eq!(made.len(), 2, "each player's upkeep");
            assert_eq!((power(&g, made[0]), g.toughness(made[0])), (1, 1));
            assert!(
                tokens(&g, 1 - p, "Saproling").is_empty(),
                "the creature's controller"
            );
            assert_eq!(g.obj(aura).zone, Zone::Battlefield);
        }
    }
}

// ---- Afflict ----

#[test]
fn cyberman_patrol_gives_artifact_creatures_afflict() {
    for n in [2, 4] {
        let q = far(n);
        for (name, lost) in [("Cyberman Patrol", 3), ("Memnite", 3), ("Grizzly Bears", 0)] {
            let mut g = multi(n);
            let patrol = put(&mut g, 0, "Cyberman Patrol");
            let a = if name == "Cyberman Patrol" {
                patrol
            } else {
                put(&mut g, 0, name)
            };
            let wall = put(&mut g, q, "Fire Elemental");
            let theirs = put(&mut g, q, "Ornithopter");
            assert!(g.def_of(theirs).triggers.is_empty(), "you control");
            attack_blocked(&mut g, a, q, wall);
            let mut want = vec![40; n];
            want[q] -= lost;
            assert_eq!(life(&g), want, "{name}: the defending player");
        }
        // Not blocked: only the damage.
        let mut g = multi(n);
        let patrol = put(&mut g, 0, "Cyberman Patrol");
        attack(&mut g, &[(patrol, q)]);
        finish_combat(&mut g);
        assert_eq!(life(&g)[q], 38);
    }
}

// ---- Slivers ----

#[test]
fn clot_sliver_lets_every_sliver_regenerate() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let clot = put(&mut g, 0, "Clot Sliver");
        let theirs = put(&mut g, q, "Galerider Sliver");
        let bears = put(&mut g, 0, "Grizzly Bears");
        assert!(usable(&g, bears).is_empty());
        until_priority(&mut g, q);
        let l = usable(&g, theirs);
        assert_eq!(l.len(), 1, "theirs to activate (CR 109.5)");
        act(&mut g, Action::Activate(theirs, l[0]));
        settle(&mut g);
        until_priority(&mut g, 0);
        cast_at(&mut g, 0, "Lightning Bolt", &[theirs]);
        assert_eq!(g.obj(theirs).zone, Zone::Battlefield, "regenerated");
        assert!(g.obj(theirs).tapped);
        cast_at(&mut g, 0, "Lightning Bolt", &[theirs]);
        assert_eq!(g.obj(theirs).zone, Zone::Graveyard, "once");
        assert_eq!(usable(&g, clot).len(), 1);
    }
}

#[test]
fn constricting_sliver_exiles_until_each_sliver_leaves() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let fire = put(&mut g, q, "Fire Elemental");
        let bears = put(&mut g, q, "Grizzly Bears");
        let lions = put(&mut g, 0, "Savannah Lions");
        let choose = |want: ObjId| {
            move |g: &Game| {
                let l = g.legal_actions();
                let at = Action::Target(obj(want));
                assert!(!l.contains(&Action::Target(obj(lions))), "an opponent's");
                if l.contains(&at) {
                    at
                } else {
                    yes_or_first(g)
                }
            }
        };
        // Itself, as it enters.
        let c = hand(&mut g, 0, "Constricting Sliver");
        cast_with(&mut g, c, choose(fire));
        assert_eq!(g.obj(fire).zone, Zone::Exile);
        // Another Sliver: until that one leaves.
        let other = hand(&mut g, 0, "Galerider Sliver");
        cast_with(&mut g, other, choose(bears));
        assert_eq!(g.obj(bears).zone, Zone::Exile);
        cast_at(&mut g, 0, "Lightning Bolt", &[other]);
        assert_eq!(
            (g.obj(bears).zone, g.obj(bears).controller),
            (Zone::Battlefield, q)
        );
        assert_eq!(g.obj(fire).zone, Zone::Exile);
        // "You may".
        let other = hand(&mut g, 0, "Galerider Sliver");
        cast_with(&mut g, other, |g: &Game| {
            let l = g.legal_actions();
            if l.contains(&Action::No) {
                Action::No
            } else {
                l[0]
            }
        });
        assert_eq!(g.obj(bears).zone, Zone::Battlefield);
        cast_at(&mut g, 0, "Lightning Bolt", &[c]);
        assert_eq!(g.obj(fire).zone, Zone::Battlefield);
        // Not a Sliver: nothing.
        let ape = hand(&mut g, 0, "Grizzly Bears");
        cast_with(&mut g, ape, first);
        assert_eq!(g.obj(fire).zone, Zone::Battlefield);
    }
}

#[test]
fn firewake_sliver_gives_haste_and_a_sacrifice_for_a_pump() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let fire = put(&mut g, 0, "Firewake Sliver");
        let theirs = put(&mut g, q, "Galerider Sliver");
        let bears = put(&mut g, 0, "Grizzly Bears");
        assert!([fire, theirs].iter().all(|&x| g.keywords(x).has(Keywords::HASTE)));
        assert!(!g.keywords(bears).has(Keywords::HASTE));
        let other = hand(&mut g, 0, "Galerider Sliver");
        cast_with(&mut g, other, first);
        let l = usable(&g, other);
        assert_eq!(l.len(), 1);
        act(&mut g, Action::Activate(other, l[0]));
        assert!(!object_targets(&g).contains(&bears), "a Sliver creature");
        run(&mut g, pick(vec![obj(fire)]));
        assert_eq!(g.obj(other).zone, Zone::Graveyard, "sacrificed");
        assert_eq!((power(&g, fire), g.toughness(fire)), (3, 3));
        until_priority(&mut g, q);
        assert_eq!(usable(&g, theirs).len(), 1, "theirs to activate");
        turn_of(&mut g, 4, 1);
        assert_eq!(power(&g, fire), 1, "until end of turn");
    }
}

#[test]
fn lavabelly_sliver_pings_as_each_sliver_enters() {
    for n in [2, 4] {
        let q = far(n);
        let at = || pick(vec![Target::Player(q)]);
        let mut g = multi(n);
        let c = hand(&mut g, 0, "Lavabelly Sliver");
        cast_with(&mut g, c, at());
        assert_eq!((life(&g)[0], life(&g)[q]), (41, 39), "itself");
        let other = hand(&mut g, 0, "Galerider Sliver");
        cast_with(&mut g, other, at());
        assert_eq!((life(&g)[0], life(&g)[q]), (42, 38));
        let bears = hand(&mut g, 0, "Grizzly Bears");
        cast_with(&mut g, bears, first);
        assert_eq!((life(&g)[0], life(&g)[q]), (42, 38));
        // An opponent's Sliver has nothing from yours.
        let theirs = put(&mut g, q, "Galerider Sliver");
        assert!(g.def_of(theirs).triggers.is_empty());
    }
}

#[test]
fn lazotep_sliver_gives_afflict_and_amasses_slivers() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let lazotep = put(&mut g, 0, "Lazotep Sliver");
        let galerider = put(&mut g, 0, "Galerider Sliver");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, q, "Galerider Sliver");
        cast_at(&mut g, 0, "Lightning Bolt", &[bears]);
        cast_at(&mut g, 0, "Lightning Bolt", &[theirs]);
        assert!(
            tokens(&g, 0, "Sliver Army").is_empty(),
            "not a Sliver, and not yours"
        );
        cast_at(&mut g, 0, "Lightning Bolt", &[galerider]);
        let army = tokens(&g, 0, "Sliver Army");
        assert_eq!(army.len(), 1);
        let army = army[0];
        assert_eq!((g.def_of(army).power, g.obj(army).counters), (0, 2));
        assert!(g.has_subtype(army, "Sliver") && g.has_subtype(army, "Army"));
        assert_eq!(g.def_of(army).colors, [false, false, true, false, false]);
        // A token Sliver doesn't count.
        let mut h = g.clone();
        cast_at(&mut h, 0, "Lightning Bolt", &[army]);
        assert!(tokens(&h, 0, "Sliver Army").is_empty());
        // Itself does, and the Army grows.
        let mut h = g.clone();
        cast_at(&mut h, 0, "Murder", &[lazotep]);
        assert_eq!(h.obj(lazotep).zone, Zone::Graveyard);
        assert_eq!((tokens(&h, 0, "Sliver Army").len(), h.obj(army).counters), (1, 4));
        // Afflict 2.
        let wall = put(&mut g, q, "Fire Elemental");
        attack_blocked(&mut g, lazotep, q, wall);
        let mut want = vec![40; n];
        want[q] -= 2;
        assert_eq!(life(&g), want);
    }
}

// ---- Slivers that enter together (CR 603.6a) ----

/// Seat 0 casts Living Death with `mine` in its graveyard, in this order, and `theirs` in seat `q`'s.
fn living_death(g: &mut Game, mine: &[&str], q: usize, theirs: &[&str], f: impl FnMut(&Game) -> Action) {
    for name in mine {
        graveyard(g, 0, name);
    }
    for name in theirs {
        graveyard(g, q, name);
    }
    let c = hand(g, 0, "Living Death");
    cast_with(g, c, f);
}

/// Yes, then the first of `want` still offered, else the first legal action.
fn yes_and(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut at = pick(want);
    move |g: &Game| {
        if can(g, Action::Yes) {
            Action::Yes
        } else {
            at(g)
        }
    }
}

#[test]
fn slivers_that_enter_with_lavabelly_all_trigger() {
    for n in [2, 4] {
        let q = far(n);
        let at = || pick(vec![Target::Player(q)]);
        // Before it, after it, and on both sides of it.
        for (mine, hits) in [
            (vec!["Galerider Sliver", "Lavabelly Sliver"], 2),
            (vec!["Lavabelly Sliver", "Galerider Sliver"], 2),
            (vec!["Galerider Sliver", "Lavabelly Sliver", "Clot Sliver"], 3),
            (vec!["Grizzly Bears", "Lavabelly Sliver"], 1),
            // Each gives it to both.
            (vec!["Lavabelly Sliver", "Lavabelly Sliver"], 4),
            (vec!["Galerider Sliver", "Clot Sliver"], 0),
        ] {
            let mut g = multi(n);
            // An opponent's Sliver has nothing from yours.
            living_death(&mut g, &mine, q, &["Galerider Sliver"], at());
            assert_eq!(named(&g, q, "Galerider Sliver").len(), 1);
            let mut want = vec![40; n];
            want[0] += hits;
            want[q] -= hits;
            assert_eq!(life(&g), want, "{mine:?}");
        }
    }
}

#[test]
fn a_sliver_that_enters_before_constricting_sliver_exiles_too() {
    for n in [2, 4] {
        let q = far(n);
        for mine in [
            ["Galerider Sliver", "Constricting Sliver"],
            ["Constricting Sliver", "Galerider Sliver"],
        ] {
            let mut g = multi(n);
            let theirs = ["Fire Elemental", "Grizzly Bears", "Savannah Lions"];
            living_death(&mut g, &mine, q, &theirs, |g: &Game| {
                if can(g, Action::Yes) {
                    return Action::Yes;
                }
                // Not what the other trigger already aims at.
                let taken = |x: ObjId| {
                    let mut at = g.items.iter().flat_map(|i| i.targets.iter());
                    at.any(|t| matches!(t, Chosen::Object(y, _) if *y == x))
                };
                let new = object_targets(g).into_iter().find(|&x| !taken(x));
                new.map_or_else(|| first(g), |x| Action::Target(obj(x)))
            });
            let left: usize = theirs.iter().map(|x| named(&g, q, x).len()).sum();
            assert_eq!(left, 1, "{mine:?}: one each");
            // Each until its own Sliver leaves.
            let galerider = named(&g, 0, "Galerider Sliver")[0];
            cast_at(&mut g, 0, "Lightning Bolt", &[galerider]);
            let left: usize = theirs.iter().map(|x| named(&g, q, x).len()).sum();
            assert_eq!(left, 2);
        }
    }
}

#[test]
fn what_stops_or_repeats_enters_triggers_does_so_for_slivers_that_enter_together() {
    for n in [2, 4] {
        let q = far(n);
        for (name, hits) in [("Panharmonicon", 4), ("Torpor Orb", 0)] {
            let mut g = multi(n);
            put(&mut g, 0, name);
            let mine = ["Galerider Sliver", "Lavabelly Sliver"];
            living_death(&mut g, &mine, q, &[], pick(vec![Target::Player(q)]));
            assert_eq!((life(&g)[0], life(&g)[q]), (40 + hits, 40 - hits), "{name}");
        }
    }
}

// ---- A permanent that left and came back is a new object (CR 400.7) ----

/// Passes until seat 0 has priority with an ability on the stack; `f` chooses its targets.
fn until_triggered(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    let waiting = |g: &Game| {
        let ability = g.items.iter().any(|i| i.kind != StackKind::Spell);
        ability && g.pending == Pending::Priority(0)
    };
    while !waiting(g) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) => f(g),
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

/// Seat 0 casts Cloudshift on its creature `at`; everything resolves, with `f` for the rest.
fn blink(g: &mut Game, at: ObjId, f: impl FnMut(&Game) -> Action) {
    let c = hand(g, 0, "Cloudshift");
    act(g, Action::Cast(c));
    act(g, Action::Target(obj(at)));
    run(g, f);
    assert_eq!(g.obj(at).zone, Zone::Battlefield);
}

#[test]
fn a_blinked_slivers_old_trigger_exiles_nothing() {
    for n in [2, 4] {
        let q = far(n);
        // Another Sliver, and Constricting Sliver itself.
        for name in ["Galerider Sliver", "Constricting Sliver"] {
            let mut g = multi(n);
            if name == "Galerider Sliver" {
                put(&mut g, 0, "Constricting Sliver");
            }
            let fire = put(&mut g, q, "Fire Elemental");
            let bears = put(&mut g, q, "Grizzly Bears");
            let c = hand(&mut g, 0, name);
            act(&mut g, Action::Cast(c));
            until_triggered(&mut g, yes_and(vec![obj(fire)]));
            let mut same = g.clone();
            blink(&mut g, c, yes_and(vec![obj(bears)]));
            let zones = |g: &Game| (g.obj(fire).zone, g.obj(bears).zone);
            assert_eq!(
                zones(&g),
                (Zone::Battlefield, Zone::Exile),
                "{name}: only the new one's (CR 610.3b)"
            );
            cast_at(&mut g, 0, "Murder", &[c]);
            assert_eq!(zones(&g), (Zone::Battlefield, Zone::Battlefield));
            // Not blinked.
            run(&mut same, yes_or_first);
            assert_eq!(zones(&same), (Zone::Exile, Zone::Battlefield));
        }
    }
}

/// Seat 0's Power Fist on its creature `at`.
fn fisted(g: &mut Game, at: ObjId) {
    let fist = put(g, 0, "Power Fist");
    let l = usable(g, fist);
    act(g, Action::Activate(fist, l[0]));
    run(g, pick(vec![obj(at)]));
    assert_eq!(g.obj(fist).attached_to.map(|a| a.0), Some(at));
}

/// bugs60 63a97f09 (game/w4c_bugs28.rs) does this for every card with `Effect::CountersSelfAmount`.
#[test]
#[ignore = "needs bugs60"]
fn power_fist_puts_no_counters_on_a_creature_that_was_blinked() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        fisted(&mut g, bears);
        attack(&mut g, &[(bears, far(n))]);
        until_triggered(&mut g, first);
        assert_eq!(life(&g)[far(n)], 38);
        blink(&mut g, bears, first);
        assert_eq!(g.obj(bears).counters, 0);
    }
}

/// bugs60 63a97f09 (game/w4c_bugs28.rs) does this for every card with `Effect::RegenerateSelf`.
#[test]
#[ignore = "needs bugs60"]
fn clot_sliver_doesnt_shield_a_sliver_that_was_blinked() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Clot Sliver");
        let other = put(&mut g, 0, "Galerider Sliver");
        let l = usable(&g, other);
        act(&mut g, Action::Activate(other, l[0]));
        until_triggered(&mut g, first);
        blink(&mut g, other, first);
        cast_at(&mut g, 0, "Lightning Bolt", &[other]);
        assert_eq!(g.obj(other).zone, Zone::Graveyard);
    }
}

// ---- What the other tests leave open ----

/// Afflict with the attacker killed in response: still the player it was attacking (CR 508.5).
fn afflict_after_the_attacker_died(n: usize) {
    let q = far(n);
    for (giver, name, lost) in [
        ("Cyberman Patrol", "Memnite", 3),
        ("Lazotep Sliver", "Galerider Sliver", 2),
    ] {
        let mut g = multi(n);
        put(&mut g, 0, giver);
        let a = put(&mut g, 0, name);
        let wall = put(&mut g, q, "Fire Elemental");
        attack(&mut g, &[(a, q)]);
        advance(&mut g, |g| g.pending == Pending::DeclareBlockers(q));
        act(
            &mut g,
            Action::Block {
                blocker: wall,
                attacker: a,
            },
        );
        act(&mut g, Action::FinishBlocks);
        until_triggered(&mut g, first);
        cast_at(&mut g, 0, "Lightning Bolt", &[a]);
        assert_eq!(g.obj(a).zone, Zone::Graveyard);
        let mut want = vec![40; n];
        want[q] -= lost;
        assert_eq!(life(&g), want, "{giver}");
    }
}

#[test]
fn afflict_after_the_attacker_died_with_two_players() {
    afflict_after_the_attacker_died(2);
}

/// bugs102 notes the attacked player on every "becomes blocked" trigger.
#[test]
#[ignore = "needs bugs102"]
fn afflict_after_the_attacker_died_with_four_players() {
    afflict_after_the_attacker_died(4);
}

#[test]
fn ironwill_forger_checks_for_the_commander_again_as_it_resolves() {
    for n in [2, 4] {
        for dies in [true, false] {
            let mut g = multi(n);
            put(&mut g, 0, "Ironwill Forger");
            let chief = put(&mut g, 0, "Adriana, Captain of the Guard");
            g.commanders[0] = Some(chief);
            let fire = put(&mut g, 0, "Fire Elemental");
            until_triggered(&mut g, pick(vec![obj(fire)]));
            if dies {
                cast_at(&mut g, 0, "Murder", &[chief]);
                assert_ne!(g.obj(chief).zone, Zone::Battlefield);
            } else {
                settle(&mut g);
            }
            // CR 603.4: "if you control your commander" is checked again.
            assert_eq!(g.def_of(fire).mana_ext.myriad, u8::from(!dies));
        }
    }
}

#[test]
fn power_fist_counts_only_the_damage_that_tramples_over() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let fire = put(&mut g, 0, "Fire Elemental");
        let bears = put(&mut g, q, "Grizzly Bears");
        fisted(&mut g, fire);
        attack_blocked(&mut g, fire, q, bears);
        finish_combat(&mut g);
        assert_eq!(g.obj(bears).zone, Zone::Graveyard);
        assert_eq!(
            (life(&g)[q], g.obj(fire).counters),
            (37, 3),
            "5, less the 2 for the Bears"
        );
    }
}

#[test]
fn lavabelly_sliver_can_hit_a_planeswalker_but_no_creature() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Lavabelly Sliver");
        let bears = put(&mut g, far(n), "Grizzly Bears");
        let jace = put(&mut g, far(n), "Jace Beleren");
        g.objects[jace.0 as usize].loyalty = 3;
        let c = hand(&mut g, 0, "Galerider Sliver");
        let mut offered = Vec::new();
        cast_with(&mut g, c, |g: &Game| {
            offered = object_targets(g);
            assert!(!offered.contains(&bears) && !offered.contains(&c));
            for p in 0..n {
                assert!(can(g, Action::Target(Target::Player(p))), "any player");
            }
            Action::Target(obj(jace))
        });
        assert_eq!(offered, vec![jace]);
        assert_eq!(g.obj(jace).loyalty, 2);
        let mut want = vec![40; n];
        want[0] += 1;
        assert_eq!(life(&g), want);
    }
}

// ---- Without these cards ----

#[test]
fn a_game_without_these_cards_leaves_the_other_lanes_off() {
    let mut g = multi(4);
    let adriana = put(&mut g, 0, "Adriana, Captain of the Guard"); // gives an ordinary trigger
    attack(&mut g, &[(adriana, 2)]);
    finish_combat(&mut g);
    assert!(!g.w4cat.on && !g.w4p1.on);
    put(&mut g, 0, "Idolized");
    assert!(g.w4cat.on, "a trigger of lane atktrig, given to others");
}
