//! Cards push 4, lane C_P2. Scripts in src/scripts/w4_c_p2.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

#[test]
fn every_lane_w4_c_p2_card_is_supported() {
    // Parked. "Has all activated abilities of ..." takes mana abilities too, and most of those are fields of
    // the card's own definition (an amount, a condition, a cost, a limit on what it pays for), not
    // abilities another object can be given.
    // Marvin, Murderous Mimic: [needs:other] borrowing other creatures' mana abilities
    // Thranduil, the Elvenking: [needs:other] borrowing the mana abilities of Elf cards in your graveyard
    // Steward of the Harvest: [needs:other] borrowing the exiled lands' mana abilities
    // Dark Impostor: [needs:other] borrowing the exiled creatures' mana abilities
    // Drana and Linvala: [needs:other] borrowing opponents' creatures' mana abilities; mana of any color for borrowed abilities; stopping opponents' creatures' activated abilities
    for name in bolt_cards::scripts::W4_C_P2_SCRIPTED {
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

// ---- Melee ----

#[test]
fn adriana_and_titania_give_melee_to_the_others() {
    for n in [2, 4] {
        let mut g = multi(n);
        let adriana = put(&mut g, 0, "Adriana, Captain of the Guard");
        let elemental = put(&mut g, 0, "Fire Elemental");
        let theirs = put(&mut g, far(n), "Fire Elemental");
        attack(&mut g, &[(adriana, far(n)), (elemental, n - 1)]);
        settle(&mut g);
        // Each opponent attacked: one with two players, seats 2 and 3 with four.
        let k = if n == 2 { 1 } else { 2 };
        assert_eq!((power(&g, adriana), power(&g, elemental)), (4 + k, 5 + k), "{n}");
        assert_eq!(power(&g, theirs), 5);
        finish_combat(&mut g);
        turn_of(&mut g, 4, 1);
        assert_eq!(power(&g, elemental), 5, "until end of turn");

        // Each has its own and the other's: two instances, each triggers (CR 702.121b).
        let mut g = multi(n);
        let adriana = put(&mut g, 0, "Adriana, Captain of the Guard");
        let titania = put(&mut g, 0, "Titania, Proud Pummeler");
        let elemental = put(&mut g, 0, "Fire Elemental");
        attack(
            &mut g,
            &[(adriana, far(n)), (titania, far(n)), (elemental, far(n))],
        );
        settle(&mut g);
        let powers = [adriana, titania, elemental].map(|c| power(&g, c));
        assert_eq!(powers, [6, 5, 7], "{n}");
    }
}

#[test]
fn skyhunter_strike_force_needs_your_commander_for_the_others() {
    for n in [2, 4] {
        for (mine, who) in [(false, 0), (true, 0), (true, 1)] {
            let mut g = multi(n);
            let cat = put(&mut g, 0, "Skyhunter Strike Force");
            let elemental = put(&mut g, 0, "Fire Elemental");
            if mine {
                let c = put(&mut g, who, "Highborn Vampire");
                g.commanders[who] = Some(c);
            }
            attack(&mut g, &[(cat, far(n)), (elemental, far(n))]);
            settle(&mut g);
            let given = mine && who == 0;
            assert_eq!((power(&g, cat), power(&g, elemental)), (3, 5 + given as i32));
        }
    }
}

// ---- Myriad ----

/// Resolves everything, making every myriad copy; the players each was offered for.
fn myriad(g: &mut Game) -> Vec<usize> {
    let mut to = Vec::new();
    run(g, |g| {
        if let Some(Decision::MyriadCopy { to: q, .. }) = g.decision {
            to.push(q);
            return Action::Yes;
        }
        first(g)
    });
    to
}

#[test]
fn legion_loyalty_gives_your_creatures_myriad() {
    let mut g = multi(4);
    put(&mut g, 0, "Legion Loyalty");
    let c = put(&mut g, 0, "Fire Elemental");
    attack(&mut g, &[(c, 2)]);
    assert_eq!(myriad(&mut g), [1, 3]);
    assert_eq!(tokens(&g, 0, "Fire Elemental").len(), 2);
    finish_combat(&mut g);
    assert_eq!(life(&g), [40, 35, 35, 35]);
    assert!(
        tokens(&g, 0, "Fire Elemental").is_empty(),
        "exiled at end of combat"
    );
    // Two of it: two instances (CR 702.116b).
    let mut g = multi(4);
    put(&mut g, 0, "Legion Loyalty");
    put(&mut g, 0, "Legion Loyalty");
    let c = put(&mut g, 0, "Fire Elemental");
    attack(&mut g, &[(c, 2)]);
    assert_eq!(myriad(&mut g).len(), 4);
    // No other opponent with two players, and not for an opponent's creatures.
    let mut g = multi(2);
    put(&mut g, 0, "Legion Loyalty");
    let c = put(&mut g, 0, "Fire Elemental");
    attack(&mut g, &[(c, 1)]);
    assert!(myriad(&mut g).is_empty());
    let mut g = multi(4);
    put(&mut g, 1, "Legion Loyalty");
    let c = put(&mut g, 0, "Fire Elemental");
    attack(&mut g, &[(c, 2)]);
    assert!(myriad(&mut g).is_empty());
}

#[test]
fn mass_of_mysteries_gives_another_elemental_myriad_for_the_turn() {
    let mut g = multi(4);
    let mass = put(&mut g, 0, "Mass of Mysteries");
    let fire = put(&mut g, 0, "Fire Elemental");
    let vampire = put(&mut g, 0, "Highborn Vampire");
    let theirs = put(&mut g, 2, "Fire Elemental");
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
    // With one legal target the engine may not ask.
    assert!(
        offered.is_empty() || offered == [fire],
        "{offered:?} {mass:?} {vampire:?} {theirs:?}"
    );
    attack(&mut g, &[(mass, 2), (fire, 2), (vampire, 2)]);
    assert_eq!(myriad(&mut g), [1, 3], "only the Fire Elemental");
    assert_eq!(tokens(&g, 0, "Fire Elemental").len(), 2);
    finish_combat(&mut g);
    assert_eq!(g.def_of(fire).mana_ext.myriad, 1);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.def_of(fire).mana_ext.myriad, 0, "until end of turn");
}

// ---- Extort, exalted, fabricate ----

#[test]
fn pontiff_of_blight_gives_extort_to_the_others() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Pontiff of Blight");
        put(&mut g, 0, "Fire Elemental");
        put(&mut g, far(n), "Fire Elemental");
        let c = hand(&mut g, 0, "Llanowar Elves");
        cast_with(&mut g, c, yes_or_first);
        let drained = 2; // the Pontiff's and the Elemental's: the Elves weren't there yet
        let mut want = vec![40 - drained; n];
        want[0] = 40 + drained * (n as i32 - 1);
        assert_eq!(life(&g), want);
        // Not paid: nothing.
        let c = hand(&mut g, 0, "Llanowar Elves");
        cast_with(&mut g, c, no_or_first);
        assert_eq!(life(&g), want);
    }
}

