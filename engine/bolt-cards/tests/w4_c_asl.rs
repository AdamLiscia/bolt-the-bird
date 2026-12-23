//! Push 4 core, lane ASL. Scripts in src/scripts/w4_c_asl.rs, engine in bolt-core/src/game/w4c_asl.rs.
//! Helpers copied from tests/w3_s18.rs.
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
    Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, W4cAslWhy, Zone,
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
fn every_lane_w4_c_asl_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_ASL_SCRIPTED {
        supported(name);
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn counters(g: &Game, id: ObjId) -> i32 {
    g.objects[id.0 as usize].counters
}

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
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

/// `declare`, unblocked, answering with `f`, up to Main2.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    declare(g, attacks);
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn murder(g: &mut Game, victim: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, pick(t(victim)));
    assert_eq!(g.obj(victim).zone, Zone::Graveyard);
}

/// To the end step of seat 0's turn, everything there resolved.
fn end_step(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::End && g.items.is_empty() && g.triggered.is_empty()
    });
}

// ---------------------------------------------------------------- this lane's helpers

/// A creature that came in this turn (summoning sick).
fn fresh(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].since_turn = g.turn;
    id
}

fn has(g: &Game, id: ObjId, k: Keywords) -> bool {
    g.keywords(id).has(k)
}

/// Activates `id`'s one ability that's legal now, answering with `f`, and resolves everything.
fn use_it(g: &mut Game, id: ObjId, f: impl FnMut(&Game) -> Action) {
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, _) | Action::ActivateWith(x, ..) if *x == id))
        .unwrap_or_else(|| panic!("no ability of {}", g.def_of(id).name));
    act(g, a);
    run(g, f);
}

/// The cards offered by `Pick` now.
fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

fn asked(g: &Game) -> Option<W4cAslWhy> {
    match (&g.pending, &g.decision) {
        (Pending::Decide(_), Some(Decision::W4cAslAsk { why, .. })) => Some(*why),
        _ => None,
    }
}

/// Answers targets with `want` and this lane's decision with `ours`; the first legal action else.
fn ours(want: Vec<Target>, ours: Vec<Action>) -> impl FnMut(&Game) -> Action {
    let mut p = pick(want);
    let mut ours = ours.into_iter();
    move |g: &Game| {
        if asked(g).is_some() {
            let a = ours.next().expect("one answer for each of this lane's decisions");
            assert!(can(g, a), "{a:?} isn't in {:?}", g.legal_actions());
            a
        } else {
            p(g)
        }
    }
}

/// Passes until this lane's decision is asked, answering anything else first.
fn until_asked(g: &mut Game) {
    let mut guard = 0;
    while asked(g).is_none() {
        guard += 1;
        assert!(guard < 500, "never asked: {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            _ => first(g),
        };
        act(g, a);
    }
}

