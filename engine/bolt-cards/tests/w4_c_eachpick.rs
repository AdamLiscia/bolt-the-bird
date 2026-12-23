//! Cards push 4, core lane eachpick. Scripts in src/scripts/w4_c_eachpick.rs, engine piece in
//! bolt-core/src/game/w4c_eachpick.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

/// Takes each of `want` that is offered, in order, then stops choosing.
fn only(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&x| Action::Target(Target::Object(x)))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| if l.contains(&Action::No) { Action::No } else { l[0] })
    }
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn pt(g: &Game, c: ObjId) -> (i32, i32) {
    (g.power(c), g.toughness(c))
}

/// `answer` when it's legal, else what `f` says.
fn or_else(answer: Action, f: impl Fn(&Game) -> Action) -> impl FnMut(&Game) -> Action {
    move |g: &Game| if can(g, answer) { answer } else { f(g) }
}

/// Seat 0 controls `c`, which seat `p` owns.
fn stolen(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = put(g, p, name);
    g.objects[c.0 as usize].controller = 0;
    c
}

/// Seat 0's creatures attack seat `q`; what triggers on that resolves, answered by `f`.
fn attack(g: &mut Game, who: &[ObjId], q: usize, f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

/// The rest of combat with these blocks (blocker, attacker), to the second main phase.
fn to_main2(g: &mut Game, blocks: &[(ObjId, ObjId)], mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != Step::Main2 || !matches!(g.pending, Pending::Priority(_)) || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 1000, "stuck at {:?} {:?}", g.pending, g.step);
        let block = blocks
            .iter()
            .map(|&(blocker, attacker)| Action::Block { blocker, attacker })
            .find(|&a| can(g, a));
        let a = match g.pending {
            Pending::DeclareBlockers(_) => block.unwrap_or(Action::FinishBlocks),
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Everyone passes until seat `q` has priority, in the same step.
fn priority_to(g: &mut Game, q: usize) {
    let step = g.step;
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
        assert_eq!(g.step, step, "seat {q} never had priority");
    }
}

fn untap(g: &mut Game, c: ObjId) {
    g.objects[c.0 as usize].tapped = false;
}

fn tap_lands(g: &mut Game, p: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.def_of(x).types.land).collect();
    for x in lands {
        g.objects[x.0 as usize].tapped = true;
    }
}

fn murder(g: &mut Game, c: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, only(vec![c]));
}

/// The player asked now, if a decision is waiting.
fn asked(g: &Game) -> Option<usize> {
    match g.pending {
        Pending::Decide(q) => Some(q),
        _ => None,
    }
}

/// Picks what's listed for the player asked, in order; else the first legal answer. Notes who was
/// asked.
fn picks<'a>(want: &'a [ObjId], order: &'a mut Vec<usize>) -> impl FnMut(&Game) -> Action + 'a {
    move |g: &Game| {
        let l = g.legal_actions();
        let a = want.iter().map(|&c| Action::Pick(c)).find(|a| l.contains(a));
        if let (Some(q), Some(_)) = (asked(g), a) {
            order.push(q);
        }
        a.unwrap_or(l[0])
    }
}

/// The creatures seat `p` controls.
fn creatures(g: &Game, p: usize) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).types.creature).collect()
}

/// Seat 0's next upkeep, with its trigger waiting to resolve.
fn next_upkeep(g: &mut Game) {
    let turn = g.turn + g.n_players() as u32;
    advance(g, |g| {
        (g.turn, g.step) == (turn, Step::Upkeep) && !g.items.is_empty()
    });
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn all_seats(n: usize) -> Vec<usize> {
    (0..n).collect()
}

#[test]
fn every_lane_eachpick_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_EACHPICK_SCRIPTED {
        supported(name);
    }
}

// ---------------------------------------------------------------- other lanes' pieces

#[test]
fn grave_upheaval_reanimates_with_lasting_haste_and_cycles_for_a_basic() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bear = graveyard(&mut g, n - 1, "Grizzly Bears");
        let c = hand(&mut g, 0, "Grave Upheaval");
        cast_with(&mut g, c, only(vec![bear]));
        assert_eq!((zone(&g, bear), g.obj(bear).controller), (Zone::Battlefield, 0));
        assert!(g.keywords(bear).has(Keywords::HASTE));
        let turn = g.turn + n as u32;
        turn_of(&mut g, turn, 0);
        assert!(g.keywords(bear).has(Keywords::HASTE), "no duration");
        let c = hand(&mut g, 0, "Grave Upheaval");
        let before = g.players[0].hand.len();
        act(&mut g, Action::Activate(c, 0));
        assert_eq!(zone(&g, c), Zone::Graveyard);
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), before, "a basic land for the card");
    }
}