#[test]
fn merchant_of_truth_investigates_and_its_clues_are_exalted() {
    for n in [2, 4] {
        let mut g = multi(n);
        let merchant = put(&mut g, 0, "Merchant of Truth");
        let fire = put(&mut g, 0, "Fire Elemental");
        for _ in 0..2 {
            let elves = put(&mut g, 0, "Llanowar Elves");
            cast_at(&mut g, 0, "Lightning Bolt", &[elves]);
        }
        assert_eq!(tokens(&g, 0, "Clue").len(), 2);
        let theirs = put(&mut g, far(n), "Llanowar Elves");
        cast_at(&mut g, 0, "Lightning Bolt", &[theirs]);
        assert_eq!(tokens(&g, 0, "Clue").len(), 2, "a creature you control");
        attack(&mut g, &[(fire, far(n))]);
        settle(&mut g);
        assert_eq!(power(&g, fire), 7, "attacks alone: one for each Clue");
        assert_eq!(power(&g, merchant), 2);
        // Two attackers: no exalted.
        turn_of(&mut g, 3 + n as u32, 0);
        attack(&mut g, &[(fire, far(n)), (merchant, far(n))]);
        settle(&mut g);
        assert_eq!(power(&g, fire), 5);
        // The Merchant is a nontoken creature you control too.
        finish_combat(&mut g);
        cast_at(&mut g, 0, "Go for the Throat", &[merchant]);
        assert_eq!(tokens(&g, 0, "Clue").len(), 3);
    }
}

#[test]
fn merchant_of_truth_doesnt_count_itself_when_its_a_token() {
    let mut g = game2();
    let merchant = put(&mut g, 0, "Merchant of Truth");
    g.objects[merchant.0 as usize].copy_token = true;
    cast_at(&mut g, 0, "Murder", &[merchant]);
    assert!(tokens(&g, 0, "Clue").is_empty());
}

#[test]
fn cayth_gives_fabricate_to_your_other_nontoken_creatures() {
    for counter in [true, false] {
        let mut g = game2();
        put(&mut g, 0, "Cayth, Famed Mechanist");
        let c = hand(&mut g, 0, "Llanowar Elves");
        let mut asked = 0;
        cast_with(&mut g, c, |g| {
            assert!(matches!(g.decision, Some(Decision::Fabricate { n: 1, .. })));
            asked += 1;
            if counter {
                Action::Yes
            } else {
                Action::No
            }
        });
        assert_eq!(asked, 1, "the Servo is a token, so it has none");
        assert_eq!(g.obj(c).counters, counter as i32);
        assert_eq!(tokens(&g, 0, "Servo").len(), !counter as usize);
        // Its own ability: populate, or proliferate.
        let cayth = named(&g, 0, "Cayth, Famed Mechanist")[0];
        let mode = usable(&g, cayth);
        assert_eq!(mode.len(), 2);
        act(&mut g, Action::Activate(cayth, mode[counter as usize]));
        run(&mut g, |g| {
            let l = g.legal_actions();
            l.iter()
                .copied()
                .find(|a| *a == Action::Pick(c))
                .unwrap_or_else(|| yes_or_first(g))
        });
        if counter {
            assert_eq!(g.obj(c).counters, 2, "proliferated");
        } else {
            assert_eq!(tokens(&g, 0, "Servo").len(), 2, "populated");
        }
    }
}

#[test]
fn cayths_own_fabricate_and_an_opponents_creature() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Cayth, Famed Mechanist");
    let mut asked = 0;
    cast_with(&mut g, c, |_| {
        asked += 1;
        Action::Yes
    });
    assert_eq!((asked, g.obj(c).counters), (1, 1));
    turn_of(&mut g, 4, 1);
    let c = hand(&mut g, 1, "Llanowar Elves");
    act(&mut g, Action::Cast(c));
    run(&mut g, |_| panic!("no fabricate for them"));
}

// ---- Slivers ----

#[test]
fn necrotic_sliver_gives_it_to_everyones_slivers() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let necrotic = put(&mut g, 0, "Necrotic Sliver");
        let theirs = put(&mut g, q, "Galerider Sliver");
        let fire = put(&mut g, 0, "Fire Elemental");
        assert_eq!(usable(&g, necrotic), [0]);
        assert!(usable(&g, fire).is_empty());
        assert!(usable(&g, theirs).is_empty(), "not yours to activate");
        until_priority(&mut g, q);
        let l = usable(&g, theirs);
        assert_eq!(l.len(), 1, "theirs to activate (CR 109.5)");
        act(&mut g, Action::Activate(theirs, l[0]));
        run(&mut g, pick(vec![obj(necrotic)]));
        assert_eq!(g.obj(theirs).zone, Zone::Graveyard, "sacrificed");
        assert_eq!(g.obj(necrotic).zone, Zone::Graveyard, "destroyed");
    }
}

#[test]
fn crypt_sliver_regenerates_a_sliver() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let crypt = put(&mut g, 0, "Crypt Sliver");
        let theirs = put(&mut g, q, "Galerider Sliver");
        put(&mut g, 0, "Fire Elemental");
        assert_eq!(usable(&g, crypt), [0]);
        until_priority(&mut g, q);
        let l = usable(&g, theirs);
        act(&mut g, Action::Activate(theirs, l[0]));
        assert_eq!(object_targets(&g).len(), 2, "either Sliver, nothing else");
        act(&mut g, Action::Target(obj(crypt)));
        settle(&mut g);
        assert!(g.obj(theirs).tapped);
        until_priority(&mut g, 0);
        cast_at(&mut g, 0, "Lightning Bolt", &[crypt]);
        assert_eq!(g.obj(crypt).zone, Zone::Battlefield, "regenerated");
        assert!(g.obj(crypt).tapped);
        cast_at(&mut g, 0, "Lightning Bolt", &[theirs]);
        assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    }
}