fn blockers_step(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// The rest of combat with no more blocks, up to Main2.
fn finish_combat(g: &mut Game) {
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

fn block(blocker: ObjId, attacker: ObjId) -> Action {
    Action::Block { blocker, attacker }
}

/// Four seats in one combat, nobody with lands (but `k` of each).
fn four(k: usize) -> Game {
    let mut g = game_with(4, k);
    g.multi_combat = true;
    g
}

fn ok(g: &Game) {
    g.check_invariants().unwrap_or_else(|e| panic!("{e}"));
}

// ---------------------------------------------------------------- part 1: from the graveyard

#[test]
fn graveyard_incarnations_give_only_their_owners_creatures_the_keyword_at_each_of_four_seats() {
    for (card, dual, k) in [
        ("Anger", "Stomping Ground", Keywords::HASTE),
        ("Wonder", "Breeding Pool", Keywords::FLYING),
        ("Brawn", "Taiga", Keywords::TRAMPLE),
    ] {
        for p in 0..4 {
            let mut g = four(0);
            let bears: Vec<ObjId> = (0..4).map(|q| put(&mut g, q, "Grizzly Bears")).collect();
            graveyard(&mut g, p, card);
            let land = put(&mut g, (p + 1) % 4, dual);
            assert!(
                bears.iter().all(|&b| !has(&g, b, k)),
                "{card}: another player's land"
            );
            put(&mut g, p, "Plains");
            assert!(bears.iter().all(|&b| !has(&g, b, k)), "{card}: a Plains");
            let mine = put(&mut g, p, dual); // nonbasic, with the type
            for (q, &b) in bears.iter().enumerate() {
                assert_eq!(
                    has(&g, b, k),
                    q == p,
                    "{card} in seat {p}'s graveyard, seat {q}'s creature"
                );
            }
            assert!(!has(&g, land, k) && !has(&g, mine, k), "creatures only");
            ok(&g);
        }
    }
}

#[test]
fn incarnations_do_nothing_for_others_from_the_battlefield_or_a_hand() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let anger = put(&mut g, 0, "Anger");
    let wonder = put(&mut g, 0, "Wonder");
    let brawn = put(&mut g, 0, "Brawn");
    hand(&mut g, 0, "Anger");
    hand(&mut g, 0, "Wonder");
    for k in [Keywords::HASTE, Keywords::FLYING, Keywords::TRAMPLE] {
        assert!(!has(&g, bear, k));
    }
    assert!(has(&g, anger, Keywords::HASTE), "its own haste");
    assert!(has(&g, wonder, Keywords::FLYING));
    assert!(has(&g, brawn, Keywords::TRAMPLE));
    murder(&mut g, anger);
    assert!(has(&g, bear, Keywords::HASTE) && has(&g, wonder, Keywords::HASTE));
    assert!(!has(&g, bear, Keywords::FLYING));
}

#[test]
fn an_incarnation_stops_when_it_or_the_land_leaves_and_two_copies_are_one() {
    let mut g = four(0);
    let bear = put(&mut g, 2, "Grizzly Bears");
    graveyard(&mut g, 2, "Anger");
    graveyard(&mut g, 2, "Anger");
    let m = put(&mut g, 2, "Mountain");
    let m2 = put(&mut g, 2, "Mountain");
    assert!(has(&g, bear, Keywords::HASTE));
    let strip = put(&mut g, 0, "Strip Mine");
    use_it(&mut g, strip, pick(t(m)));
    assert_eq!(g.obj(m).zone, Zone::Graveyard);
    assert!(has(&g, bear, Keywords::HASTE), "another Mountain");
    let strip = put(&mut g, 0, "Strip Mine");
    use_it(&mut g, strip, pick(t(m2)));
    assert!(!has(&g, bear, Keywords::HASTE), "no Mountain");
    put(&mut g, 2, "Mountain");
    assert!(has(&g, bear, Keywords::HASTE));
    let crypt = put(&mut g, 0, "Tormod's Crypt");
    use_it(&mut g, crypt, pick(vec![Target::Player(2)]));
    assert!(g.players[2].graveyard.is_empty());
    assert!(!has(&g, bear, Keywords::HASTE), "exiled from the graveyard");
    ok(&g);
}

#[test]
fn blood_moon_makes_a_nonbasic_land_a_mountain_for_anger() {
    let mut g = game_with(2, 0);
    let bear = put(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Anger");
    graveyard(&mut g, 0, "Wonder");
    put(&mut g, 0, "Breeding Pool");
    assert!(!has(&g, bear, Keywords::HASTE) && has(&g, bear, Keywords::FLYING));
    put(&mut g, 1, "Blood Moon");
    assert!(has(&g, bear, Keywords::HASTE) && !has(&g, bear, Keywords::FLYING));
}

#[test]
fn angers_haste_lets_a_new_creature_attack_and_tap_for_its_ability() {
    for mine in [false, true] {
        let mut g = four(1);
        graveyard(&mut g, if mine { 0 } else { 2 }, "Anger");
        let krenko = fresh(&mut g, 0, "Krenko, Mob Boss");
        let bear = fresh(&mut g, 0, "Grizzly Bears");
        let old = put(&mut g, 0, "Grizzly Bears"); // so that there is an attack to declare
        assert_eq!(can(&g, Action::Activate(krenko, 0)), mine, "a {{T}} ability");
        if mine {
            act(&mut g, Action::Activate(krenko, 0));
            settle(&mut g);
            assert_eq!(tokens(&g, 0, "Goblin").len(), 1);
        }
        advance_to_attacks(&mut g);
        assert_eq!((g.turn, g.active), (3, 0));
        assert!(can(&g, Action::AttackPlayer(old, 2)));
        assert_eq!(can(&g, Action::AttackPlayer(bear, 2)), mine);
    }
}

#[test]
fn wonder_is_read_when_blockers_are_declared_and_not_after() {
    // The Island is there while blockers are declared: no block without flying or reach.
    let mut g = game_with(2, 0);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let (wall, thopter) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Ornithopter"));
    graveyard(&mut g, 0, "Wonder");
    let island = put(&mut g, 0, "Island");
    let strip = put(&mut g, 0, "Strip Mine");
    declare(&mut g, &[(bear, 1)]);
    blockers_step(&mut g);
    assert!(!can(&g, block(wall, bear)), "it flies");
    assert!(can(&g, block(thopter, bear)));
    act(&mut g, Action::FinishBlocks);
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.step, Step::DeclareBlockers);
    use_it(&mut g, strip, pick(t(island)));
    assert!(!has(&g, bear, Keywords::FLYING));
    finish_combat(&mut g);
    assert_eq!(life(&g)[1], 38, "it stays unblocked");

    // The Island leaves before blockers are declared: a block is legal.
    let mut g = game_with(2, 0);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let wall = put(&mut g, 1, "Grizzly Bears");
    graveyard(&mut g, 0, "Wonder");
    let island = put(&mut g, 0, "Island");
    let strip = put(&mut g, 0, "Strip Mine");
    declare(&mut g, &[(bear, 1)]);
    assert_eq!(g.pending, Pending::Priority(0));
    use_it(&mut g, strip, pick(t(island)));
    blockers_step(&mut g);
    assert!(can(&g, block(wall, bear)));
}

#[test]
fn brawns_trample_carries_excess_damage_over() {
    for trample in [false, true] {
        let mut g = game_with(2, 1);
        let big = put(&mut g, 0, "Fire Elemental");
        let bear = put(&mut g, 1, "Grizzly Bears");
        if trample {
            graveyard(&mut g, 0, "Brawn");
        }
        declare(&mut g, &[(big, 1)]);
        blockers_step(&mut g);
        act(&mut g, block(bear, big));
        finish_combat(&mut g);
        assert_eq!(life(&g)[1], if trample { 37 } else { 40 });
    }
}

// ---------------------------------------------------------------- part 1: what it's attached to

#[test]
fn champions_helm_gives_only_a_legendary_creature_hexproof() {
    let mut g = multi(4);
    let (krenko, bear) = (
        put(&mut g, 0, "Krenko, Mob Boss"),
        put(&mut g, 0, "Grizzly Bears"),
    );
    let helm = put(&mut g, 0, "Champion's Helm");
    use_it(&mut g, helm, pick(t(bear)));
    assert_eq!(pt(&g, bear), (4, 4));
    assert!(!has(&g, bear, Keywords::HEXPROOF) && !has(&g, krenko, Keywords::HEXPROOF));
    use_it(&mut g, helm, pick(t(krenko)));
    assert_eq!((pt(&g, bear), pt(&g, krenko)), ((2, 2), (5, 5)));
    assert!(has(&g, krenko, Keywords::HEXPROOF));
    // Its controller may target it, seat 2 may not.
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    assert!(object_targets(&g).contains(&krenko));
    act(&mut g, Action::Target(Target::Player(1)));
    settle(&mut g);
    turn_of(&mut g, 5, 2);
    let m = hand(&mut g, 2, "Lightning Bolt");
    act(&mut g, Action::Cast(m));
    let o = object_targets(&g);
    assert!(o.contains(&bear) && !o.contains(&krenko), "{o:?}");
}

#[test]
fn heros_heirloom_gives_only_a_legendary_creature_trample_and_haste() {
    let mut g = game2();
    let (krenko, bear) = (
        fresh(&mut g, 0, "Krenko, Mob Boss"),
        fresh(&mut g, 0, "Grizzly Bears"),
    );
    let h = put(&mut g, 0, "Hero's Heirloom");
    use_it(&mut g, h, pick(t(bear)));
    assert_eq!(pt(&g, bear), (4, 3));
    assert!(!has(&g, bear, Keywords::HASTE) && !has(&g, bear, Keywords::TRAMPLE));
    use_it(&mut g, h, pick(t(krenko)));
    assert_eq!(pt(&g, krenko), (5, 4));
    assert!(has(&g, krenko, Keywords::HASTE) && has(&g, krenko, Keywords::TRAMPLE));
    assert!(
        can(&g, Action::Activate(krenko, 0)),
        "haste for its {{T}} ability"
    );
}

#[test]
fn tenza_reads_legendary_and_red_apart() {
    let mut g = game2();
    let t_ = put(&mut g, 0, "Tenza, Godo's Maul");
    for (name, size, trample) in [
        ("Grizzly Bears", (3, 3), false),
        ("Fire Elemental", (6, 5), true),
        ("Krenko, Mob Boss", (6, 6), true),
        ("Multani, Maro-Sorcerer", (3, 3), false),
    ] {
        let c = put(&mut g, 0, name);
        let base = pt(&g, c);
        if name.starts_with("Multani") {
            // Legendary, not red (and shroud, so the Equipment is attached by hand).
            let zcc = g.obj(c).zcc;
            g.objects[t_.0 as usize].attached_to = Some((c, zcc));
            assert_eq!(pt(&g, c), (base.0 + 3, base.1 + 3));
        } else {
            use_it(&mut g, t_, pick(t(c)));
            assert_eq!(pt(&g, c), size, "{name}");
        }
        assert_eq!(has(&g, c, Keywords::TRAMPLE), trample, "{name}");
    }
}

#[test]
fn combat_research_draws_for_the_creatures_controller_at_four_seats() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    for c in [bear, theirs] {
        let r = hand(&mut g, 0, "Combat Research");
        cast_with(&mut g, r, pick(t(c)));
    }
    assert_eq!(pt(&g, bear), (2, 2), "not legendary");
    let n: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    attack(&mut g, &[(bear, 2)], first);
    let after: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(after, vec![n[0] + 1, n[1], n[2], n[3]]);
    // On seat 2's creature, seat 2 draws: the creature has the ability.
    turn_of(&mut g, 5, 2);
    let n: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    attack(&mut g, &[(theirs, 1)], first);
    let after: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(after, vec![n[0], n[1], n[2] + 1, n[3]]);
}