#[test]
fn constable_of_the_realm_renowns_once_and_exiles_until_it_leaves() {
    for n in [2, 4] {
        let mut g = multi(n);
        let con = put(&mut g, 0, "Constable of the Realm");
        let bear = put(&mut g, n - 1, "Grizzly Bears");
        let land = named(&g, n - 1, "Forest")[0];
        attack(&mut g, &[con], n - 1, first);
        to_main2(&mut g, &[], |g| {
            let offered = object_targets(g);
            if !offered.is_empty() {
                assert!(
                    !offered.contains(&con) && !offered.contains(&land),
                    "another nonland"
                );
            }
            only(vec![bear])(g)
        });
        assert_eq!(pt(&g, con), (5, 5));
        assert_eq!(zone(&g, bear), Zone::Exile);
        murder(&mut g, con);
        assert_eq!(
            (zone(&g, bear), g.obj(bear).controller),
            (Zone::Battlefield, n - 1)
        );
        // "Up to one": it can exile nothing.
        let con = put(&mut g, 0, "Constable of the Realm");
        let turn = g.turn + n as u32;
        turn_of(&mut g, turn, 0);
        attack(&mut g, &[con], 1, first);
        to_main2(&mut g, &[], only(vec![]));
        assert_eq!((pt(&g, con), zone(&g, bear)), ((5, 5), Zone::Battlefield));
    }
}

#[test]
fn heaven_hits_fliers_and_earth_hits_the_rest() {
    for n in [2, 4] {
        let mut g = multi(n);
        let angel = put(&mut g, n - 1, "Serra Angel");
        let bird = put(&mut g, 0, "Birds of Paradise");
        let bear = put(&mut g, n - 1, "Grizzly Bears");
        let c = hand(&mut g, 0, "Heaven // Earth");
        act(&mut g, Action::CastX(c, 3));
        settle(&mut g);
        assert_eq!(
            [angel, bird, bear].map(|x| zone(&g, x)),
            [Zone::Battlefield, Zone::Graveyard, Zone::Battlefield]
        );
        assert_eq!(g.obj(angel).damage, 3);
        assert_eq!(zone(&g, c), Zone::Graveyard);
        act(&mut g, Action::CastOmen(c));
        run(&mut g, |g| or_else(Action::Amount(2), first)(g));
        assert_eq!((zone(&g, bear), g.obj(angel).damage), (Zone::Graveyard, 3));
        assert_eq!(zone(&g, c), Zone::Exile, "aftermath");
    }
}

#[test]
fn oros_burns_each_nonwhite_creature_if_you_pay() {
    for n in [2, 4] {
        for pay in [true, false] {
            let mut g = multi(n);
            let oros = put(&mut g, 0, "Oros, the Avenger");
            let bear = put(&mut g, n - 1, "Grizzly Bears");
            let lion = put(&mut g, n - 1, "Savannah Lions");
            let memnite = put(&mut g, 0, "Memnite");
            attack(&mut g, &[oros], n - 1, first);
            to_main2(&mut g, &[], if pay { yes_or_first } else { no_or_first });
            let burned = if pay { Zone::Graveyard } else { Zone::Battlefield };
            assert_eq!([bear, memnite].map(|x| zone(&g, x)), [burned; 2]);
            assert_eq!([oros, lion].map(|x| zone(&g, x)), [Zone::Battlefield; 2], "white");
        }
    }
}

#[test]
fn oonas_blackguard_grows_other_rogues_and_the_player_hit_discards() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Oona's Blackguard");
        let c = hand(&mut g, 0, "Invisible Stalker");
        cast_with(&mut g, c, first);
        assert_eq!(g.obj(c).counters, 1);
        let plain = put(&mut g, 0, "Memnite");
        let turn = g.turn + n as u32;
        turn_of(&mut g, turn, 0);
        let hands: Vec<usize> = (0..n).map(|p| g.players[p].hand.len()).collect();
        attack(&mut g, &[c, plain], n - 1, first);
        to_main2(&mut g, &[], first);
        for p in 0..n {
            let lost = usize::from(p == n - 1);
            assert_eq!(g.players[p].hand.len(), hands[p] - lost, "seat {p} of {n}: once");
        }
    }
}

// ---------------------------------------------------------------- each player

#[test]
fn tempt_with_vengeance_makes_x_more_for_each_opponent_who_accepts() {
    for n in [2, 4] {
        for accept in [vec![], vec![1], all_seats(n)] {
            let mut g = multi(n);
            let c = hand(&mut g, 0, "Tempt with Vengeance");
            act(&mut g, Action::CastX(c, 2));
            let mut order = Vec::new();
            run(&mut g, |g| {
                let q = asked(g).expect("only the offers are asked");
                assert_eq!(tokens(g, 0, "Elemental").len(), 2, "yours come first");
                order.push(q);
                if accept.contains(&q) {
                    Action::Yes
                } else {
                    Action::No
                }
            });
            assert_eq!(order, (1..n).collect::<Vec<_>>());
            let yes = accept.iter().filter(|&&q| q != 0).count();
            assert_eq!(tokens(&g, 0, "Elemental").len(), 2 + 2 * yes);
            for q in 1..n {
                let made = tokens(&g, q, "Elemental");
                assert_eq!(made.len(), if accept.contains(&q) { 2 } else { 0 });
                assert!(made.iter().all(|&x| g.keywords(x).has(Keywords::HASTE)));
            }
        }
    }
}