#[test]
fn hibernation_sliver_returns_a_sliver_for_two_life() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let mine = put(&mut g, 0, "Hibernation Sliver");
        let theirs = put(&mut g, q, "Galerider Sliver");
        until_priority(&mut g, q);
        let l = usable(&g, theirs);
        act(&mut g, Action::Activate(theirs, l[0]));
        assert_eq!(life(&g)[q], 38);
        settle(&mut g);
        assert_eq!(g.obj(theirs).zone, Zone::Hand);
        assert!(g.players[q].hand.contains(&theirs), "its owner's");
        until_priority(&mut g, 0);
        act(&mut g, Action::Activate(mine, 0));
        settle(&mut g);
        assert_eq!((g.obj(mine).zone, life(&g)[0]), (Zone::Hand, 38));
    }
}

// ---- Cards in hand ----

#[test]
fn rhet_tomb_mystic_gives_creature_cards_cycling() {
    let mut g = game2();
    let fire = hand(&mut g, 0, "Fire Elemental");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let theirs = hand(&mut g, 1, "Fire Elemental");
    assert!(usable(&g, fire).is_empty());
    let mystic = put(&mut g, 0, "Rhet-Tomb Mystic");
    let l = usable(&g, fire);
    assert_eq!(l.len(), 1);
    assert!(usable(&g, bolt).is_empty(), "creature cards");
    let n = g.players[0].hand.len();
    act(&mut g, Action::Activate(fire, l[0]));
    assert_eq!(g.obj(fire).zone, Zone::Graveyard, "discarded as the cost");
    let bolted = g.clone();
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), n, "one card for one card");
    // The Mystic leaving doesn't matter to one already cycled.
    let mut g = bolted;
    cast_at(&mut g, 0, "Lightning Bolt", &[mystic]);
    assert_eq!(g.players[0].hand.len(), n);
    let again = hand(&mut g, 0, "Fire Elemental");
    assert!(usable(&g, again).is_empty(), "the Mystic is gone");
    until_priority(&mut g, 1);
    assert!(usable(&g, theirs).is_empty());
}

#[test]
fn tectonic_reformation_gives_land_cards_cycling_and_has_its_own() {
    let mut g = game2();
    let own = hand(&mut g, 0, "Tectonic Reformation");
    let forest = hand(&mut g, 0, "Forest");
    let fire = hand(&mut g, 0, "Fire Elemental");
    assert_eq!(usable(&g, own), [0]);
    assert!(usable(&g, forest).is_empty());
    act(&mut g, Action::Activate(own, 0));
    settle(&mut g);
    assert_eq!(g.obj(own).zone, Zone::Graveyard);
    put(&mut g, 0, "Tectonic Reformation");
    let l = usable(&g, forest);
    assert_eq!(l.len(), 1);
    assert!(usable(&g, fire).is_empty(), "land cards");
    let n = g.players[0].hand.len();
    act(&mut g, Action::Activate(forest, l[0]));
    settle(&mut g);
    assert_eq!(g.obj(forest).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), n);
}

// ---- Others ----

#[test]
fn folk_hero_draws_once_each_turn_for_a_shared_type() {
    let mut g = game2();
    put(&mut g, 0, "Folk Hero");
    let c = put(&mut g, 0, "Fire Elemental");
    put(&mut g, 0, "Fire Elemental"); // not a commander: it has no such ability
    g.commanders[0] = Some(c);
    let hand_after = |g: &mut Game, name: &str| {
        let before = g.players[0].hand.len();
        let card = hand(g, 0, name);
        cast_with(g, card, first);
        g.players[0].hand.len() - before
    };
    assert_eq!(hand_after(&mut g, "Llanowar Elves"), 0, "an Elf Druid");
    assert_eq!(hand_after(&mut g, "Risen Reef"), 1, "an Elemental");
    let card = hand(&mut g, 0, "Risen Reef");
    act(&mut g, Action::Cast(card));
    assert!(
        g.triggered.is_empty() && g.items.len() == 1,
        "only once each turn"
    );
}

#[test]
fn folk_hero_is_for_commanders_you_own_whoever_controls_them() {
    let mut g = multi(4);
    put(&mut g, 0, "Folk Hero");
    let c = put(&mut g, 0, "Fire Elemental");
    g.commanders[0] = Some(c);
    let theirs = put(&mut g, 1, "Fire Elemental");
    g.commanders[1] = Some(theirs);
    assert_eq!(g.def_of(c).triggers.len(), 1);
    assert!(g.def_of(theirs).triggers.is_empty(), "you own");
}

#[test]
fn primal_odin_makes_the_damaged_player_lose() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let c = hand(&mut g, 0, "Summon: Primal Odin");
        let victim = put(&mut g, q, "Fire Elemental");
        cast_with(&mut g, c, pick(vec![obj(victim)]));
        assert_eq!(g.obj(victim).zone, Zone::Graveyard, "I");
        // Not yet on the first turn (and it can't attack).
        turn_of(&mut g, 3 + n as u32, 0);
        settle(&mut g);
        assert_eq!(
            g.def_of(c).triggers.last().map(|t| t.when),
            Some(When::DealsCombatDamageToPlayer)
        );
        attack(&mut g, &[(c, q)]);
        let mut guard = 0;
        while !g.players[q].lost && g.result.is_none() {
            guard += 1;
            assert!(guard < 200, "{:?}", g.pending);
            let a = match g.pending {
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::Priority(_) => Action::PassPriority,
                _ => first(&g),
            };
            act(&mut g, a);
        }
        assert_eq!(g.players[q].life, 35, "not from the damage");
        if n == 4 {
            assert!(g.result.is_none(), "the others play on");
            assert!(!g.players[1].lost && !g.players[3].lost);
        } else {
            assert!(g.result.is_some());
        }
    }
}