#[test]
fn combat_research_gives_a_legendary_creature_ward_1() {
    for (legendary, pay) in [(true, false), (true, true), (false, false)] {
        let mut g = multi(4);
        let c = put(
            &mut g,
            0,
            if legendary {
                "Krenko, Mob Boss"
            } else {
                "Goblin Matron"
            },
        );
        let r = hand(&mut g, 0, "Combat Research");
        cast_with(&mut g, r, pick(t(c)));
        assert_eq!(pt(&g, c), if legendary { (4, 4) } else { (1, 1) });
        // Your own spell doesn't trigger ward.
        let gg = hand(&mut g, 0, "Giant Growth");
        cast_with(&mut g, gg, pick(t(c)));
        assert_eq!(g.power(c), if legendary { 7 } else { 4 });
        turn_of(&mut g, 5, 2);
        let m = hand(&mut g, 2, "Murder");
        let mut warded = 0;
        act(&mut g, Action::Cast(m));
        run(&mut g, |g: &Game| {
            if can(g, Action::Target(Target::Object(c))) {
                return Action::Target(Target::Object(c));
            }
            warded += 1;
            assert_eq!(g.pending, Pending::Decide(2), "its caster pays or not");
            if pay {
                Action::Yes
            } else {
                Action::No
            }
        });
        assert_eq!(warded, legendary as i32);
        let lives = legendary && !pay;
        assert_eq!(g.obj(c).zone == Zone::Battlefield, lives);
    }
}

#[test]
fn frank_is_indestructible_only_the_turn_he_attacked_and_proliferates_twice() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, "Grizzly Bears");
    g.objects[bear.0 as usize].counters = 1;
    let frank = hand(&mut g, 0, "Agent Frank Horrigan");
    for _ in 0..7 {
        put(&mut g, 0, "Swamp");
    }
    cast_with(&mut g, frank, first);
    assert_eq!(counters(&g, bear), 3, "proliferate twice");
    assert!(!has(&g, frank, Keywords::INDESTRUCTIBLE));
    g.objects[frank.0 as usize].since_turn = 0;
    attack(&mut g, &[(frank, 2)], first);
    assert_eq!(life(&g), vec![40, 40, 32, 40]);
    assert_eq!(counters(&g, bear), 5);
    assert!(has(&g, frank, Keywords::INDESTRUCTIBLE), "it attacked this turn");
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(t(frank)));
    assert_eq!(g.obj(frank).zone, Zone::Battlefield);
    turn_of(&mut g, 4, 1);
    assert!(!has(&g, frank, Keywords::INDESTRUCTIBLE), "the next turn");
    let m = hand(&mut g, 1, "Murder");
    cast_with(&mut g, m, pick(t(frank)));
    assert_ne!(g.obj(frank).zone, Zone::Battlefield);
}

#[test]
fn a_blinked_frank_did_not_attack() {
    let mut g = game2();
    let frank = put(&mut g, 0, "Agent Frank Horrigan");
    attack(&mut g, &[(frank, 1)], first);
    assert!(has(&g, frank, Keywords::INDESTRUCTIBLE));
    let c = hand(&mut g, 0, "Cloudshift");
    cast_with(&mut g, c, pick(t(frank)));
    assert_eq!(g.obj(frank).zone, Zone::Battlefield);
    assert!(!has(&g, frank, Keywords::INDESTRUCTIBLE), "a new object");
}

// ---------------------------------------------------------------- part 2: putting

#[test]
fn oviya_gives_trample_to_what_attacks_her_controllers_opponents_only() {
    let mut g = multi(4);
    put(&mut g, 0, "Oviya, Automech Artisan");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let (a, b, c) = (
        put(&mut g, 2, "Grizzly Bears"),
        put(&mut g, 2, "Grizzly Bears"),
        put(&mut g, 2, "Grizzly Bears"),
    );
    assert!(!has(&g, mine, Keywords::TRAMPLE), "not attacking");
    declare(&mut g, &[(mine, 2)]);
    assert!(has(&g, mine, Keywords::TRAMPLE));
    finish_combat(&mut g);
    assert!(!has(&g, mine, Keywords::TRAMPLE), "combat is over");
    turn_of(&mut g, 5, 2);
    declare(&mut g, &[(a, 0), (b, 1), (c, 3)]);
    assert!(!has(&g, a, Keywords::TRAMPLE), "attacks Oviya's controller");
    assert!(
        has(&g, b, Keywords::TRAMPLE) && has(&g, c, Keywords::TRAMPLE),
        "seat 2's creatures too"
    );
}

#[test]
fn oviya_puts_a_creature_or_vehicle_with_counters_only_on_an_artifact() {
    for (name, n) in [("Grizzly Bears", 0), ("Smuggler's Copter", 2), ("Ornithopter", 2)] {
        let mut g = game2();
        let oviya = put(&mut g, 0, "Oviya, Automech Artisan");
        let c = hand(&mut g, 0, name);
        for other in ["Sol Ring", "Murder", "Taiga", "Rancor"] {
            hand(&mut g, 0, other);
        }
        let size = hand_len(&g, 0);
        act(&mut g, Action::Activate(oviya, 0));
        until_asked(&mut g);
        assert_eq!(picks(&g), vec![c], "creature or Vehicle cards only");
        act(&mut g, Action::Pick(c));
        settle(&mut g);
        assert_eq!(g.obj(c).zone, Zone::Battlefield, "{name}");
        assert_eq!(counters(&g, c), n, "{name}");
        assert_eq!(hand_len(&g, 0), size - 1);
        assert!(!g.obj(c).tapped);
        ok(&g);
    }
}

#[test]
fn goblin_lackey_puts_a_goblin_permanent_card_from_hand_at_four_seats() {
    let mut g = multi(4);
    let lackey = put(&mut g, 0, "Goblin Lackey");
    let krenko = hand(&mut g, 0, "Krenko, Mob Boss");
    let kindred = hand(&mut g, 0, "Boggart Shenanigans"); // an enchantment, and a Goblin
    for other in ["Grizzly Bears", "Mountain", "Lightning Bolt"] {
        hand(&mut g, 0, other);
    }
    hand(&mut g, 2, "Goblin Chieftain");
    declare(&mut g, &[(lackey, 2)]);
    until_asked(&mut g);
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
    assert_eq!(g.pending, Pending::Decide(0), "its controller chooses");
    assert_eq!(picks(&g), vec![krenko, kindred]);
    assert!(can(&g, Action::No), "you may");
    // Everyone sees that something is being chosen, not from what.
    let want = Decision::W4cAslAsk {
        why: W4cAslWhy::PutCard,
        left: 1,
        card: None,
    };
    assert_eq!(g.decision, Some(want));
    let mut declined = g.clone();
    act(&mut g, Action::Pick(krenko));
    settle(&mut g);
    assert_eq!(g.obj(krenko).zone, Zone::Battlefield);
    assert_eq!(g.obj(krenko).controller, 0);
    assert_eq!(g.obj(kindred).zone, Zone::Hand, "one card");
    act(&mut declined, Action::No);
    settle(&mut declined);
    assert_eq!(declined.obj(krenko).zone, Zone::Hand);
}

