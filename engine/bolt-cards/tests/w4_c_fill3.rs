//! Cards push 4, core lane fill3. Scripts in src/scripts/w4_c_fill3.rs, engine piece in
//! bolt-core/src/game/w4c_fill3.rs. Helpers copied from handoff/push4/test_helpers.rs.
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
fn every_lane_fill3_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_FILL3_SCRIPTED {
        supported(name);
    }
}

// ---------------------------------------------------------------- Ashling, the Limitless

/// The first of lane E's ways to cast `c` offered now: the evoke Ashling gives, for a card in hand.
fn way(g: &Game, c: ObjId) -> Option<Action> {
    g.legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::CastFromGraveyardAs(x, k) if x == c && k >= bolt_core::W3CE_WAY))
}

/// Seat 0 casts `c` for the evoke cost Ashling gives; it's on the stack.
fn evoke(g: &mut Game, c: ObjId) {
    let a = way(g, c).unwrap_or_else(|| panic!("no evoke for {c:?}: {:?}", g.legal_actions()));
    act(g, a);
    act(g, Action::Cast(c));
    assert_eq!(zone(g, c), Zone::Stack);
}

/// Seat 0 sacrifices `victim` to a Viscera Seer it controls; nothing has resolved.
fn sacrifice(g: &mut Game, victim: ObjId) {
    let seer = named(g, 0, "Viscera Seer")[0];
    act(g, Action::ActivateWith(seer, 0, victim));
    assert_ne!(zone(g, victim), Zone::Battlefield);
}

/// The beginning of seat 0's next end step, with what triggered then on the stack.
fn own_end_step(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::End && g.active == 0 && (!g.items.is_empty() || g.pending == Pending::Priority(0))
    });
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    let lands = g.permanents(p).filter(|&x| g.def_of(x).types.land);
    lands.filter(|&x| !g.obj(x).tapped).count()
}

#[test]
fn ashling_gives_evoke_to_elemental_permanent_spells_in_hand_only() {
    for n in [2, 4] {
        let mut g = multi(n);
        let elemental = hand(&mut g, 0, "Fire Elemental");
        assert_eq!(way(&g, elemental), None); // Ashling isn't there
        put(&mut g, 0, "Ashling, the Limitless");
        let changeling = hand(&mut g, 0, "Mirror Entity");
        let vampire = hand(&mut g, 0, "Blood Artist");
        let murder = hand(&mut g, 0, "Murder");
        let buried = graveyard(&mut g, 0, "Fire Elemental");
        for c in [elemental, changeling] {
            assert!(way(&g, c).is_some(), "{}", g.def_of(c).name);
            assert!(can(&g, Action::Cast(c))); // or for its mana cost
        }
        for c in [vampire, murder, buried] {
            assert_eq!(way(&g, c), None, "{}", g.def_of(c).name);
        }
        // {4} and no more: any four lands pay for it.
        tap_lands(&mut g, 0);
        let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.def_of(x).types.land).collect();
        for &x in &lands[..3] {
            untap(&mut g, x);
        }
        assert_eq!(way(&g, elemental), None);
        untap(&mut g, lands[3]);
        assert!(!can(&g, Action::Cast(elemental)));
        evoke(&mut g, elemental);
        assert_eq!(untapped_lands(&g, 0), 0);
    }
}

#[test]
fn an_opponent_gets_no_evoke_from_ashling() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, n - 1, "Ashling, the Limitless");
        let c = hand(&mut g, 0, "Fire Elemental");
        assert_eq!(way(&g, c), None);
        cast_with(&mut g, c, first);
        assert_eq!(zone(&g, c), Zone::Battlefield);
        // Nor does their Ashling see seat 0's sacrifice.
        put(&mut g, 0, "Viscera Seer");
        sacrifice(&mut g, c);
        settle(&mut g);
        assert!((0..n).all(|p| tokens(&g, p, "Fire Elemental").is_empty()));
    }
}