#[test]
fn primal_odin_iii_and_a_player_who_cant_lose() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Summon: Primal Odin");
    put(&mut g, 2, "Platinum Angel");
    let other = put(&mut g, 1, "Fire Elemental");
    cast_with(&mut g, c, pick(vec![obj(other)]));
    turn_of(&mut g, 7, 0);
    settle(&mut g);
    attack(&mut g, &[(c, 2)]);
    finish_combat(&mut g);
    assert!(!g.players[2].lost, "Platinum Angel");
    assert_eq!(life(&g), [40, 40, 35, 40]);
    let n = g.players[0].hand.len().min(7); // the cleanup step discards to seven (CR 514.1)
    turn_of(&mut g, 11, 0);
    settle(&mut g);
    assert_eq!(life(&g), [38, 38, 33, 38], "III");
    assert_eq!(g.players[0].hand.len(), n + 3, "the draw step and two");
    assert_eq!(g.obj(c).zone, Zone::Graveyard, "sacrificed after III");
}

#[test]
fn song_of_freyalise_gives_mana_until_your_next_turn_then_grows() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Song of Freyalise");
    let fire = put(&mut g, 0, "Fire Elemental");
    let theirs = put(&mut g, 2, "Fire Elemental");
    let of = |g: &Game, p: usize, c: ObjId| {
        g.mana_sources(p)
            .into_iter()
            .filter(|s| s.0 == c)
            .map(|s| s.1.colors)
            .collect::<Vec<_>>()
    };
    assert!(of(&g, 0, fire).is_empty());
    cast_with(&mut g, c, first);
    assert_eq!(of(&g, 0, fire), [[true; 5]]);
    assert!(of(&g, 2, theirs).is_empty());
    turn_of(&mut g, 5, 2);
    assert_eq!(of(&g, 0, fire), [[true; 5]], "still, on seat 2's turn");
    // Over as your turn begins; chapter II gives it again, for creatures there now.
    advance(&mut g, |g| g.active == 0);
    assert!(of(&g, 0, fire).is_empty());
    turn_of(&mut g, 7, 0);
    settle(&mut g);
    assert_eq!(of(&g, 0, fire), [[true; 5]]);
    turn_of(&mut g, 11, 0);
    settle(&mut g);
    assert_eq!((power(&g, fire), g.obj(fire).counters), (6, 1), "III");
    let k = g.keywords(fire);
    for w in [Keywords::VIGILANCE, Keywords::TRAMPLE, Keywords::INDESTRUCTIBLE] {
        assert!(k.has(w));
    }
    assert_eq!(power(&g, theirs), 5);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn snake_umbra_draws_for_the_creatures_controller() {
    for n in [2, 4] {
        for mine in [true, false] {
            let q = far(n);
            let mut g = multi(n);
            let fire = put(&mut g, if mine { 0 } else { q }, "Fire Elemental");
            cast_at(&mut g, 0, "Snake Umbra", &[fire]);
            assert_eq!(power(&g, fire), 6);
            let (p, victim) = if mine { (0, q) } else { (q, 0) };
            if !mine {
                turn_of(&mut g, 3 + q as u32, q);
            }
            let before: Vec<usize> = (0..n).map(|p| g.players[p].hand.len()).collect();
            attack(&mut g, &[(fire, victim)]);
            let mut asked = Vec::new();
            advance_with(&mut g, |g| {
                if let Pending::Decide(p) = g.pending {
                    asked.push(p);
                    return Some(Action::Yes);
                }
                None
            });
            assert_eq!(asked, [p], "\"you\" is its controller (CR 109.5)");
            let after: Vec<usize> = (0..n).map(|p| g.players[p].hand.len()).collect();
            let mut want = before;
            want[p] += 1;
            assert_eq!(after, want);
        }
    }
}

/// Plays through combat to the second main phase, `f` answering first.
fn advance_with(g: &mut Game, mut f: impl FnMut(&Game) -> Option<Action>) {
    while g.step != Step::Main2 {
        let a = f(g).unwrap_or(match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        });
        act(g, a);
    }
}

#[test]
fn snake_umbra_saves_its_creature_once() {
    let mut g = game2();
    let fire = put(&mut g, 0, "Fire Elemental");
    cast_at(&mut g, 0, "Snake Umbra", &[fire]);
    cast_at(&mut g, 0, "Murder", &[fire]);
    assert_eq!(g.obj(fire).zone, Zone::Battlefield);
    assert_eq!(power(&g, fire), 5);
    assert!(
        g.def_of(fire).triggers.iter().all(|t| t.when == When::Never),
        "the ability went with the Aura"
    );
}

#[test]
fn cauldron_of_souls_gives_persist_to_each_target() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let cauldron = put(&mut g, 0, "Cauldron of Souls");
        let mine = put(&mut g, 0, "Fire Elemental");
        let theirs = put(&mut g, q, "Fire Elemental");
        let left_out = put(&mut g, 0, "Highborn Vampire");
        act(&mut g, Action::Activate(cauldron, 0));
        act(&mut g, Action::Target(obj(mine)));
        assert!(
            !object_targets(&g).contains(&mine),
            "different targets (CR 601.2c)"
        );
        act(&mut g, Action::Target(obj(theirs)));
        act(&mut g, Action::No);
        settle(&mut g);
        cast_at(&mut g, 0, "Damnation", &[]);
        assert_eq!(g.obj(left_out).zone, Zone::Graveyard);
        for (c, p) in [(mine, 0), (theirs, q)] {
            assert_eq!(g.obj(c).zone, Zone::Battlefield);
            assert_eq!((g.obj(c).controller, g.obj(c).counters), (p, -1), "its owner's");
        }
        // They're new objects without persist, and have a -1/-1 counter anyway.
        cast_at(&mut g, 0, "Damnation", &[]);
        assert_eq!(g.obj(mine).zone, Zone::Graveyard);
    }
}

#[test]
fn cauldron_of_souls_takes_any_number_and_lasts_a_turn() {
    let mut g = game2();
    let cauldron = put(&mut g, 0, "Cauldron of Souls");
    let v: Vec<ObjId> = (0..30).map(|_| put(&mut g, 0, "Llanowar Elves")).collect();
    let mut none = g.clone();
    act(&mut none, Action::Activate(cauldron, 0));
    act(&mut none, Action::No);
    settle(&mut none);
    act(&mut g, Action::Activate(cauldron, 0));
    for &c in &v {
        act(&mut g, Action::Target(obj(c)));
    }
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::No);
    }
    settle(&mut g);
    assert!(v.iter().all(|&c| g.def_of(c).triggers.len() == 1));
    turn_of(&mut g, 4, 1);
    assert!(v
        .iter()
        .all(|&c| g.def_of(c).triggers.iter().all(|t| t.when != When::Dies)));
}