#[test]
fn goblin_lackey_triggers_on_noncombat_damage_to_each_player_and_isnt_a_cast() {
    let mut g = multi(4);
    let lackey = put(&mut g, 0, "Goblin Lackey");
    put(&mut g, 0, "Beast Whisperer"); // "Whenever you cast a creature spell, draw a card."
    let goblins: Vec<ObjId> = (0..4).map(|_| hand(&mut g, 0, "Mogg War Marshal")).collect();
    let ignition = hand(&mut g, 0, "Chandra's Ignition");
    let mut n = 0;
    let before = hand_len(&g, 0);
    act(&mut g, Action::Cast(ignition));
    run(&mut g, |g: &Game| {
        if asked(g).is_some() {
            n += 1;
            return Action::Pick(picks(g)[0]);
        }
        pick(t(lackey))(g)
    });
    assert_eq!(life(&g), vec![40, 39, 39, 39]);
    assert_eq!(n, 3, "once for each player damaged");
    let entered = goblins
        .iter()
        .filter(|&&c| g.obj(c).zone == Zone::Battlefield)
        .count();
    assert_eq!(entered, 3);
    assert_eq!(tokens(&g, 0, "Goblin").len(), 3, "their enters triggers");
    assert_eq!(hand_len(&g, 0), before - 4, "no Goblin was cast: nothing drawn");
}

#[test]
fn nothing_is_asked_without_a_card_to_put() {
    let mut g = game2();
    let lackey = put(&mut g, 0, "Goblin Lackey");
    hand(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(lackey, 1)], |g| panic!("asked {:?}", g.decision));
    assert_eq!(life(&g)[1], 39);
}

#[test]
fn silvan_reveler_puts_only_the_land_it_discards_onto_the_battlefield() {
    for land in [true, false] {
        let mut g = game2();
        put(&mut g, 0, "Canyon Jerboa");
        let bear = put(&mut g, 0, "Grizzly Bears");
        graveyard(&mut g, 0, "Forest"); // not this one
        let r = hand(&mut g, 0, "Silvan Reveler");
        let c = hand(&mut g, 0, if land { "Taiga" } else { "Murder" });
        let n = hand_len(&g, 0);
        act(&mut g, Action::Cast(r));
        run(&mut g, |g: &Game| {
            if can(g, Action::Discard(c)) {
                Action::Discard(c)
            } else if can(g, Action::Pick(c)) {
                Action::Pick(c)
            } else {
                first(g)
            }
        });
        assert_eq!(hand_len(&g, 0), n - 1, "cast, drew, discarded");
        if land {
            assert_eq!(g.obj(c).zone, Zone::Battlefield);
            assert!(g.obj(c).tapped);
            assert_eq!(pt(&g, bear), (3, 3), "landfall");
            let l = hand(&mut g, 0, "Forest");
            assert!(can(&g, Action::PlayLand(l)), "it wasn't a land play");
        } else {
            assert_eq!(g.obj(c).zone, Zone::Graveyard);
            assert_eq!(pt(&g, bear), (2, 2));
        }
    }
}

#[test]
fn silvan_reveler_returns_from_the_graveyard_on_landfall_if_paid() {
    for pay in [true, false] {
        let mut g = game2();
        let r = graveyard(&mut g, 0, "Silvan Reveler");
        let l = hand(&mut g, 0, "Forest");
        act(&mut g, Action::PlayLand(l));
        run(&mut g, if pay { yes_or_first } else { no_or_first });
        assert_eq!(g.obj(r).zone, if pay { Zone::Hand } else { Zone::Graveyard });
    }
}

/// The Confluence's combined mode for printed modes `a <= b <= c`.
fn confluence(a: u8, b: u8, c: u8) -> u8 {
    let mut n = 0;
    for x in 0..3 {
        for y in x..3 {
            for z in y..3 {
                if (x, y, z) == (a, b, c) {
                    return n;
                }
                n += 1;
            }
        }
    }
    unreachable!()
}

fn cast_confluence(g: &mut Game, modes: (u8, u8, u8), f: impl FnMut(&Game) -> Action) {
    put(g, 0, "Sol Ring");
    let c = hand(g, 0, "Eldrazi Confluence");
    act(g, Action::CastModal(c, confluence(modes.0, modes.1, modes.2)));
    run(g, f);
}

#[test]
fn eldrazi_confluence_shrinks_blinks_and_makes_a_scion() {
    let mut g = multi(4);
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let visionary = put(&mut g, 2, "Elvish Visionary");
    let n: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    let mut want = vec![theirs, visionary].into_iter();
    cast_confluence(&mut g, (0, 1, 2), |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            Action::Target(Target::Object(want.next().expect("two targets")))
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard, "+3/-3");
    assert_eq!(g.obj(visionary).zone, Zone::Battlefield);
    assert!(g.obj(visionary).tapped, "it returns tapped");
    assert_eq!(g.obj(visionary).controller, 2);
    let after: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(
        after,
        vec![n[0], n[1], n[2] + 1, n[3]],
        "it entered, for its owner"
    );
    assert_eq!(tokens(&g, 0, "Eldrazi Scion").len(), 1);
    ok(&g);
}

#[test]
fn eldrazi_confluence_may_shrink_one_creature_twice() {
    let mut g = game2();
    let big = put(&mut g, 1, "Colossal Dreadmaw");
    let mut n = 0;
    cast_confluence(&mut g, (0, 0, 2), |g: &Game| {
        n += 1;
        assert!(can(g, Action::Target(Target::Object(big))), "again");
        Action::Target(Target::Object(big))
    });
    assert_eq!(n, 2);
    assert_eq!(g.obj(big).zone, Zone::Graveyard, "6 toughness, -3 twice");
}

#[test]
fn a_blink_doesnt_return_a_token_and_a_second_one_misses_the_new_object() {
    let mut g = game2();
    let krenko = put(&mut g, 0, "Krenko, Mob Boss");
    act(&mut g, Action::Activate(krenko, 0));
    settle(&mut g);
    let token = tokens(&g, 0, "Goblin")[0];
    let v = put(&mut g, 0, "Elvish Visionary");
    let n = hand_len(&g, 0);
    let mut want = vec![v, v, token].into_iter();
    cast_confluence(&mut g, (1, 1, 1), |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            Action::Target(Target::Object(want.next().expect("three targets")))
        } else {
            first(g)
        }
    });
    assert!(tokens(&g, 0, "Goblin").is_empty(), "a token doesn't come back");
    assert_eq!(g.obj(v).zone, Zone::Battlefield);
    assert_eq!(hand_len(&g, 0), n + 1, "it left and entered once");
    ok(&g);
}