#[test]
fn augusta_counts_the_nonland_cards_exiled() {
    for n in [2, 4] {
        let mut g = multi(n);
        let augusta = put(&mut g, 0, "Augusta, Order Returned");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let mine = graveyard(&mut g, 0, "Sol Ring");
        let kept = graveyard(&mut g, 0, "Mind Stone");
        let theirs = graveyard(&mut g, 1, "Shock");
        if n == 4 {
            graveyard(&mut g, 2, "Forest"); // a land; seat 3 has no card
        }
        let mut order = Vec::new();
        let mut aimed = false;
        attack(&mut g, &[augusta, bear], 1, |g| {
            if !object_targets(g).is_empty() {
                assert_eq!(object_targets(g).len(), 2, "attacking creatures");
                aimed = true;
                return Action::Target(obj(bear));
            }
            picks(&[mine], &mut order)(g)
        });
        assert!(aimed);
        assert_eq!(order, [0], "only seat 0 has a choice");
        assert_eq!([mine, theirs].map(|c| zone(&g, c)), [Zone::Exile; 2]);
        assert_eq!(zone(&g, kept), Zone::Graveyard);
        assert_eq!(g.obj(bear).counters, 2);
    }
}

#[test]
fn augusta_does_nothing_more_when_only_lands_are_exiled() {
    for n in [2, 4] {
        let mut g = multi(n);
        let augusta = put(&mut g, 0, "Augusta, Order Returned");
        let land = graveyard(&mut g, 1, "Forest");
        attack(&mut g, &[augusta], 1, |_| panic!("nothing to choose"));
        assert_eq!((zone(&g, land), g.obj(augusta).counters), (Zone::Exile, 0));
    }
}

#[test]
fn struggle_counts_your_lands_and_survive_shuffles_every_graveyard_in() {
    for n in [2, 4] {
        let mut g = multi(n);
        let wall = put(&mut g, n - 1, "Gigantosaurus");
        let c = hand(&mut g, 0, "Struggle // Survive");
        cast_with(&mut g, c, only(vec![wall]));
        assert_eq!(zone(&g, wall), Zone::Graveyard, "25 lands");
        let mine = graveyard(&mut g, 0, "Shock");
        let libraries: Vec<usize> = (0..n).map(|p| g.players[p].library.len()).collect();
        act(&mut g, Action::CastOmen(c));
        settle(&mut g);
        assert_eq!([wall, mine].map(|c| zone(&g, c)), [Zone::Library; 2]);
        assert_eq!(zone(&g, c), Zone::Exile);
        for p in 0..n {
            let more = usize::from(p == 0) + usize::from(p == n - 1);
            assert_eq!(g.players[p].library.len(), libraries[p] + more);
            assert!(g.players[p].graveyard.is_empty());
        }
    }
}

#[test]
fn legate_lanius_takes_a_tenth_rounded_up() {
    for n in [2, 4] {
        let mut g = multi(n);
        let many: Vec<ObjId> = (0..11).map(|_| put(&mut g, 1, "Grizzly Bears")).collect();
        let one = (n == 4).then(|| put(&mut g, 2, "Memnite"));
        let mine = put(&mut g, 0, "Memnite");
        let c = hand(&mut g, 0, "Legate Lanius, Caesar's Ace");
        let want = [many[3], many[7]];
        let mut order = Vec::new();
        cast_with(&mut g, c, picks(&want, &mut order));
        assert_eq!(order, [1, 1], "eleven creatures: two");
        assert_eq!(want.map(|x| zone(&g, x)), [Zone::Graveyard; 2]);
        assert_eq!(creatures(&g, 1).len(), 9);
        if let Some(x) = one {
            assert_eq!(zone(&g, x), Zone::Graveyard, "one creature: that one");
        }
        assert_eq!(zone(&g, mine), Zone::Battlefield);
        assert_eq!(g.obj(c).counters, if n == 4 { 3 } else { 2 });
    }
}