// ---- "Lose all abilities", in timestamp order (CR 613.7), with real cards ----

#[test]
fn dress_down_and_legion_loyalty_in_either_order() {
    for loyalty_last in [true, false] {
        let mut g = multi(4);
        let order = if loyalty_last {
            ["Dress Down", "Legion Loyalty"]
        } else {
            ["Legion Loyalty", "Dress Down"]
        };
        let elves = put(&mut g, 0, "Llanowar Elves");
        for name in order {
            put(&mut g, 0, name);
        }
        attack(&mut g, &[(elves, 2)]);
        let to = myriad(&mut g);
        assert_eq!(
            to.len(),
            if loyalty_last { 2 } else { 0 },
            "loyalty last: {loyalty_last}"
        );
        assert!(
            g.mana_sources(0).iter().all(|s| s.0 != elves),
            "its own mana ability is lost"
        );
    }
}

#[test]
fn kenriths_transformation_takes_what_a_creature_was_given() {
    let mut g = game2();
    let fire = put(&mut g, 0, "Fire Elemental");
    put(&mut g, 0, "Adriana, Captain of the Guard");
    assert_eq!(g.def_of(fire).triggers.len(), 1);
    cast_at(&mut g, 0, "Kenrith's Transformation", &[fire]);
    attack(&mut g, &[(fire, 1)]);
    settle(&mut g);
    assert_eq!(power(&g, fire), 3, "a 3/3 Elk with no melee");
}

// ---- More cards that give abilities ----

#[test]
fn a_realm_reborn_gives_every_other_permanent_any_color() {
    let mut g = game2();
    let realm = put(&mut g, 0, "A Realm Reborn");
    let forest = named(&g, 0, "Forest")[0];
    let ring = put(&mut g, 0, "Sol Ring");
    let fire = put(&mut g, 0, "Fire Elemental");
    let of = |c: ObjId| -> Vec<[bool; 5]> {
        let v = g.mana_sources(0).into_iter();
        v.filter(|s| s.0 == c).map(|s| s.1.colors).collect()
    };
    assert!(of(realm).is_empty(), "\"other\"");
    assert_eq!(of(forest), [[true; 5]]);
    assert_eq!(of(fire), [[true; 5]]);
    // Sol Ring's own {C}{C} isn't joined with it: one tap gives one ability's mana, never both.
    assert_eq!(of(ring), [[false; 5]; 2]);
    assert_eq!(usable(&g, ring).len(), 1, "or one mana of any color");
    act(&mut g, Action::Activate(ring, 0));
    run(&mut g, first);
    assert!(g.obj(ring).tapped);
    assert_eq!(g.players[0].pool.len(), 1);
}

/// Blood Moon takes a land's own abilities, never one it was given, whichever came first (CR 305.7).
#[test]
fn a_realm_reborn_works_on_a_land_under_blood_moon() {
    for order in [["Blood Moon", "A Realm Reborn"], ["A Realm Reborn", "Blood Moon"]] {
        let mut g = game2();
        let land = put(&mut g, 0, "Swarmyard");
        for name in order {
            put(&mut g, 0, name);
        }
        let red = [false, false, false, true, false];
        let made: Vec<[bool; 5]> = g
            .mana_sources(0)
            .into_iter()
            .filter(|s| s.0 == land)
            .map(|s| s.1.colors)
            .collect();
        assert_eq!(made, [red], "{order:?}: the Mountain's own");
        let l = usable(&g, land);
        assert_eq!(l.len(), 1, "{order:?}: any color, and none of its own");
        act(&mut g, Action::Activate(land, l[0]));
        run(&mut g, first);
        assert!(g.obj(land).tapped);
        assert_eq!(g.players[0].pool.len(), 1);
    }
}

#[test]
fn strength_of_will_grows_from_damage() {
    let mut g = game2();
    let elves = put(&mut g, 0, "Llanowar Elves");
    cast_at(&mut g, 0, "Strength of Will", &[elves]);
    cast_at(&mut g, 0, "Lightning Bolt", &[elves]);
    assert_eq!((g.obj(elves).zone, g.obj(elves).counters), (Zone::Battlefield, 3));
    turn_of(&mut g, 4, 1);
    until_priority(&mut g, 0);
    cast_at(&mut g, 0, "Lightning Bolt", &[elves]);
    assert_eq!(
        (g.obj(elves).zone, g.obj(elves).counters),
        (Zone::Battlefield, 3),
        "over"
    );
}

#[test]
fn biorganic_carapace_draws_for_each_modified_creature() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let fire = put(&mut g, 0, "Fire Elemental");
        let elves = put(&mut g, 0, "Llanowar Elves");
        g.objects[elves.0 as usize].counters = 1;
        put(&mut g, 0, "Highborn Vampire");
        let theirs = put(&mut g, q, "Llanowar Elves");
        g.objects[theirs.0 as usize].counters = 1;
        let c = hand(&mut g, 0, "Biorganic Carapace");
        cast_with(&mut g, c, pick(vec![obj(fire)]));
        assert_eq!(power(&g, fire), 7);
        let cards = g.players[0].hand.len();
        attack(&mut g, &[(fire, q)]);
        finish_combat(&mut g);
        assert_eq!(
            g.players[0].hand.len(),
            cards + 2,
            "the equipped one and the one with a counter"
        );
        assert_eq!(life(&g)[q], 33);
    }
}

#[test]
fn vulture_and_organic_avulsion_unit() {
    let mut g = game2();
    let vulture = put(&mut g, 0, "Vulture, Scheming Scavenger");
    let titania = put(&mut g, 0, "Titania, Proud Pummeler"); // a Villain
    let fire = put(&mut g, 0, "Fire Elemental");
    let unit = put(&mut g, 0, "Organic Avulsion Unit");
    let theirs = put(&mut g, 1, "Organic Avulsion Unit");
    act(&mut g, Action::Activate(unit, 0));
    settle(&mut g);
    assert!(g.keywords(unit).has(Keywords::MENACE));
    for c in [fire, theirs, vulture] {
        assert!(!g.keywords(c).has(Keywords::MENACE));
    }
    attack(&mut g, &[(vulture, 1)]);
    settle(&mut g);
    assert!(g.keywords(titania).has(Keywords::FLYING));
    assert!(!g.keywords(fire).has(Keywords::FLYING));
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(titania).has(Keywords::FLYING) && !g.keywords(unit).has(Keywords::MENACE));
}