#[test]
fn an_evoked_elemental_is_sacrificed_and_comes_back_as_a_hasty_token() {
    for n in [2, 4] {
        for pay in [true, false] {
            let mut g = multi(n);
            put(&mut g, 0, "Ashling, the Limitless");
            let c = hand(&mut g, 0, "Fire Elemental");
            evoke(&mut g, c);
            settle(&mut g);
            assert_eq!(zone(&g, c), Zone::Graveyard);
            let copy = tokens(&g, 0, "Fire Elemental");
            assert_eq!(copy.len(), 1);
            let copy = copy[0];
            assert_eq!(pt(&g, copy), (5, 4));
            assert!(g.keywords(copy).has(Keywords::HASTE));
            own_end_step(&mut g);
            assert_eq!(zone(&g, copy), Zone::Battlefield); // it's sacrificed by a trigger that waits
            let lands = untapped_lands(&g, 0);
            let mut asked = 0;
            run(&mut g, |g| match g.decision {
                Some(Decision::PayUpkeep { source, .. }) => {
                    assert_eq!((source, g.pending), (copy, Pending::Decide(0)));
                    asked += 1;
                    if pay {
                        Action::Yes
                    } else {
                        Action::No
                    }
                }
                _ => first(g),
            });
            assert_eq!(asked, 1);
            assert_eq!(untapped_lands(&g, 0), lands - if pay { 5 } else { 0 });
            // A token that's sacrificed isn't copied again.
            assert_eq!(tokens(&g, 0, "Fire Elemental").len(), usize::from(pay));
            // "Your next end step" is that one only, and the haste is gone.
            turn_of(&mut g, 3 + n as u32, 0);
            if pay {
                assert!(!g.keywords(copy).has(Keywords::HASTE));
                own_end_step(&mut g);
                assert!(g.items.is_empty());
                assert_eq!(zone(&g, copy), Zone::Battlefield);
            }
        }
    }
}

#[test]
fn a_token_that_cant_be_paid_for_is_sacrificed() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Ashling, the Limitless");
        let c = hand(&mut g, 0, "Fire Elemental");
        evoke(&mut g, c);
        settle(&mut g);
        tap_lands(&mut g, 0);
        own_end_step(&mut g);
        run(&mut g, |g| {
            assert!(!can(g, Action::Yes));
            first(g)
        });
        assert!(tokens(&g, 0, "Fire Elemental").is_empty());
    }
}

#[test]
fn an_elemental_cast_for_its_mana_cost_stays() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Ashling, the Limitless");
        let c = hand(&mut g, 0, "Fire Elemental");
        cast_with(&mut g, c, first);
        assert_eq!(zone(&g, c), Zone::Battlefield);
        assert!(tokens(&g, 0, "Fire Elemental").is_empty());
    }
}

#[test]
fn an_evoked_spell_keeps_evoke_after_ashling_has_left() {
    for n in [2, 4] {
        let mut g = multi(n);
        let ashling = put(&mut g, 0, "Ashling, the Limitless");
        let c = hand(&mut g, 0, "Fire Elemental");
        let m = hand(&mut g, 0, "Murder");
        evoke(&mut g, c);
        act(&mut g, Action::Cast(m));
        run(&mut g, only(vec![ashling]));
        assert_ne!(zone(&g, ashling), Zone::Battlefield);
        assert_eq!(zone(&g, c), Zone::Graveyard); // sacrificed, with no Ashling to see it
        assert!(tokens(&g, 0, "Fire Elemental").is_empty());
    }
}

#[test]
fn an_elementals_own_evoke_counts_and_so_does_the_one_it_was_given() {
    for n in [2, 4] {
        for given in [false, true] {
            let mut g = multi(n);
            put(&mut g, 0, "Ashling, the Limitless");
            let c = hand(&mut g, 0, "Mulldrifter");
            let size = g.players[0].library.len();
            if given {
                evoke(&mut g, c);
            } else {
                act(&mut g, Action::CastAlternative(c));
            }
            settle(&mut g);
            assert_eq!(zone(&g, c), Zone::Graveyard);
            assert_eq!(tokens(&g, 0, "Mulldrifter").len(), 1); // one sacrifice, one token
            assert_eq!(g.players[0].library.len(), size - 4); // and each drew two cards
        }
    }
}

#[test]
fn an_evoke_for_exiling_a_card_isnt_offered_with_ashlings_evoke_cost() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Ashling, the Limitless");
        let c = hand(&mut g, 0, "Solitude");
        hand(&mut g, 0, "Serra Angel");
        let a = way(&g, c).expect("evoke {4}");
        act(&mut g, a);
        assert!(g
            .legal_actions()
            .iter()
            .all(|a| !matches!(a, Action::CastWith(..))));
        assert!(can(&g, Action::Cast(c)));
    }
}