#[test]
fn mog_dances_with_what_was_discarded() {
    for n in [2, 4] {
        for (creature, other) in [(true, true), (true, false), (false, true), (false, false)] {
            let mut g = multi(n);
            let mog = put(&mut g, 0, "Mog, Moogle Warrior");
            for p in 0..n {
                g.players[p].hand.clear();
            }
            let bear = hand(&mut g, 0, "Grizzly Bears");
            let shock = hand(&mut g, n - 1, "Shock");
            let mut want = Vec::new();
            want.extend(creature.then_some(bear));
            want.extend(other.then_some(shock));
            advance(&mut g, |g| g.step == Step::End && !g.items.is_empty());
            let mut discarded_before = 0;
            run(&mut g, |g| {
                discarded_before += g.players.iter().map(|p| p.graveyard.len()).sum::<usize>();
                let l = g.legal_actions();
                let a = want.iter().map(|&c| Action::Pick(c)).find(|a| l.contains(a));
                a.unwrap_or(Action::No)
            });
            assert_eq!(discarded_before, 0, "the cards are discarded together");
            assert_eq!(zone(&g, bear) == Zone::Graveyard, creature);
            assert_eq!(zone(&g, shock) == Zone::Graveyard, other);
            // A discarded card is replaced.
            assert_eq!([0, n - 1].map(|p| g.players[p].hand.len()), [1, 1]);
            let made = tokens(&g, 0, "Moogle");
            assert_eq!(made.len(), usize::from(creature));
            for x in made.into_iter().chain([mog]) {
                assert_eq!(g.obj(x).counters, i32::from(other));
                assert!(g.keywords(x).has(Keywords::LIFELINK));
            }
        }
    }
}

#[test]
fn selective_obliteration_keeps_each_players_own_color_and_colorless() {
    for n in [2, 4] {
        let mut g = multi(n);
        // Seat 0 names white, seat 1 green, the others blue.
        let mine =
            ["Savannah Lions", "Grizzly Bears", "Sol Ring", "Oros, the Avenger"].map(|c| put(&mut g, 0, c));
        let theirs = ["Savannah Lions", "Grizzly Bears", "Memnite"].map(|c| put(&mut g, 1, c));
        let c = hand(&mut g, 0, "Selective Obliteration");
        let mut order = Vec::new();
        cast_with(&mut g, c, |g| {
            let q = asked(g).expect("a color");
            assert_eq!(g.legal_actions().len(), 5);
            order.push(q);
            Action::Mode([0, 4, 1, 1][q])
        });
        assert_eq!(order, all_seats(n));
        let (kept, gone) = (Zone::Battlefield, Zone::Exile);
        assert_eq!(mine.map(|x| zone(&g, x)), [kept, gone, kept, gone]);
        assert_eq!(theirs.map(|x| zone(&g, x)), [gone, kept, kept]);
        assert_eq!(named(&g, 0, "Forest").len(), 5, "lands are colorless");
    }
}

#[test]
fn death_by_dragons_skips_the_target_only() {
    for n in [2, 4] {
        for t in [0, n - 1] {
            let mut g = multi(n);
            let c = hand(&mut g, 0, "Death by Dragons");
            cast_with(&mut g, c, pick(vec![Target::Player(t)]));
            for p in 0..n {
                let made = tokens(&g, p, "Dragon");
                assert_eq!(made.len(), usize::from(p != t), "seat {p} of {n}");
                assert!(made.iter().all(|&x| pt(&g, x) == (5, 5)));
            }
        }
    }
}

#[test]
fn discovery_draws_and_dispersal_returns_the_greatest_then_discards() {
    for n in [2, 4] {
        let mut g = multi(n);
        let c = hand(&mut g, 0, "Discovery // Dispersal");
        let before = g.players[0].hand.len();
        cast_with(&mut g, c, first);
        assert_eq!(g.players[0].hand.len(), before, "one card drawn for it");
        for p in 1..n {
            g.players[p].hand.clear();
        }
        let mine = put(&mut g, 0, "Colossal Dreadmaw");
        let small = put(&mut g, 1, "Mind Stone");
        let two = [put(&mut g, 1, "Serra Angel"), put(&mut g, 1, "Gigantosaurus")];
        let last = (n == 4).then(|| put(&mut g, 3, "Memnite"));
        let c = hand(&mut g, 0, "Discovery // Dispersal");
        act(&mut g, Action::CastOmen(c));
        let mut offered = Vec::new();
        run(&mut g, |g| {
            let l = g.legal_actions();
            offered.push((asked(g), l.clone()));
            or_else(Action::Pick(two[1]), first)(g)
        });
        assert_eq!(
            offered.len(),
            1,
            "seat 1's two of mana value 5 are the only choice"
        );
        assert_eq!(offered[0], (Some(1), two.map(Action::Pick).to_vec()));
        // Returned, then discarded: the only card in hand.
        assert_eq!(zone(&g, two[1]), Zone::Graveyard);
        assert_eq!([two[0], small, mine].map(|x| zone(&g, x)), [Zone::Battlefield; 3]);
        if let Some(x) = last {
            assert_eq!(zone(&g, x), Zone::Graveyard);
        }
    }
}