#[test]
fn haunted_one_pumps_the_type_when_your_commander_taps() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        put(&mut g, 0, "Haunted One");
        let c = put(&mut g, 0, "Fire Elemental");
        g.commanders[0] = Some(c);
        let same = put(&mut g, 0, "Risen Reef");
        let elves = put(&mut g, 0, "Llanowar Elves");
        let theirs = put(&mut g, q, "Fire Elemental");
        attack(&mut g, &[(c, q)]);
        settle(&mut g);
        assert_eq!((power(&g, c), power(&g, same)), (7, 3));
        assert_eq!((power(&g, elves), power(&g, theirs)), (1, 5));
        assert!(g.keywords(same).has(Keywords::UNDYING) && !g.keywords(elves).has(Keywords::UNDYING));
        cast_at(&mut g, 0, "Lightning Bolt", &[same]);
        assert_eq!(
            (g.obj(same).zone, g.obj(same).counters),
            (Zone::Battlefield, 1),
            "undying"
        );
        turn_of(&mut g, 4, 1);
        assert_eq!(power(&g, c), 5);
    }
}

#[test]
fn pestilent_spirit_gives_your_instants_and_sorceries_deathtouch() {
    let mut g = game2();
    let mine = put(&mut g, 1, "Fire Elemental");
    cast_at(&mut g, 0, "Lightning Bolt", &[mine]);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield, "3 damage to a 5/4");
    let spirit = put(&mut g, 0, "Pestilent Spirit");
    let k = g.keywords(spirit);
    assert!(k.has(Keywords::MENACE) && k.has(Keywords::DEATHTOUCH));
    let other = put(&mut g, 1, "Fire Elemental");
    cast_at(&mut g, 0, "Lightning Bolt", &[other]);
    assert_eq!(g.obj(other).zone, Zone::Graveyard);
    // Not an opponent's.
    let ours = put(&mut g, 0, "Fire Elemental");
    until_priority(&mut g, 1);
    cast_at(&mut g, 1, "Lightning Bolt", &[ours]);
    assert_eq!(g.obj(ours).zone, Zone::Battlefield);
}

#[test]
fn smoldering_stagecoach_gives_the_next_instant_and_sorcery_cascade() {
    let mut g = game2();
    let coach = put(&mut g, 0, "Smoldering Stagecoach");
    let crew = put(&mut g, 0, "Fire Elemental");
    graveyard(&mut g, 0, "Lightning Bolt");
    graveyard(&mut g, 0, "Damnation");
    graveyard(&mut g, 0, "Llanowar Elves");
    assert_eq!(power(&g, coach), 2);
    act(&mut g, Action::ActivateWith(coach, 0, crew));
    settle(&mut g);
    assert!(g.obj(crew).tapped && g.types_of(coach).creature);
    attack(&mut g, &[(coach, 1)]);
    settle(&mut g);
    finish_combat(&mut g);
    let cascades = |g: &mut Game, name: &str| {
        let c = hand(g, 0, name);
        act(g, Action::Cast(c));
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            act(g, Action::Target(Target::Player(1)));
        }
        let n = g.items.len() + g.triggered.len() - 1;
        run(g, no_or_first);
        n
    };
    assert_eq!(cascades(&mut g, "Llanowar Elves"), 0, "neither type");
    assert_eq!(cascades(&mut g, "Lightning Bolt"), 1, "the next instant");
    assert_eq!(cascades(&mut g, "Lightning Bolt"), 0, "only the next");
    assert_eq!(cascades(&mut g, "Wrath of God"), 1, "and the next sorcery");
}

#[test]
fn gemcutter_buccaneer_makes_treasures_equipment() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Gemcutter Buccaneer");
    let fire = put(&mut g, 0, "Fire Elemental");
    cast_with(&mut g, c, first);
    let t = tokens(&g, 0, "Treasure");
    assert_eq!(t.len(), 1, "for itself");
    let t = t[0];
    assert!(g.obj(t).tapped && g.has_subtype(t, "Equipment") && g.has_subtype(t, "Treasure"));
    // Equip Pirate {1} and equip {3}; only the second for the Elemental.
    let equips: Vec<usize> = usable(&g, t)
        .into_iter()
        .filter(|&n| g.activated_of(t, n).sorcery)
        .collect();
    assert_eq!(equips.len(), 2);
    let mut h = g.clone();
    act(&mut h, Action::Activate(t, equips[0]));
    run(&mut h, first);
    assert_eq!(h.obj(t).attached_to.map(|a| a.0), Some(c), "the only Pirate");
    assert_eq!(power(&h, c), 3);
    act(&mut g, Action::Activate(t, equips[1]));
    run(&mut g, pick(vec![obj(fire)]));
    assert_eq!((power(&g, fire), power(&g, c)), (7, 1));
    // Without the Buccaneer it's no Equipment, and comes off (CR 704.5n).
    cast_at(&mut g, 0, "Murder", &[c]);
    assert!(!g.has_subtype(t, "Equipment"));
    assert_eq!((power(&g, fire), g.obj(t).attached_to), (5, None));
    assert!(usable(&g, t).iter().all(|&n| !g.activated_of(t, n).sorcery));
}

#[test]
fn ragost_makes_artifacts_foods() {
    for n in [2, 4] {
        let mut g = multi(n);
        let ragost = put(&mut g, 0, "Ragost, Deft Gastronaut");
        let ring = put(&mut g, 0, "Sol Ring");
        let other = put(&mut g, 0, "Sol Ring");
        let theirs = put(&mut g, 1, "Sol Ring");
        assert!(g.has_subtype(ring, "Food") && !g.has_subtype(theirs, "Food"));
        let l = usable(&g, ring);
        assert_eq!(l.len(), 1);
        act(&mut g, Action::Activate(ring, l[0]));
        settle(&mut g);
        assert_eq!((g.obj(ring).zone, life(&g)[0]), (Zone::Graveyard, 43));
        // The Food is chosen as the cost is paid; an opponent's artifact, or a land, isn't one.
        let l = g.legal_actions();
        let foods = l
            .iter()
            .filter(|a| matches!(a, Action::ActivateWith(x, ..) if *x == ragost));
        assert_eq!(foods.count(), 1);
        act(&mut g, Action::ActivateWith(ragost, 0, other));
        settle(&mut g);
        assert_eq!(g.obj(other).zone, Zone::Graveyard);
        let mut want = vec![37; n];
        want[0] = 43;
        assert_eq!(life(&g), want);
        assert!(g.obj(ragost).tapped);
        turn_of(&mut g, 4, 1);
        assert!(!g.obj(ragost).tapped, "life was gained this turn");
    }
}