#[test]
fn casting_for_nothing_doesnt_make_an_evoke_cost_free() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Ashling, the Limitless");
        put(&mut g, 0, "Omniscience");
        let c = hand(&mut g, 0, "Fire Elemental");
        let lands = untapped_lands(&g, 0);
        evoke(&mut g, c);
        assert_eq!(untapped_lands(&g, 0), lands - 4);
    }
}

#[test]
fn ashling_copies_a_sacrificed_nontoken_elemental_and_nothing_else() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Ashling, the Limitless");
        put(&mut g, 0, "Viscera Seer");
        let elemental = put(&mut g, 0, "Fire Elemental");
        g.objects[elemental.0 as usize].counters = 2;
        let vampire = put(&mut g, 0, "Blood Artist");
        let theirs = put(&mut g, n - 1, "Fire Elemental");
        sacrifice(&mut g, vampire);
        settle(&mut g);
        assert!(tokens(&g, 0, "Blood Artist").is_empty());
        murder(&mut g, theirs);
        assert!(tokens(&g, 0, "Fire Elemental").is_empty()); // it died, but wasn't sacrificed
        sacrifice(&mut g, elemental);
        settle(&mut g);
        let copy = tokens(&g, 0, "Fire Elemental");
        assert_eq!(copy.len(), 1);
        assert_eq!(pt(&g, copy[0]), (5, 4)); // counters aren't copied
        sacrifice(&mut g, copy[0]);
        settle(&mut g);
        assert!(tokens(&g, 0, "Fire Elemental").is_empty());
    }
}

#[test]
fn ashling_copies_what_a_copy_was() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Ashling, the Limitless");
        put(&mut g, 0, "Viscera Seer");
        let theirs = put(&mut g, n - 1, "Fire Elemental");
        let image = hand(&mut g, 0, "Phantasmal Image");
        cast_with(&mut g, image, |g| {
            let a = Action::Pick(theirs);
            if can(g, a) {
                a
            } else {
                only(vec![theirs])(g)
            }
        });
        assert_eq!(g.def_of(image).name, "Fire Elemental");
        sacrifice(&mut g, image);
        settle(&mut g);
        let copy = tokens(&g, 0, "Fire Elemental");
        assert_eq!(copy.len(), 1);
        assert!(g.has_subtype(copy[0], "Illusion")); // the copy's exception is copiable (CR 707.9b)
    }
}

#[test]
fn a_sacrificed_ashling_sees_herself() {
    for n in [2, 4] {
        let mut g = multi(n);
        let ashling = put(&mut g, 0, "Ashling, the Limitless");
        put(&mut g, 0, "Viscera Seer");
        sacrifice(&mut g, ashling);
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Ashling, the Limitless").len(), 1);
        // The token has her abilities: it copies the next one.
        let elemental = put(&mut g, 0, "Fire Elemental");
        sacrifice(&mut g, elemental);
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Fire Elemental").len(), 1);
        own_end_step(&mut g);
        let mut asked = 0;
        run(&mut g, |g| {
            if matches!(g.decision, Some(Decision::PayUpkeep { .. })) {
                asked += 1;
                return Action::No;
            }
            first(g)
        });
        assert_eq!(asked, 2); // one for each token
        assert!(tokens(&g, 0, "Ashling, the Limitless").is_empty());
        assert!(tokens(&g, 0, "Fire Elemental").is_empty());
    }
}

/// One action may go through several steps when nobody has anything to do: an Ashling that died in the
/// combat damage step doesn't see what's sacrificed at end of combat.
#[test]
fn an_ashling_that_died_earlier_sees_no_later_sacrifice() {
    for n in [2, 4] {
        for dies in [true, false] {
            let mut g = multi(n);
            let q = n - 1;
            let ashling = put(&mut g, 0, "Ashling, the Limitless");
            let elemental = put(&mut g, 0, "Fire Elemental");
            let angel = put(&mut g, q, "Serra Angel");
            g.objects[elemental.0 as usize].sacrifice_end_combat = true;
            attack(&mut g, &[ashling, elemental], q, first);
            advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
            if dies {
                let (blocker, attacker) = (angel, ashling);
                act(&mut g, Action::Block { blocker, attacker });
            }
            g.auto_pass = true;
            act(&mut g, Action::FinishBlocks);
            // That one action went on to the end of combat.
            assert_eq!(zone(&g, elemental), Zone::Graveyard);
            assert_eq!(zone(&g, ashling) == Zone::Graveyard, dies);
            settle(&mut g);
            let made = tokens(&g, 0, "Fire Elemental").len();
            assert_eq!(made, usize::from(!dies));
        }
    }
}