#[test]
fn foreboding_steamboat_holds_two_creatures_of_each_player() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = [0; 3].map(|_| put(&mut g, 1, "Grizzly Bears"));
        let mine = put(&mut g, 0, "Serra Angel");
        put(&mut g, 0, "Smuggler's Copter");
        let c = hand(&mut g, 0, "Foreboding Steamboat");
        let want = [bears[0], bears[2]];
        let mut order = Vec::new();
        cast_with(&mut g, c, picks(&want, &mut order));
        assert_eq!(order, [1, 1]);
        assert_eq!([bears[0], bears[2], mine].map(|x| zone(&g, x)), [Zone::Exile; 3]);
        assert_eq!(zone(&g, bears[1]), Zone::Battlefield);

        // It attacks: one of the cards to its owner's graveyard, and you investigate.
        let crew = put(&mut g, 0, "Colossal Dreadmaw");
        let turn = g.turn + n as u32;
        turn_of(&mut g, turn, 0);
        let crews = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::Activate(x, _) | Action::ActivateWith(x, _, _) if *x == c));
        act(&mut g, crews.expect("crew 2"));
        run(&mut g, |g| or_else(Action::Pick(crew), first)(g));
        attack(&mut g, &[c], 1, |g| or_else(Action::Pick(bears[0]), first)(g));
        assert_eq!(zone(&g, bears[0]), Zone::Graveyard);
        assert_eq!(tokens(&g, 0, "Clue").len(), 1);

        to_main2(&mut g, &[], first);
        g.objects[c.0 as usize].tapped = false;
        let shatter = hand(&mut g, 0, "Disenchant");
        cast_with(&mut g, shatter, only(vec![c]));
        assert_eq!(zone(&g, c), Zone::Graveyard);
        assert_eq!([bears[2], mine].map(|x| zone(&g, x)), [Zone::Battlefield; 2]);
        assert_eq!([bears[2], mine].map(|x| g.obj(x).controller), [1, 0]);
        assert_eq!(zone(&g, bears[0]), Zone::Graveyard, "it stays there");
    }
}

#[test]
fn harsh_mercy_spares_the_chosen_types() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let angel = put(&mut g, 1, "Serra Angel");
        let cat = put(&mut g, 1, "Savannah Lions");
        let every = put(&mut g, 0, "Changeling Outcast");
        let ring = put(&mut g, 1, "Sol Ring");
        let c = hand(&mut g, 0, "Harsh Mercy");
        let mut order = Vec::new();
        cast_with(&mut g, c, |g| {
            let q = asked(g).expect("a creature type");
            order.push(q);
            let Some(Decision::ChooseCreatureType { options, .. }) = &g.decision else {
                panic!("{:?}", g.decision);
            };
            let want = if q == 0 { "Bear" } else { "Angel" };
            Action::Mode(
                options
                    .iter()
                    .position(|o| o == want)
                    .expect("on the battlefield") as u8,
            )
        });
        assert_eq!(order, all_seats(n));
        assert_eq!(
            [bear, angel, every, ring].map(|x| zone(&g, x)),
            [Zone::Battlefield; 4]
        );
        assert_eq!(zone(&g, cat), Zone::Graveyard);
    }
}

#[test]
fn sylvan_offering_can_help_two_different_opponents() {
    for n in [2, 4] {
        let mut g = multi(n);
        let c = hand(&mut g, 0, "Sylvan Offering");
        act(&mut g, Action::CastX(c, 3));
        let mut asked = 0;
        run(&mut g, |g| {
            asked += 1;
            or_else(Action::ChoosePlayer(asked), first)(g)
        });
        let (a, b) = if n == 2 { (1, 1) } else { (1, 2) };
        assert_eq!(asked, if n == 2 { 0 } else { 2 });
        for p in 0..n {
            let big = tokens(&g, p, "Treefolk");
            assert_eq!(big.len(), usize::from(p == 0 || p == a), "seat {p} of {n}");
            assert!(big.iter().all(|&x| pt(&g, x) == (3, 3)));
            let elves = tokens(&g, p, "Elf Warrior");
            assert_eq!(elves.len(), if p == 0 || p == b { 3 } else { 0 });
        }
    }
}

#[test]
fn reign_of_the_pit_adds_up_the_power_sacrificed() {
    for n in [2, 4] {
        let mut g = multi(n);
        let (bear, angel) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Serra Angel"));
        let maw = put(&mut g, 1, "Colossal Dreadmaw");
        let c = hand(&mut g, 0, "Reign of the Pit");
        let mut order = Vec::new();
        cast_with(&mut g, c, picks(&[bear], &mut order));
        assert_eq!(order, [0], "seat 1 has only one");
        assert_eq!([bear, maw].map(|x| zone(&g, x)), [Zone::Graveyard; 2]);
        assert_eq!(zone(&g, angel), Zone::Battlefield);
        let demon = tokens(&g, 0, "Demon");
        assert_eq!(demon.len(), 1);
        assert_eq!(pt(&g, demon[0]), (8, 8));
        assert!(g.keywords(demon[0]).has(Keywords::FLYING));
    }
}