#[test]
fn fallen_ideal_gives_a_sacrifice_ability_to_the_creatures_controller() {
    for mine in [true, false] {
        let p = !mine as usize;
        let mut g = game2();
        let fire = put(&mut g, p, "Fire Elemental");
        let food = put(&mut g, p, "Llanowar Elves");
        put(&mut g, 1 - p, "Llanowar Elves");
        cast_at(&mut g, 0, "Fallen Ideal", &[fire]);
        assert!(g.keywords(fire).has(Keywords::FLYING));
        until_priority(&mut g, p);
        let offers: Vec<ObjId> = g
            .legal_actions()
            .into_iter()
            .filter_map(|a| match a {
                Action::ActivateWith(x, _, c) if x == fire => Some(c),
                _ => None,
            })
            .collect();
        assert!(offers.contains(&food) && offers.contains(&fire), "{offers:?}");
        assert_eq!(offers.len(), 2, "its controller's creatures (CR 701.21a)");
        let act_with = |g: &mut Game, c: ObjId| {
            let l = g.legal_actions();
            let a = l
                .into_iter()
                .find(|a| matches!(a, Action::ActivateWith(x, _, v) if *x == fire && *v == c));
            act(g, a.expect("offered"));
            settle(g);
        };
        act_with(&mut g, food);
        assert_eq!(g.obj(food).zone, Zone::Graveyard);
        assert_eq!((g.power(fire), g.toughness(fire)), (7, 5));
        // Itself: the Aura goes to the graveyard and back to its owner's hand.
        until_priority(&mut g, p);
        act_with(&mut g, fire);
        assert_eq!(g.obj(fire).zone, Zone::Graveyard);
        assert!(g.players[0]
            .hand
            .iter()
            .any(|&c| g.def_of(c).name == "Fallen Ideal"));
    }
}

// ---- Lane p2's own mana ability beside a given one (`plain_mana`) ----

/// The colors each of `c`'s own mana makes, one entry for each mana.
fn makes(g: &Game, p: usize, c: ObjId) -> Vec<([bool; 5], bool)> {
    let v = g.mana_sources(p).into_iter();
    v.filter(|s| s.0 == c)
        .map(|s| (s.1.colors, s.1.colorless))
        .collect()
}

/// Uses the last activated ability `c` can use, the one A Realm Reborn gives it.
fn use_given_mana(g: &mut Game, c: ObjId) {
    let n = *usable(g, c).last().expect("the given mana ability");
    act(g, Action::Activate(c, n));
    run(g, first);
    assert!(g.obj(c).tapped);
    assert_eq!(g.players[0].pool.len(), 1, "one mana of any color");
}

/// A mana ability with something of its own isn't joined with "{T}: Add one mana of any color": it
/// stays as printed, and the given one is beside it.
#[test]
fn a_given_mana_ability_stays_apart_from_one_with_a_rider() {
    const G: [bool; 5] = [false, false, false, false, true];
    const R: [bool; 5] = [false, false, false, true, false];
    for n in [2, 4] {
        for (name, own) in [
            ("Primal Beyond", ([false; 5], true)),
            ("Overgrown Zealot", ([true; 5], false)),
            ("Chocobo Camp", (G, false)),
            ("Scaled Nurturer", (G, false)),
            ("Gilanra, Caller of Wirewood", (G, false)),
            ("Carnelian Orb of Dragonkind", (R, false)),
        ] {
            let mut g = multi(n);
            let c = put(&mut g, 0, name);
            let theirs = put(&mut g, far(n), name);
            let before = usable(&g, c).len();
            put(&mut g, 0, "A Realm Reborn");
            assert_eq!(makes(&g, 0, c), [own], "{name}: its own");
            assert_eq!(usable(&g, c).len(), before + 1, "{name}: and the given one");
            assert_eq!(makes(&g, far(n), theirs), [own], "{name}: \"you control\"");
            use_given_mana(&mut g, c);
        }
    }
}

/// Urza's Saga before chapter I has no mana ability of its own, and still has the given one.
#[test]
fn urzas_saga_before_its_first_chapter_taps_for_given_mana() {
    for n in [2, 4] {
        let mut g = multi(n);
        let saga = put(&mut g, 0, "Urza's Saga");
        assert!(makes(&g, 0, saga).is_empty() && usable(&g, saga).is_empty());
        put(&mut g, 0, "A Realm Reborn");
        assert!(makes(&g, 0, saga).is_empty(), "no {{C}} before chapter I");
        assert_eq!(usable(&g, saga).len(), 1);
        use_given_mana(&mut g, saga);
    }
}

/// Chocobo Camp's counter comes with its own {G}, not with the mana it was given.
#[test]
fn chocobo_camps_counter_is_only_for_its_own_mana() {
    for n in [2, 4] {
        for given in [true, false] {
            let mut g = game_with(n, 0);
            let camp = put(&mut g, 0, "Chocobo Camp");
            put(&mut g, 0, "A Realm Reborn");
            if given {
                use_given_mana(&mut g, camp);
                put(&mut g, 0, "Forest"); // pays for the Birds
            }
            let birds = hand(&mut g, 0, "Birds of Paradise");
            cast_with(&mut g, birds, first);
            assert_eq!(g.obj(birds).zone, Zone::Battlefield);
            assert!(g.obj(camp).tapped);
            assert_eq!(g.obj(birds).counters, !given as i32, "{n} seats, given: {given}");
        }
    }
}