#[test]
fn a_blinked_permanent_returns_to_its_owner_not_its_controller() {
    let mut g = multi(4);
    let bear = put(&mut g, 2, "Grizzly Bears");
    for _ in 0..2 {
        put(&mut g, 0, "Sol Ring");
    }
    let steal = hand(&mut g, 0, "Control Magic");
    cast_with(&mut g, steal, pick(t(bear)));
    assert_eq!(g.obj(bear).controller, 0);
    cast_confluence(&mut g, (1, 2, 2), pick(t(bear)));
    assert_eq!((g.obj(bear).zone, g.obj(bear).controller), (Zone::Battlefield, 2));
    assert!(g.obj(bear).tapped);
    assert_eq!(g.obj(steal).zone, Zone::Graveyard);
    ok(&g);
}

#[test]
fn a_blinked_auras_owner_chooses_what_it_enchants() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Fire Elemental");
    let slippery = put(&mut g, 3, "Goblin Piledriver"); // protection from blue only
    turn_of(&mut g, 5, 2);
    let pacifism = hand(&mut g, 2, "Pacifism");
    cast_with(&mut g, pacifism, pick(t(mine)));
    turn_of(&mut g, 7, 0);
    put(&mut g, 0, "Sol Ring");
    let c = hand(&mut g, 0, "Eldrazi Confluence");
    act(&mut g, Action::CastModal(c, confluence(1, 2, 2)));
    act(&mut g, Action::Target(Target::Object(pacifism)));
    until_asked(&mut g);
    assert_eq!(asked(&g), Some(W4cAslWhy::AuraHost));
    assert_eq!(g.pending, Pending::Decide(2), "its owner");
    let p = picks(&g);
    assert!(
        p.contains(&mine) && p.contains(&theirs) && p.contains(&slippery),
        "{p:?}"
    );
    assert!(!can(&g, Action::No), "it must enchant something it can");
    act(&mut g, Action::Pick(theirs));
    settle(&mut g);
    let zcc = g.obj(theirs).zcc;
    assert_eq!(g.obj(pacifism).attached_to, Some((theirs, zcc)));
    assert_eq!(g.obj(pacifism).controller, 2);
    assert!(g.obj(pacifism).tapped);
    assert_eq!(
        tokens(&g, 0, "Eldrazi Scion").len(),
        2,
        "the rest of the spell still happens"
    );
    ok(&g);
}

#[test]
fn a_blinked_curse_can_enchant_any_player() {
    let mut g = multi(4);
    let curse = hand(&mut g, 0, "Curse of Opulence");
    cast_with(&mut g, curse, pick(vec![Target::Player(1)]));
    assert_eq!(g.obj(curse).enchanted_player, Some(1));
    cast_confluence(&mut g, (1, 2, 2), |g: &Game| {
        if asked(g).is_some() {
            let l = g.legal_actions();
            assert_eq!(l.len(), 4, "{l:?}");
            Action::ChoosePlayer(3)
        } else {
            pick(t(curse))(g)
        }
    });
    assert_eq!(g.obj(curse).zone, Zone::Battlefield);
    assert_eq!(g.obj(curse).enchanted_player, Some(3));
    ok(&g);
}

#[test]
fn a_blinked_aura_with_nothing_to_enchant_stays_in_exile() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let rancor = hand(&mut g, 0, "Rancor");
    cast_with(&mut g, rancor, pick(t(bear)));
    // The only creature shrinks away, then its Aura is exiled in the same resolution... so blink the
    // creature's Aura while a token is the only creature, and the token first.
    let krenko = put(&mut g, 1, "Krenko, Mob Boss");
    murder(&mut g, krenko);
    let mut want = vec![bear, rancor].into_iter();
    put(&mut g, 0, "Sol Ring");
    let c = hand(&mut g, 0, "Eldrazi Confluence");
    act(&mut g, Action::CastModal(c, confluence(1, 1, 2)));
    run(&mut g, |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            Action::Target(Target::Object(want.next().expect("two targets")))
        } else {
            first(g)
        }
    });
    // The bear is back as a new object before the Aura is blinked, so the Aura can enchant it.
    let zcc = g.obj(bear).zcc;
    assert_eq!(g.obj(rancor).attached_to, Some((bear, zcc)));

    // With no creature at all, an Aura exiled this way stays exiled (CR 303.4g).
    let mut g = game2();
    let krenko = put(&mut g, 0, "Krenko, Mob Boss");
    act(&mut g, Action::Activate(krenko, 0));
    settle(&mut g);
    let token = tokens(&g, 0, "Goblin")[0];
    murder(&mut g, krenko);
    let rancor = hand(&mut g, 0, "Rancor");
    cast_with(&mut g, rancor, pick(t(token)));
    let mut want = vec![token, rancor].into_iter();
    cast_confluence(&mut g, (1, 1, 2), |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            Action::Target(Target::Object(want.next().expect("two targets")))
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(rancor).zone, Zone::Exile);
    ok(&g);
}

#[test]
fn a_blinked_animate_dead_chooses_a_creature_card_in_a_graveyard() {
    let mut g = game2();
    let old = graveyard(&mut g, 0, "Colossal Dreadmaw");
    let dead = hand(&mut g, 0, "Animate Dead");
    cast_with(&mut g, dead, pick(t(old)));
    assert_eq!(g.obj(old).zone, Zone::Battlefield);
    let other = graveyard(&mut g, 1, "Serra Angel");
    cast_confluence(&mut g, (1, 2, 2), |g: &Game| {
        if asked(g).is_some() {
            assert!(picks(g).contains(&other), "{:?}", picks(g));
            Action::Pick(other)
        } else {
            pick(t(dead))(g)
        }
    });
    assert_eq!(
        (g.obj(other).zone, g.obj(other).controller),
        (Zone::Battlefield, 0)
    );
    assert_eq!(g.obj(dead).zone, Zone::Battlefield);
    ok(&g);
}