#[test]
fn scythe_specter_punishes_the_greatest_mana_value() {
    for n in [2, 4] {
        let mut g = multi(n);
        let specter = put(&mut g, 0, "Scythe Specter");
        let cards = ["Serra Angel", "Gigantosaurus", "Shock"];
        for p in 1..n {
            g.players[p].hand.clear();
            hand(&mut g, p, cards[p - 1]);
        }
        let mine = g.players[0].hand.len();
        attack(&mut g, &[specter], n - 1, first);
        let before = life(&g);
        to_main2(&mut g, &[], first);
        let mut want = before;
        want[n - 1] -= 4; // the damage
        for p in 1..n {
            assert!(g.players[p].hand.is_empty());
            if p <= 2 {
                want[p] -= 5; // both have the greatest
            }
        }
        assert_eq!(life(&g), want);
        assert_eq!(g.players[0].hand.len(), mine);
    }
}

#[test]
fn protection_racket_goes_around_the_table() {
    for n in [2, 4] {
        for pays in [true, false] {
            let mut g = multi(n);
            put(&mut g, 0, "Protection Racket");
            next_upkeep(&mut g);
            // Top first: a mana value of 5, then 3, then 0.
            let land = library(&mut g, 0, "Forest");
            let spell = library(&mut g, 0, "Divination");
            let angel = library(&mut g, 0, "Serra Angel");
            let cards = [angel, spell, land];
            let (before, held) = (life(&g), g.players[0].hand.len());
            let mut order = Vec::new();
            run(&mut g, |g| {
                order.push(asked(g).expect("may pay"));
                if pays {
                    Action::Yes
                } else {
                    Action::No
                }
            });
            assert_eq!(order, (1..n).collect::<Vec<_>>());
            for q in 1..n {
                let c = cards[q - 1];
                assert_eq!(zone(&g, c), if pays { Zone::Exile } else { Zone::Hand });
                let paid = if pays { [5, 3, 0][q - 1] } else { 0 };
                assert_eq!(g.players[q].life, before[q] - paid);
            }
            assert_eq!(g.players[0].hand.len(), held + if pays { 0 } else { n - 1 });
        }
    }
}

#[test]
fn protection_racket_asks_nobody_who_cannot_pay() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Protection Racket");
        next_upkeep(&mut g);
        for _ in 1..n {
            library(&mut g, 0, "Serra Angel");
        }
        for p in 1..n {
            g.players[p].life = 4;
        }
        let held = g.players[0].hand.len();
        run(&mut g, |_| panic!("4 life can't pay 5"));
        assert_eq!(g.players[0].hand.len(), held + n - 1);
    }
}

#[test]
fn infernal_offering_draws_for_who_sacrificed_and_returns_one_each() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = graveyard(&mut g, n - 1, "Serra Angel");
        let other = graveyard(&mut g, n - 1, "Memnite");
        let hands: Vec<usize> = (0..n).map(|p| g.players[p].hand.len()).collect();
        let c = hand(&mut g, 0, "Infernal Offering");
        // The last seat is chosen both times; it has no creature to sacrifice.
        cast_with(&mut g, c, |g| {
            let want = [Action::ChoosePlayer(n - 1), Action::Pick(theirs)];
            let l = g.legal_actions();
            want.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
        });
        assert_eq!(g.players[0].hand.len(), hands[0] + 2);
        for p in 1..n {
            assert_eq!(g.players[p].hand.len(), hands[p], "seat {p} sacrificed nothing");
        }
        assert_eq!([bear, theirs].map(|x| zone(&g, x)), [Zone::Battlefield; 2]);
        assert_eq!([bear, theirs].map(|x| g.obj(x).controller), [0, n - 1]);
        assert_eq!(zone(&g, other), Zone::Graveyard);
    }
}

#[test]
fn duskmantle_seer_gives_each_player_their_top_card_for_life() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Duskmantle Seer");
        next_upkeep(&mut g);
        let names = ["Serra Angel", "Shock", "Forest", "Divination"];
        let tops: Vec<ObjId> = (0..n).map(|p| library(&mut g, p, names[p])).collect();
        let before = life(&g);
        settle(&mut g);
        for p in 0..n {
            assert_eq!(zone(&g, tops[p]), Zone::Hand);
            assert_eq!(g.players[p].life, before[p] - [5, 1, 0, 3][p], "seat {p}");
        }
    }
}

// ---------------------------------------------------------------- the round itself