/// "When you spend this mana", "if that mana is spent": the mana of that ability only.
#[test]
fn a_mana_riders_spell_isnt_paid_with_the_given_mana() {
    for n in [2, 4] {
        for name in ["Scaled Nurturer", "Carnelian Orb of Dragonkind"] {
            for given in [true, false] {
                let mut g = game_with(n, 0);
                let source = put(&mut g, 0, name);
                put(&mut g, 0, "A Realm Reborn");
                put(&mut g, 0, "Forest");
                if given {
                    use_given_mana(&mut g, source);
                }
                // A Dragon creature spell for {1}{G}: the Forest and that mana.
                let dragon = hand(&mut g, 0, "Scaled Nurturer");
                cast_with(&mut g, dragon, first);
                assert_eq!(g.obj(dragon).zone, Zone::Battlefield);
                assert!(g.obj(source).tapped && g.players[0].pool.is_empty());
                let rider = if name == "Scaled Nurturer" {
                    life(&g)[0] == 42
                } else {
                    g.keywords(dragon).has(Keywords::HASTE)
                };
                assert_eq!(rider, !given, "{name}, {n} seats, given: {given}");
            }
        }
    }
}

// ---- Cascade: the mana value of the spell, not of the card (CR 202.3d-e, 702.85a, 716.3b) ----

/// Puts `names` on top of seat 0's library, the first one on top.
fn on_top(g: &mut Game, names: &[&str]) -> Vec<ObjId> {
    let mut v: Vec<ObjId> = names
        .iter()
        .rev()
        .map(|n| g.add_card(0, cid(n), Zone::Library))
        .collect();
    v.reverse();
    v
}

/// Passes until the cascade offers its card, and returns it.
fn cascaded_into(g: &mut Game) -> Vec<ObjId> {
    let mut guard = 0;
    while !matches!(g.pending, Pending::FreeCast(_)) {
        guard += 1;
        assert!(guard < 50, "no card offered: {:?}", g.pending);
        assert!(matches!(g.pending, Pending::Priority(_)), "{:?}", g.pending);
        act(g, Action::PassPriority);
    }
    assert_eq!(g.pending, Pending::FreeCast(0));
    g.free_casts.clone()
}

#[test]
fn cascade_counts_only_the_half_or_adventure_that_was_cast() {
    for n in [2, 4] {
        // (card, its right half or Adventure, two cards on top: too much, then the hit)
        for (name, second, top) in [
            ("Dusk // Dawn", false, ["Fire Elemental", "Divination"]), // 4, the card 9
            ("Boom // Bust", true, ["Annoyed Altisaur", "Fire Elemental"]), // 6, the card 8
            // 3, the Giant 7
            (
                "Beanstalk Giant // Fertile Footsteps",
                true,
                ["Fire Elemental", "Rampant Growth"],
            ),
        ] {
            let mut g = multi(n);
            put(&mut g, 0, "Maelstrom Nexus");
            let top = on_top(&mut g, &top);
            let c = hand(&mut g, 0, name);
            act(
                &mut g,
                if second {
                    Action::CastOmen(c)
                } else {
                    Action::Cast(c)
                },
            );
            assert_eq!(cascaded_into(&mut g), [top[1]], "{name}, {n} seats");
            // The card passed over is back in the library.
            assert_eq!(g.obj(top[0]).zone, Zone::Library);
        }
    }
}

/// The Giant itself is a spell of mana value 7.
#[test]
fn cascade_from_the_creature_half_counts_the_creature() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Maelstrom Nexus");
        let top = on_top(&mut g, &["Annoyed Altisaur", "Fire Elemental"]);
        let c = hand(&mut g, 0, "Beanstalk Giant // Fertile Footsteps");
        act(&mut g, Action::Cast(c));
        assert_eq!(cascaded_into(&mut g), [top[1]], "{n} seats");
    }
}

/// CR 202.3e: on the stack X is the number chosen.
#[test]
fn cascade_counts_the_chosen_x() {
    for n in [2, 4] {
        for (x, hit) in [(1, 1), (2, 0)] {
            let mut g = multi(n);
            let top = on_top(&mut g, &["Annoyed Altisaur", "Fire Elemental"]);
            let c = hand(&mut g, 0, "Let the Galaxy Burn");
            act(&mut g, Action::CastX(c, x));
            assert_eq!(cascaded_into(&mut g), [top[hit]], "X = {x}, {n} seats");
        }
    }
}

/// Countered with the cascade on the stack: its mana value as it last was there (CR 608.2h).
#[test]
fn cascade_of_a_countered_half_uses_what_it_was() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Maelstrom Nexus");
        let top = on_top(&mut g, &["Fire Elemental", "Divination"]);
        let dusk = hand(&mut g, 0, "Dusk // Dawn");
        let counter = hand(&mut g, far(n), "Counterspell");
        act(&mut g, Action::Cast(dusk));
        until_priority(&mut g, far(n));
        act(&mut g, Action::Cast(counter));
        act(&mut g, Action::Target(obj(dusk)));
        assert_eq!(cascaded_into(&mut g), [top[1]], "{n} seats");
        assert_eq!(g.obj(dusk).zone, Zone::Graveyard, "countered first");
    }
}

/// Smoldering Stagecoach: an instant Adventure is the next instant spell, not the next sorcery.
#[test]
fn smoldering_stagecoach_goes_by_the_type_of_the_half() {
    for n in [2, 4] {
        let mut g = multi(n);
        let coach = put(&mut g, 0, "Smoldering Stagecoach");
        let crew = put(&mut g, 0, "Fire Elemental");
        act(&mut g, Action::ActivateWith(coach, 0, crew));
        settle(&mut g);
        attack(&mut g, &[(coach, far(n))]);
        settle(&mut g);
        finish_combat(&mut g);
        let top = on_top(&mut g, &["Divination", "Lightning Bolt"]);
        // Stomp, {1}{R}: 2, the Giant 3.
        let stomp = hand(&mut g, 0, "Bonecrusher Giant // Stomp");
        act(&mut g, Action::CastOmen(stomp));
        act(&mut g, Action::Target(Target::Player(far(n))));
        assert_eq!(cascaded_into(&mut g), [top[1]], "{n} seats");
        act(&mut g, Action::PassPriority);
        run(&mut g, first);
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Player(far(n))));
        assert_eq!(g.items.len() + g.triggered.len(), 1, "the instant's is used");
        run(&mut g, first);
        let wrath = hand(&mut g, 0, "Wrath of God");
        act(&mut g, Action::Cast(wrath));
        assert_eq!(g.items.len() + g.triggered.len(), 2, "the sorcery's isn't");
    }
}