#[test]
fn worldsouls_rage_puts_up_to_x_lands_from_hand_and_graveyard_tapped() {
    let mut g = multi(4);
    put(&mut g, 0, "Canyon Jerboa");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let (a, b) = (hand(&mut g, 0, "Taiga"), graveyard(&mut g, 0, "Forest"));
    let c = graveyard(&mut g, 0, "Raging Ravine");
    let not_mine = graveyard(&mut g, 2, "Forest");
    let nonland = hand(&mut g, 0, "Murder");
    let rage = hand(&mut g, 0, "Worldsoul's Rage");
    act(&mut g, Action::CastX(rage, 2));
    act(&mut g, Action::Target(Target::Player(2)));
    until_asked(&mut g);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    let p = picks(&g);
    assert!([a, b, c].iter().all(|x| p.contains(x)), "{p:?}");
    assert!(!p.contains(&not_mine) && !p.contains(&nonland));
    assert!(matches!(g.decision, Some(Decision::W4cAslAsk { left: 2, .. })));
    let mut one = g.clone();
    act(&mut g, Action::Pick(a));
    assert_eq!(g.obj(a).zone, Zone::Hand, "they enter together");
    assert!(!picks(&g).contains(&a));
    act(&mut g, Action::Pick(b));
    settle(&mut g);
    for x in [a, b] {
        assert_eq!((g.obj(x).zone, g.obj(x).tapped), (Zone::Battlefield, true));
    }
    assert_eq!(g.obj(c).zone, Zone::Graveyard, "X is 2");
    assert_eq!(pt(&g, bear), (4, 4), "landfall twice");
    let l = hand(&mut g, 0, "Forest");
    assert!(can(&g, Action::PlayLand(l)), "not a land play");
    ok(&g);
    // One, then no more.
    act(&mut one, Action::Pick(b));
    act(&mut one, Action::No);
    settle(&mut one);
    assert_eq!(one.obj(b).zone, Zone::Battlefield);
    assert_eq!(one.obj(a).zone, Zone::Hand);
}

#[test]
fn lands_put_tapped_enter_tapped() {
    let mut g = game2();
    put(&mut g, 0, "Amulet of Vigor");
    let shock = hand(&mut g, 0, "Stomping Ground");
    let rage = hand(&mut g, 0, "Worldsoul's Rage");
    act(&mut g, Action::CastX(rage, 1));
    run(&mut g, ours(vec![Target::Player(1)], vec![Action::Pick(shock)]));
    assert!(!g.obj(shock).tapped, "Amulet of Vigor saw it enter tapped");
    let mut g = game2();
    let shock = hand(&mut g, 0, "Stomping Ground");
    let rage = hand(&mut g, 0, "Worldsoul's Rage");
    act(&mut g, Action::CastX(rage, 1));
    let mut f = ours(vec![Target::Player(1)], vec![Action::Pick(shock)]);
    run(
        &mut g,
        |g: &Game| if can(g, Action::Yes) { Action::Yes } else { f(g) },
    );
    assert!(g.obj(shock).tapped, "paying 2 life doesn't untap it");
    // X = 0: nothing to pick.
    let l = hand(&mut g, 0, "Forest");
    let rage = hand(&mut g, 0, "Worldsoul's Rage");
    act(&mut g, Action::CastX(rage, 0));
    run(&mut g, ours(vec![Target::Player(1)], vec![]));
    assert_eq!(g.obj(l).zone, Zone::Hand);
}

#[test]
fn sorin_grants_and_counters_a_vampire() {
    let mut g = game2();
    let sorin = put(&mut g, 0, "Sorin, Imperious Bloodlord");
    let (v, bear) = (put(&mut g, 0, "Bloodghast"), put(&mut g, 0, "Grizzly Bears"));
    let start = g.obj(sorin).loyalty;
    for (c, n) in [(v, 1), (bear, 0)] {
        let mut h = g.clone();
        act(&mut h, Action::Loyalty(sorin, 0));
        run(&mut h, pick(t(c)));
        assert!(has(&h, c, Keywords::DEATHTOUCH) && has(&h, c, Keywords::LIFELINK));
        assert_eq!(counters(&h, c), n);
        assert_eq!(h.obj(sorin).loyalty, start + 1);
    }
}

#[test]
fn sorin_may_sacrifice_a_vampire_for_damage_and_life() {
    let mut g = multi(4);
    let sorin = put(&mut g, 0, "Sorin, Imperious Bloodlord");
    let v = put(&mut g, 0, "Bloodghast");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 2, "Vampire Nighthawk");
    let mut declined = g.clone();
    act(&mut g, Action::Loyalty(sorin, 1));
    until_asked(&mut g);
    assert_eq!(asked(&g), Some(W4cAslWhy::Sacrifice("Vampire")));
    assert_eq!(g.legal_actions(), vec![Action::Pick(v), Action::No]);
    act(&mut g, Action::Pick(v));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(g.obj(v).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![43, 40, 37, 40]);
    act(&mut declined, Action::Loyalty(sorin, 1));
    until_asked(&mut declined);
    act(&mut declined, Action::No);
    settle(&mut declined);
    assert_eq!(declined.obj(v).zone, Zone::Battlefield);
    assert_eq!(life(&declined), vec![40; 4]);
    // Without a Vampire nothing is asked and nothing happens.
    let mut g = game2();
    let sorin = put(&mut g, 0, "Sorin, Imperious Bloodlord");
    act(&mut g, Action::Loyalty(sorin, 1));
    run(&mut g, |g| panic!("asked {:?}", g.decision));
    assert_eq!(life(&g), vec![40, 40]);
}

#[test]
fn sorin_puts_a_vampire_creature_card() {
    let mut g = game2();
    let sorin = put(&mut g, 0, "Sorin, Imperious Bloodlord");
    let v = hand(&mut g, 0, "Vampire Nighthawk");
    hand(&mut g, 0, "Grizzly Bears");
    g.objects[sorin.0 as usize].loyalty = 4;
    act(&mut g, Action::Loyalty(sorin, 2));
    until_asked(&mut g);
    assert_eq!(picks(&g), vec![v]);
    act(&mut g, Action::Pick(v));
    settle(&mut g);
    assert_eq!(g.obj(v).zone, Zone::Battlefield);
}

#[test]
fn soulstoke_puts_a_hasty_elemental_and_sacrifices_it() {
    let mut g = multi(4);
    let stoke = put(&mut g, 0, "Incandescent Soulstoke");
    let mine = put(&mut g, 0, "Fire Elemental");
    let theirs = put(&mut g, 2, "Fire Elemental");
    assert_eq!((pt(&g, mine), pt(&g, theirs)), ((6, 5), (5, 4)));
    assert_eq!(pt(&g, stoke), (2, 2));
    let m = hand(&mut g, 0, "Mulldrifter");
    hand(&mut g, 0, "Grizzly Bears");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(stoke, 0));
    until_asked(&mut g);
    assert_eq!(picks(&g), vec![m]);
    act(&mut g, Action::Pick(m));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1, "it entered: two cards");
    assert_eq!(pt(&g, m), (3, 3));
    assert!(has(&g, m, Keywords::HASTE));
    attack(&mut g, &[(m, 2)], first);
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
    end_step(&mut g);
    assert_eq!(g.obj(m).zone, Zone::Graveyard);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
    ok(&g);
}

#[test]
fn soulstokes_sacrifice_happens_without_the_soulstoke_but_not_to_a_new_object() {
    for blink in [false, true] {
        let mut g = game2();
        let stoke = put(&mut g, 0, "Incandescent Soulstoke");
        let m = hand(&mut g, 0, "Fire Elemental");
        act(&mut g, Action::Activate(stoke, 0));
        settle(&mut g);
        assert_eq!(g.obj(m).zone, Zone::Battlefield);
        murder(&mut g, stoke);
        if blink {
            let c = hand(&mut g, 0, "Cloudshift");
            cast_with(&mut g, c, pick(t(m)));
        }
        turn_of(&mut g, 4, 1);
        assert_eq!(
            g.obj(m).zone,
            if blink { Zone::Battlefield } else { Zone::Graveyard }
        );
    }
}