#[test]
fn each_doubled_token_is_paid_for() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Ashling, the Limitless");
        put(&mut g, 0, "Viscera Seer");
        put(&mut g, 0, "Doubling Season");
        let elemental = put(&mut g, 0, "Fire Elemental");
        sacrifice(&mut g, elemental);
        settle(&mut g);
        let made = tokens(&g, 0, "Fire Elemental");
        assert_eq!(made.len(), 2);
        assert!(made.iter().all(|&x| g.keywords(x).has(Keywords::HASTE)));
        own_end_step(&mut g);
        let mut answers = vec![Action::No, Action::Yes];
        run(&mut g, |g| match g.decision {
            Some(Decision::PayUpkeep { .. }) => answers.pop().expect("asked twice"),
            _ => first(g),
        });
        assert!(answers.is_empty());
        assert_eq!(tokens(&g, 0, "Fire Elemental").len(), 1);
    }
}

// ---------------------------------------------------------------- Conspicuous Snoop

/// Activates ability `n` of seat 0's `x`, all of it aimed at seat `q`, and resolves everything.
fn shoot(g: &mut Game, x: ObjId, n: usize, q: usize) {
    act(g, Action::Activate(x, n));
    run(g, pick(vec![Target::Player(q)]));
}

#[test]
fn conspicuous_snoop_casts_goblin_spells_from_the_top_only() {
    for n in [2, 4] {
        let mut g = multi(n);
        let buried = library(&mut g, 0, "Mogg Fanatic");
        let top = library(&mut g, 0, "Mogg Fanatic");
        assert!(!can(&g, Action::Cast(top)));
        put(&mut g, 0, "Conspicuous Snoop");
        assert!(can(&g, Action::Cast(top)));
        assert!(!can(&g, Action::Cast(buried)));
        cast_with(&mut g, top, first);
        assert_eq!(zone(&g, top), Zone::Battlefield);
        assert!(can(&g, Action::Cast(buried))); // it's the top card now
        let changeling = library(&mut g, 0, "Mirror Entity");
        assert!(can(&g, Action::Cast(changeling))); // every creature type
        let other = library(&mut g, 0, "Llanowar Elves");
        assert!(!can(&g, Action::Cast(other)));
        assert!(!can(&g, Action::Cast(changeling)));
    }
}

#[test]
fn conspicuous_snoop_has_the_top_goblins_activated_abilities() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n - 1;
        let snoop = put(&mut g, 0, "Conspicuous Snoop");
        // No Goblin: a Human's "{3}{U}: Draw a card", which there's mana for.
        supported("Azure Mage");
        library(&mut g, 0, "Azure Mage");
        act(&mut g, Action::PassPriority); // what it has is looked at again
        advance(&mut g, |g| g.pending == Pending::Priority(0));
        assert!(untapped_lands(&g, 0) >= 4);
        assert!(!can(&g, Action::Activate(snoop, 0)));
        library(&mut g, 0, "Goblin Sharpshooter");
        act(&mut g, Action::PassPriority); // the turn goes on; what it has is looked at again
        advance(&mut g, |g| g.pending == Pending::Priority(0));
        shoot(&mut g, snoop, 0, q);
        assert_eq!(g.players[q].life, 39);
        assert!(g.obj(snoop).tapped); // {T} taps the Snoop
        assert!(!can(&g, Action::Activate(snoop, 0)));
        // "Whenever a creature dies, untap this creature" is no activated ability.
        let bear = put(&mut g, q, "Grizzly Bears");
        murder(&mut g, bear);
        assert!(g.obj(snoop).tapped);
    }
}

#[test]
fn an_ability_conspicuous_snoop_used_resolves_after_the_top_card_changed() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n - 1;
        let snoop = put(&mut g, 0, "Conspicuous Snoop");
        let fanatic = library(&mut g, 0, "Mogg Fanatic");
        turn_of(&mut g, 3 + n as u32, 0);
        // Drawn since: put another on top.
        assert_eq!(zone(&g, fanatic), Zone::Hand);
        let next = library(&mut g, 0, "Mogg Fanatic");
        let m = hand(&mut g, 0, "Murder");
        let bear = put(&mut g, q, "Grizzly Bears");
        cast_with(&mut g, m, only(vec![bear]));
        act(&mut g, Action::Activate(snoop, 0));
        while matches!(g.pending, Pending::ChooseTarget(_)) {
            let a = pick(vec![Target::Player(q)])(&g);
            act(&mut g, a);
        }
        // "Sacrifice this creature" is the Snoop, not the card.
        assert_eq!(
            (zone(&g, snoop), zone(&g, next)),
            (Zone::Graveyard, Zone::Library)
        );
        library(&mut g, 0, "Llanowar Elves");
        settle(&mut g);
        assert_eq!(g.players[q].life, 39);
    }
}