/// Players are asked in turn order from the active player, whoever cast it (CR 101.4).
#[test]
fn a_round_starts_with_the_active_player() {
    let mut g = multi(4);
    let own: Vec<[ObjId; 2]> = (0..4)
        .map(|p| [put(&mut g, p, "Grizzly Bears"), put(&mut g, p, "Memnite")])
        .collect();
    let orrery = hand(&mut g, 0, "Vedalken Orrery");
    cast_with(&mut g, orrery, first); // seat 0 may cast sorceries on seat 1's turn
    turn_of(&mut g, 4, 1);
    priority_to(&mut g, 0);
    let c = hand(&mut g, 0, "Reign of the Pit");
    let want: Vec<ObjId> = own.iter().map(|x| x[0]).collect();
    let mut order = Vec::new();
    let mut early = 0;
    cast_with(&mut g, c, |g| {
        early += want.iter().filter(|&&x| zone(g, x) != Zone::Battlefield).count();
        picks(&want, &mut order)(g)
    });
    assert_eq!(order, [1, 2, 3, 0]);
    assert_eq!(early, 0, "nothing is sacrificed before the last choice");
    assert_eq!(pt(&g, tokens(&g, 0, "Demon")[0]), (8, 8));
}

/// The player asked leaves the game: the round goes on with the next one.
#[test]
fn a_round_goes_on_when_the_player_asked_leaves() {
    for gone in 1..4 {
        let mut g = multi(4);
        for p in 0..4 {
            put(&mut g, p, "Grizzly Bears");
            put(&mut g, p, "Memnite");
        }
        let c = hand(&mut g, 0, "Reign of the Pit");
        act(&mut g, Action::Cast(c));
        let mut order = Vec::new();
        for _ in 0..40 {
            match asked(&g) {
                Some(q) if q == gone => g.concede(q),
                Some(q) => {
                    order.push(q);
                    let a = first(&g);
                    act(&mut g, a);
                }
                None if g.items.is_empty() => break,
                None => {
                    act(&mut g, Action::PassPriority);
                }
            }
        }
        let rest: Vec<usize> = (0..4).filter(|&q| q != gone).collect();
        assert_eq!(order, rest);
        assert_eq!(tokens(&g, 0, "Demon").len(), 1);
        for q in rest {
            let left = creatures(&g, q).into_iter().filter(|&x| !g.is_token(x)).count();
            assert_eq!(left, 1, "seat {q} sacrificed one");
        }
    }
}

/// A game without these cards never touches the lane's state.
#[test]
fn other_games_keep_an_empty_round() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        murder(&mut g, bear);
        let turn = g.turn + n as u32;
        turn_of(&mut g, turn, 0);
        let empty = format!("{:?}", bolt_core::game::w4c_eachpick::W4cEachpickState::default());
        assert_eq!(format!("{:?}", g.w4c_eachpick), empty);
    }
}