#[test]
fn soul_of_windgrace_puts_a_land_from_any_graveyard_under_your_control() {
    let mut g = multi(4);
    let soul = put(&mut g, 0, "Soul of Windgrace");
    let theirs = graveyard(&mut g, 2, "Taiga");
    let mine = graveyard(&mut g, 0, "Forest");
    graveyard(&mut g, 3, "Grizzly Bears");
    declare(&mut g, &[(soul, 1)]);
    until_asked(&mut g);
    let mut p = picks(&g);
    p.sort_by_key(|x| x.0);
    let mut want = vec![theirs, mine];
    want.sort_by_key(|x| x.0);
    assert_eq!(p, want, "land cards in every graveyard");
    act(&mut g, Action::Pick(theirs));
    finish_combat(&mut g);
    let o = g.obj(theirs);
    assert_eq!(
        (o.zone, o.controller, o.owner, o.tapped),
        (Zone::Battlefield, 0, 2, true)
    );
    let strip = put(&mut g, 0, "Strip Mine");
    use_it(&mut g, strip, pick(t(theirs)));
    assert!(
        g.players[2].graveyard.contains(&theirs),
        "to its owner's graveyard"
    );
    // Entering, and declined.
    let mut g = multi(4);
    let l = graveyard(&mut g, 3, "Forest");
    let soul = hand(&mut g, 0, "Soul of Windgrace");
    cast_with(&mut g, soul, no_or_first);
    assert_eq!(g.obj(l).zone, Zone::Graveyard);
}

fn exile_lands_in_hand(g: &mut Game) {
    while let Some(&l) = g.players[0].hand.iter().find(|&&c| g.types_of(c).land) {
        g.objects[l.0 as usize].zone = Zone::Exile;
        g.players[0].hand.retain(|&c| c != l);
        g.exile.push(l);
    }
}

#[test]
fn soul_of_windgrace_discards_lands_for_its_abilities() {
    let mut g = game2();
    let soul = put(&mut g, 0, "Soul of Windgrace");
    hand(&mut g, 0, "Murder");
    exile_lands_in_hand(&mut g);
    let ability = |g: &Game, n: usize| {
        g.legal_actions().into_iter().find(
            |a| matches!(a, Action::Activate(x, k) | Action::ActivateWith(x, k, _) if *x == soul && *k == n),
        )
    };
    assert_eq!(ability(&g, 0), None, "no land card to discard");
    for n in 0..3 {
        let l = hand(&mut g, 0, "Forest");
        let before = hand_len(&g, 0);
        let a = ability(&g, n).expect("a land card to discard");
        act(&mut g, a);
        settle(&mut g);
        assert_eq!(g.obj(l).zone, Zone::Graveyard);
        assert_eq!(hand_len(&g, 0), before - 1 + (n == 1) as usize);
        exile_lands_in_hand(&mut g); // the Plains it drew
    }
    assert_eq!(life(&g)[0], 43);
    assert!(g.obj(soul).tapped && has(&g, soul, Keywords::INDESTRUCTIBLE));
}

#[test]
fn a_blinked_commander_returns() {
    let mut g = game2();
    let bello = (0..g.objects.len() as u32)
        .map(ObjId)
        .find(|&x| g.obj(x).zone == Zone::Command && g.obj(x).owner == 0)
        .expect("a commander");
    act(&mut g, Action::Cast(bello));
    settle(&mut g);
    cast_confluence(&mut g, (1, 2, 2), pick(t(bello)));
    assert_eq!(
        (g.obj(bello).zone, g.obj(bello).controller),
        (Zone::Battlefield, 0)
    );
    assert!(g.obj(bello).tapped);
    ok(&g);
}

// ---------------------------------------------------------------- part 3

#[test]
fn meek_attack_puts_a_small_creature_with_haste_until_the_end_step() {
    let mut g = multi(4);
    let meek = put(&mut g, 0, "Meek Attack");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    let nighthawk = hand(&mut g, 0, "Vampire Nighthawk"); // 2/3
    let lord = hand(&mut g, 0, "Lord of Extinction"); // 0/0 with every graveyard empty
    for big in ["Fire Elemental", "Krenko, Mob Boss", "Smuggler's Copter"] {
        hand(&mut g, 0, big);
    }
    act(&mut g, Action::Activate(meek, 0));
    until_asked(&mut g);
    assert_eq!(picks(&g), vec![bear, nighthawk, lord]);
    act(&mut g, Action::Pick(nighthawk));
    settle(&mut g);
    assert!(has(&g, nighthawk, Keywords::HASTE));
    for _ in 0..3 {
        graveyard(&mut g, 2, "Forest");
    }
    act(&mut g, Action::Activate(meek, 0));
    until_asked(&mut g);
    assert_eq!(picks(&g), vec![bear], "the Lord is 3/3 now");
    act(&mut g, Action::No);
    settle(&mut g);
    attack(&mut g, &[(nighthawk, 2)], first);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    end_step(&mut g);
    assert_eq!(g.obj(nighthawk).zone, Zone::Graveyard);
    ok(&g);
}

#[test]
fn birthday_party_makes_tokens_then_puts_an_equipment_and_an_aura() {
    let mut g = game2();
    let v = hand(&mut g, 0, "Vault 101: Birthday Party");
    cast_with(&mut g, v, first);
    let soldier = tokens(&g, 0, "Human Soldier")[0];
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let split = hand(&mut g, 0, "Bonesplitter");
    let rancor = graveyard(&mut g, 0, "Rancor");
    hand(&mut g, 0, "Sol Ring");
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 1, "Rancor");
    // Chapter II: an Equipment, attached to a creature of yours, or not.
    until_asked(&mut g);
    assert_eq!(g.turn, 5);
    assert_eq!(picks(&g), vec![split, rancor]);
    act(&mut g, Action::Pick(split));
    assert_eq!(g.obj(split).zone, Zone::Battlefield);
    assert!(matches!(g.decision, Some(Decision::LpFAttachEach { what, .. }) if what == split));
    let p = picks(&g);
    assert!(p.contains(&bear) && p.contains(&soldier) && !p.contains(&theirs));
    assert!(can(&g, Action::No), "you may");
    act(&mut g, Action::Pick(bear));
    settle(&mut g);
    assert_eq!(pt(&g, bear), (4, 2));
    // Chapter III: an Aura from the graveyard, on any creature it can enchant.
    until_asked(&mut g);
    assert_eq!(g.turn, 7);
    assert_eq!(picks(&g), vec![rancor]);
    act(&mut g, Action::Pick(rancor));
    assert_eq!(asked(&g), Some(W4cAslWhy::AuraHost));
    assert!(can(&g, Action::Pick(theirs)));
    act(&mut g, Action::Pick(soldier));
    settle(&mut g);
    assert_eq!(pt(&g, soldier), (3, 1));
    assert_eq!(g.obj(v).zone, Zone::Graveyard);
    ok(&g);
}