#[test]
fn an_opponents_conspicuous_snoop_looks_at_its_own_library() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n - 1;
        let snoop = put(&mut g, q, "Conspicuous Snoop");
        let mine = library(&mut g, 0, "Goblin Sharpshooter");
        let m = hand(&mut g, 0, "Murder");
        let bear = put(&mut g, q, "Grizzly Bears");
        cast_with(&mut g, m, only(vec![bear]));
        assert!(!can(&g, Action::Cast(mine)));
        priority_to(&mut g, q);
        assert!(!can(&g, Action::Activate(snoop, 0)));
    }
}

// ---------------------------------------------------------------- Havengul Lich

/// Seat 0's Havengul Lich lets it cast `card` from a graveyard.
fn lich(g: &mut Game, lich: ObjId, card: ObjId) {
    act(g, Action::Activate(lich, 0));
    run(g, |g| {
        let a = Action::Target(Target::Object(card));
        assert!(can(g, a));
        a
    });
}

#[test]
fn havengul_lich_casts_a_creature_from_any_graveyard_and_gains_its_abilities() {
    for n in [2, 4] {
        for owner in [0, n - 1] {
            let mut g = multi(n);
            let q = n - 1;
            let x = put(&mut g, 0, "Havengul Lich");
            let card = graveyard(&mut g, owner, "Thornwind Faeries");
            let other = graveyard(&mut g, owner, "Thornwind Faeries");
            graveyard(&mut g, owner, "Murder");
            assert!(!can(&g, Action::Cast(card)));
            act(&mut g, Action::Activate(x, 0));
            let mut offered = object_targets(&g);
            offered.sort_unstable_by_key(|c| c.0);
            assert_eq!(offered, vec![card, other]); // creature cards in graveyards
            act(&mut g, Action::Target(Target::Object(card)));
            settle(&mut g);
            assert_eq!(zone(&g, card), Zone::Graveyard); // it's a permission
            assert!(can(&g, Action::Cast(card)));
            assert!(!can(&g, Action::Cast(other)));
            assert!(!can(&g, Action::Activate(x, 1)));
            let lands = untapped_lands(&g, 0);
            act(&mut g, Action::Cast(card));
            assert_eq!(untapped_lands(&g, 0), lands - 3); // for its mana cost
                                                          // The Lich's trigger resolves first, with the creature spell still on the stack.
            let mut guard = 0;
            while g.items.len() + g.triggered.len() > 1 {
                guard += 1;
                assert!(guard < 50);
                act(&mut g, Action::PassPriority);
            }
            assert_eq!(zone(&g, card), Zone::Stack);
            advance(&mut g, |g| g.pending == Pending::Priority(0));
            shoot(&mut g, x, 1, q);
            assert_eq!(g.players[q].life, 39);
            assert!(g.obj(x).tapped);
            assert_eq!((zone(&g, card), g.obj(card).controller), (Zone::Battlefield, 0));
        }
    }
}

#[test]
fn havengul_lichs_permission_and_abilities_last_for_the_turn() {
    for n in [2, 4] {
        let mut g = multi(n);
        let x = put(&mut g, 0, "Havengul Lich");
        let used = graveyard(&mut g, n - 1, "Shivan Dragon");
        let unused = graveyard(&mut g, 0, "Thornwind Faeries");
        lich(&mut g, x, used);
        lich(&mut g, x, unused);
        cast_with(&mut g, used, first);
        assert!(can(&g, Action::Activate(x, 1))); // {R}: +1/+0
        assert!(!can(&g, Action::Activate(x, 2))); // nothing from the card that wasn't cast
        act(&mut g, Action::Activate(x, 1));
        settle(&mut g);
        assert_eq!(pt(&g, x), (5, 4));
        assert_eq!(pt(&g, used), (5, 5));
        turn_of(&mut g, 3 + n as u32, 0);
        assert!(!can(&g, Action::Cast(unused)));
        assert!(!can(&g, Action::Activate(x, 1)));
        assert_eq!(pt(&g, x), (4, 4));
    }
}