/// Which cards `viewer`'s imagined worlds have in `card`'s place, over many seeds.
fn imagined(g: &Game, viewer: usize, card: ObjId) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for seed in 1..=40 {
        let mut w = g.clone();
        w.determinize(viewer, seed);
        let name = w.def_of(card).name.clone();
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// CR 101.4a: cards chosen in hidden zones "may remain face down as they're chosen". Only the player
/// who chose one knows it, until all are discarded.
#[test]
fn a_card_picked_in_a_hand_stays_hidden_from_the_others() {
    for n in [2, 4] {
        for asks in 1..n {
            let mut g = multi(n);
            put(&mut g, 0, "Mog, Moogle Warrior");
            let mut picked = Vec::new();
            for p in 0..n {
                g.players[p].hand.clear();
                picked.push(hand(&mut g, p, "Grizzly Bears"));
                hand(&mut g, p, "Shock");
            }
            advance(&mut g, |g| g.step == Step::End && !g.items.is_empty());
            while asked(&g) != Some(asks) {
                let a = match asked(&g) {
                    Some(q) => Action::Pick(picked[q]),
                    None => Action::PassPriority,
                };
                act(&mut g, a);
            }
            for q in 0..asks {
                assert_eq!(zone(&g, picked[q]), Zone::Hand, "not discarded yet");
                assert_eq!(imagined(&g, q, picked[q]), ["Grizzly Bears"], "their own card");
                for viewer in (0..n).filter(|&v| v != q) {
                    let names = imagined(&g, viewer, picked[q]);
                    assert!(names.len() > 1, "{n} seats: {viewer} knows {q}'s card: {names:?}");
                }
            }
            let mut w = g.clone();
            w.determinize(asks, 5);
            assert_eq!(
                w.legal_actions(),
                g.legal_actions(),
                "{n} seats: the same answers"
            );
            run(&mut w, no_or_first);
        }
    }
}

/// The only card in a hand is taken without a question; that's as hidden as a choice.
#[test]
fn the_only_card_in_a_hand_stays_hidden_too() {
    let mut g = multi(4);
    for p in 1..4 {
        g.players[p].hand.clear();
    }
    let only_one = hand(&mut g, 1, "Shock");
    hand(&mut g, 2, "Shock");
    hand(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Discovery // Dispersal");
    act(&mut g, Action::CastOmen(c));
    while asked(&g).is_none() {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(asked(&g), Some(2));
    assert_eq!(zone(&g, only_one), Zone::Hand);
    assert_eq!(imagined(&g, 1, only_one), ["Shock"]);
    for viewer in [0, 2, 3] {
        assert!(imagined(&g, viewer, only_one).len() > 1, "seat {viewer}");
    }
}

/// Protection Racket's card is revealed: everyone knows it.
#[test]
fn a_revealed_card_is_known_to_everyone() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Protection Racket");
        next_upkeep(&mut g);
        let angel = library(&mut g, 0, "Serra Angel");
        while asked(&g).is_none() {
            act(&mut g, Action::PassPriority);
        }
        for viewer in 0..n {
            assert_eq!(
                imagined(&g, viewer, angel),
                ["Serra Angel"],
                "{n} seats: {viewer}"
            );
        }
    }
}

/// Everything on the stack resolves; seat 0 leaves the game when seat `at` is asked.
fn seat_0_leaves(g: &mut Game, at: usize, answer: impl Fn(&Game, usize) -> Action) {
    let mut left = false;
    for _ in 0..200 {
        match asked(g) {
            Some(q) if q == at && !left => {
                left = true;
                g.concede(0);
            }
            Some(q) => {
                let a = answer(g, q);
                act(g, a);
            }
            None if g.is_over() || (g.items.is_empty() && g.triggered.is_empty()) => break,
            None => {
                act(g, Action::PassPriority);
            }
        }
    }
    assert!(left, "seat {at} was asked");
    assert_eq!(g.is_over(), g.n_players() == 2);
}

fn no_tokens(g: &Game, p: usize) -> bool {
    !g.permanents(p).any(|x| g.is_token(x))
}

/// CR 800.4b: "If a token would be created under the control of a player who has left the game, no
/// token is created." The caster leaves while another player is asked.
#[test]
fn a_caster_who_left_gets_no_tokens() {
    for n in [2, 4] {
        for at in 1..n {
            // Reign of the Pit: a Demon.
            let mut g = multi(n);
            for p in 0..n {
                put(&mut g, p, "Grizzly Bears");
                put(&mut g, p, "Memnite");
            }
            let c = hand(&mut g, 0, "Reign of the Pit");
            act(&mut g, Action::Cast(c));
            seat_0_leaves(&mut g, at, |g, _| first(g));
            assert!(no_tokens(&g, 0), "{n} seats, {at}: Reign of the Pit");
            for q in (1..n).filter(|_| n > 2) {
                assert_eq!(creatures(&g, q).len(), 1, "seat {q} sacrificed one");
            }

            // Mog: a Moogle. Seat 1's creature card is discarded.
            let mut g = multi(n);
            put(&mut g, 0, "Mog, Moogle Warrior");
            for p in 0..n {
                g.players[p].hand.clear();
                hand(&mut g, p, "Grizzly Bears");
            }
            advance(&mut g, |g| g.step == Step::End && !g.items.is_empty());
            seat_0_leaves(&mut g, at, |g, _| first(g));
            assert!(no_tokens(&g, 0), "{n} seats, {at}: Mog");
            for q in (1..n).filter(|_| n > 2) {
                assert_eq!(g.players[q].graveyard.len(), 1, "seat {q} discarded theirs");
            }

            // Tempt with Vengeance: Elementals for each opponent who accepted.
            let mut g = multi(n);
            let c = hand(&mut g, 0, "Tempt with Vengeance");
            act(&mut g, Action::CastX(c, 2));
            seat_0_leaves(&mut g, at, |_, _| Action::Yes);
            assert!(
                n == 2 || no_tokens(&g, 0),
                "{n} seats, {at}: Tempt with Vengeance"
            );
            for q in (1..n).filter(|_| n > 2) {
                assert_eq!(tokens(&g, q, "Elemental").len(), 2, "seat {q} accepted");
            }
        }
    }
}

/// Rounds that end without tokens go on without their controller too.
#[test]
fn other_rounds_go_on_without_their_caster() {
    for at in 1..4 {
        let mut g = multi(4);
        for p in 1..4 {
            put(&mut g, p, "Grizzly Bears");
        }
        let lion = put(&mut g, 1, "Savannah Lions");
        let c = hand(&mut g, 0, "Harsh Mercy");
        act(&mut g, Action::Cast(c));
        seat_0_leaves(&mut g, at, |g, _| {
            let Some(Decision::ChooseCreatureType { options, .. }) = &g.decision else {
                panic!("{:?}", g.decision);
            };
            Action::Mode(options.iter().position(|o| o == "Bear").expect("a Bear") as u8)
        });
        assert_eq!(zone(&g, lion), Zone::Graveyard, "{at}");
        assert_eq!(named(&g, 1, "Grizzly Bears").len(), 1, "{at}");

        let mut g = multi(4);
        put(&mut g, 0, "Protection Racket");
        next_upkeep(&mut g);
        seat_0_leaves(&mut g, at, |_, _| Action::No);
        assert_eq!(g.permanents(0).count(), 0, "{at}");
    }
}