#[test]
fn moira_and_teshar_returns_a_permanent_card_for_a_turn() {
    let mut g = game2();
    put(&mut g, 0, "Moira and Teshar");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let land = graveyard(&mut g, 0, "Forest");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let theirs = graveyard(&mut g, 1, "Grizzly Bears");
    let ring = hand(&mut g, 0, "Sol Ring");
    act(&mut g, Action::Cast(ring));
    run(&mut g, |g: &Game| {
        let o = object_targets(g);
        assert!(o.contains(&bear), "{o:?}");
        assert!(![land, bolt, theirs].iter().any(|x| o.contains(x)), "{o:?}");
        Action::Target(Target::Object(bear))
    });
    assert_eq!(g.obj(bear).zone, Zone::Battlefield);
    assert!(has(&g, bear, Keywords::HASTE));
    // An Aura: what it enchants is chosen, and it's exiled if it would leave.
    let rancor = graveyard(&mut g, 0, "Rancor");
    let ring = hand(&mut g, 0, "Sol Ring");
    act(&mut g, Action::Cast(ring));
    run(&mut g, ours(t(rancor), vec![Action::Pick(bear)]));
    let zcc = g.obj(bear).zcc;
    assert_eq!(g.obj(rancor).attached_to, Some((bear, zcc)));
    assert_eq!(pt(&g, bear), (4, 2));
    let n = hand(&mut g, 0, "Naturalize");
    cast_with(&mut g, n, pick(t(rancor)));
    assert_eq!(g.obj(rancor).zone, Zone::Exile);
    end_step(&mut g);
    assert_eq!(g.obj(bear).zone, Zone::Exile);
    ok(&g);
}

// ---------------------------------------------------------------- the decision, and other cards

/// `Decision::W4cAslAsk`: each reason is reached, has legal actions, all of kinds the site knows,
/// and answering it does what it says.
#[test]
fn every_reason_of_the_lanes_decision_can_be_answered() {
    fn known(g: &Game) {
        let l = g.legal_actions();
        assert!(!l.is_empty());
        for a in l {
            match a {
                Action::Pick(_) | Action::No | Action::ChoosePlayer(_) => {}
                other => panic!("{other:?} isn't an answer to {:?}", g.decision),
            }
        }
    }
    // PutCard.
    let mut g = game2();
    let oviya = put(&mut g, 0, "Oviya, Automech Artisan");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(oviya, 0));
    until_asked(&mut g);
    assert_eq!(asked(&g), Some(W4cAslWhy::PutCard));
    known(&g);
    act(&mut g, Action::Pick(bear));
    assert_eq!(asked(&g), None);
    assert_eq!(g.obj(bear).zone, Zone::Battlefield);
    // Sacrifice.
    let sorin = put(&mut g, 0, "Sorin, Imperious Bloodlord");
    let v = put(&mut g, 0, "Bloodghast");
    act(&mut g, Action::Loyalty(sorin, 1));
    until_asked(&mut g);
    assert_eq!(asked(&g), Some(W4cAslWhy::Sacrifice("Vampire")));
    known(&g);
    act(&mut g, Action::Pick(v));
    settle(&mut g);
    assert_eq!(g.obj(v).zone, Zone::Graveyard);
    // AuraHost.
    let rancor = hand(&mut g, 0, "Rancor");
    cast_with(&mut g, rancor, pick(t(oviya)));
    put(&mut g, 0, "Sol Ring");
    let c = hand(&mut g, 0, "Eldrazi Confluence");
    act(&mut g, Action::CastModal(c, confluence(1, 2, 2)));
    act(&mut g, Action::Target(Target::Object(rancor)));
    until_asked(&mut g);
    assert_eq!(asked(&g), Some(W4cAslWhy::AuraHost));
    known(&g);
    act(&mut g, Action::Pick(bear));
    settle(&mut g);
    let zcc = g.obj(bear).zcc;
    assert_eq!(g.obj(rancor).attached_to, Some((bear, zcc)));
}

/// The hooks, with this lane's cards in the game but not involved: existing cards do exactly what they
/// do without them.
#[test]
fn existing_cards_are_unchanged_at_the_hooks() {
    let play = |lane: bool| {
        let mut g = multi(4);
        assert!(!g.asl.on && !g.asl.graveyard);
        for name in ["Goblin Lackey", "Anger", "Combat Research"] {
            // In seat 3's hand: the same number of cards either way.
            hand(&mut g, 3, if lane { name } else { "Grizzly Bears" });
        }
        assert_eq!((g.asl.on, g.asl.graveyard), (lane, lane));
        let bear = put(&mut g, 0, "Grizzly Bears");
        let krenko = put(&mut g, 0, "Krenko, Mob Boss");
        let theirs = put(&mut g, 2, "Grizzly Bears");
        let boots = put(&mut g, 0, "Lightning Greaves");
        use_it(&mut g, boots, pick(t(krenko)));
        let new = fresh(&mut g, 0, "Grizzly Bears");
        assert!(has(&g, krenko, Keywords::HASTE) && !has(&g, new, Keywords::HASTE));
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(t(theirs)));
        attack(&mut g, &[(bear, 2), (krenko, 1)], first);
        end_step(&mut g);
        let hands: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
        assert_eq!(life(&g), vec![40, 37, 38, 40]);
        assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
        ok(&g);
        (life(&g), hands, g.battlefield.len(), g.turn)
    };
    assert_eq!(play(false), play(true));
}

// ---------------------------------------------------------------- from the review

/// An opponent's guess at the hidden cards (`Game::determinize`) while a put is going on: a card
/// already chosen from the hand keeps what it is.
#[test]
fn a_card_chosen_from_the_hand_keeps_its_identity_for_an_opponent() {
    for seed in 0..8 {
        // The second of two lands is being chosen.
        let mut g = multi(4);
        let taiga = hand(&mut g, 0, "Taiga");
        graveyard(&mut g, 0, "Forest");
        let rage = hand(&mut g, 0, "Worldsoul's Rage");
        act(&mut g, Action::CastX(rage, 2));
        act(&mut g, Action::Target(Target::Player(2)));
        until_asked(&mut g);
        act(&mut g, Action::Pick(taiga));
        g.determinize(1, seed);
        assert_eq!(g.def_of(taiga).name, "Taiga");
        // What an Aura will enchant is being chosen.
        let mut g = game2();
        let bear = put(&mut g, 0, "Grizzly Bears");
        let v = hand(&mut g, 0, "Vault 101: Birthday Party");
        cast_with(&mut g, v, first);
        let rancor = hand(&mut g, 0, "Rancor");
        until_asked(&mut g);
        act(&mut g, Action::Pick(rancor));
        assert_eq!(asked(&g), Some(W4cAslWhy::AuraHost));
        g.determinize(1, seed);
        assert!(can(&g, Action::Pick(bear)));
        act(&mut g, Action::Pick(bear));
        settle(&mut g);
        assert_eq!(pt(&g, bear), (4, 2));
    }
}