#[test]
fn havengul_lichs_card_keeps_its_own_timing_and_only_its_player_may_cast_it() {
    for n in [2, 4] {
        let mut g = multi(n);
        let x = put(&mut g, 0, "Havengul Lich");
        let slow = graveyard(&mut g, n - 1, "Grizzly Bears");
        turn_of(&mut g, 4, 1);
        priority_to(&mut g, 0);
        lich(&mut g, x, slow);
        while g.pending != Pending::Priority(1) {
            act(&mut g, Action::PassPriority);
        }
        assert!(!can(&g, Action::Cast(slow))); // seat 1, whose turn it is
        priority_to(&mut g, 0);
        assert!(!can(&g, Action::Cast(slow))); // no flash
    }
}

#[test]
fn havengul_lich_casts_either_half_of_an_adventure_but_plays_no_land() {
    for n in [2, 4] {
        let mut g = multi(n);
        let x = put(&mut g, 0, "Havengul Lich");
        let knight = graveyard(&mut g, n - 1, "Embereth Shieldbreaker // Battle Display");
        let florahedron = graveyard(&mut g, 0, "Tangled Florahedron // Tangled Vale");
        let ring = put(&mut g, n - 1, "Sol Ring");
        assert!(!can(&g, Action::CastOmen(knight)));
        lich(&mut g, x, knight);
        lich(&mut g, x, florahedron);
        assert!(can(&g, Action::Cast(knight)));
        assert!(can(&g, Action::Cast(florahedron)));
        assert!(!can(&g, Action::PlayLand(florahedron)));
        act(&mut g, Action::CastOmen(knight));
        run(&mut g, only(vec![ring]));
        assert_eq!(zone(&g, ring), Zone::Graveyard);
        assert_eq!(zone(&g, knight), Zone::Exile); // on an adventure
    }
}

/// A land isn't cast, so the Lich's permission changes nothing about playing it.
#[test]
fn havengul_lich_leaves_a_land_creature_playable() {
    for n in [2, 4] {
        let mut g = multi(n);
        let x = put(&mut g, 0, "Havengul Lich");
        supported("Dryad Arbor");
        let arbor = graveyard(&mut g, 0, "Dryad Arbor");
        assert!(!can(&g, Action::PlayLand(arbor)));
        put(&mut g, 0, "Crucible of Worlds");
        assert!(can(&g, Action::PlayLand(arbor)));
        lich(&mut g, x, arbor);
        assert!(!can(&g, Action::Cast(arbor)));
        act(&mut g, Action::PlayLand(arbor));
        settle(&mut g);
        assert_eq!(zone(&g, arbor), Zone::Battlefield);
    }
}

// ---------------------------------------------------------------- "whenever a player sacrifices"

/// Without any of this lane's cards: a sacrifice by a permanent's own ability is one for "whenever a
/// player sacrifices a permanent" too.
#[test]
fn mayhem_devil_sees_an_evoked_creature_and_ball_lightning_go() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Mayhem Devil");
        let q = n - 1;
        let c = hand(&mut g, 0, "Mulldrifter");
        act(&mut g, Action::CastAlternative(c));
        run(&mut g, pick(vec![Target::Player(q)]));
        assert_eq!(zone(&g, c), Zone::Graveyard);
        assert_eq!(g.players[q].life, 39);
        let c = put(&mut g, 0, "Ball Lightning");
        own_end_step(&mut g);
        run(&mut g, pick(vec![Target::Player(q)]));
        assert_eq!(zone(&g, c), Zone::Graveyard);
        assert_eq!(g.players[q].life, 38);
    }
}

// ---------------------------------------------------------------- other games

/// A game without these cards never touches the lane's state.
#[test]
fn other_games_keep_the_lane_switched_off() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let angel = put(&mut g, 0, "Serra Angel");
        put(&mut g, 0, "Viscera Seer");
        let elemental = put(&mut g, 0, "Fire Elemental");
        attack(&mut g, &[angel], n - 1, first);
        to_main2(&mut g, &[], first);
        murder(&mut g, bear);
        sacrifice(&mut g, elemental);
        settle(&mut g);
        turn_of(&mut g, 3 + n as u32, 0);
        let empty = format!("{:?}", bolt_core::game::w4c_fill3::W4cFill3State::default());
        assert_eq!(format!("{:?}", g.w4cf3), empty);
    }
}
