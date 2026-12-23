//! Cards push 4, lane bugs16: suspected faults card lanes noted while reading the engine, checked
//! and fixed (bolt-core game/w4c_bugs16.rs). Helpers copied from tests/w3_s18.rs.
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
    Action, CommanderOptions, Decision, Event, Game, Keywords, ObjId, Pending, PlayerId, SecretChoice, Step,
    Target, Zone,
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

// ---- Truth or Consequences: a secret vote (CR 701.38, game/mp_md.rs) ----

fn revealed(events: &[Event]) -> Vec<(PlayerId, SecretChoice)> {
    events
        .iter()
        .filter_map(|e| match *e {
            Event::SecretChoiceRevealed { player, choice, .. } => Some((player, choice)),
            _ => None,
        })
        .collect()
}

/// Seat 0 casts Truth or Consequences in an `n`-player game, up to the first vote. Gives its
/// events so far too.
fn truth_or_consequences(n: usize) -> (Game, ObjId, Vec<Event>) {
    let mut g = multi(n);
    let c = hand(&mut g, 0, "Truth or Consequences");
    let mut events = act(&mut g, Action::Cast(c));
    while !matches!(g.pending, Pending::Decide(_)) {
        events.extend(act(&mut g, Action::PassPriority));
    }
    (g, c, events)
}

/// While votes are still being cast, the game says who has voted and who hasn't (the observation's
/// `vote`, by which the service masks each move's log line), and nothing of what was voted: not in
/// an event, and not in the question the next voter is asked. Then all are revealed together,
/// before the results.
#[test]
fn truth_or_consequences_votes_stay_secret_until_the_last() {
    for n in [2, 4] {
        for votes in [[0u8, 1, 0, 1], [1, 0, 1, 1], [0, 0, 0, 0]] {
            let votes = &votes[..n];
            let (mut g, c, mut events) = truth_or_consequences(n);
            let hand_before = g.players[0].hand.len();
            let mut last = Vec::new();
            for (q, &v) in votes.iter().enumerate() {
                assert_eq!(
                    g.pending,
                    Pending::Decide(q),
                    "{n} seats: you first, in turn order"
                );
                let open = g
                    .mpmd
                    .vote
                    .as_ref()
                    .expect("the vote is open, so its moves are masked");
                assert_eq!(open.source, c);
                assert_eq!(open.voted(), (0..q).collect::<Vec<_>>());
                assert_eq!(open.waiting(), (q..n).collect::<Vec<_>>());
                assert!(
                    revealed(&events).is_empty(),
                    "nothing shown before seat {q} votes"
                );
                // The same question whatever was voted before.
                assert_eq!(
                    format!("{:?}", g.decision),
                    "Some(LaneW3cG(TruthOrConsequences))",
                    "seat {q}"
                );
                assert_eq!(g.legal_actions(), vec![Action::Mode(0), Action::Mode(1)]);
                last = act(&mut g, Action::Mode(v));
                events.extend(last.clone());
            }
            let want: Vec<(PlayerId, SecretChoice)> = votes
                .iter()
                .enumerate()
                .map(|(q, &v)| (q, SecretChoice::Word(["truth", "consequences"][v as usize])))
                .collect();
            assert_eq!(revealed(&events), want, "{n} seats: every vote, in voting order");
            assert_eq!(revealed(&last), want, "all at once, after the last vote");
            assert!(g.mpmd.vote.is_none(), "the vote is over");
            let reveal = last
                .iter()
                .rposition(|e| matches!(e, Event::SecretChoiceRevealed { .. }))
                .unwrap();
            if let Some(d) = last.iter().position(|e| matches!(e, Event::Damage { .. })) {
                assert!(reveal < d, "revealed, then counted");
            }
            settle(&mut g);
            // Counted as before.
            let truths = votes.iter().filter(|&&v| v == 0).count();
            assert_eq!(g.players[0].hand.len(), hand_before + truths, "a card per truth");
            let lost: i32 = (1..n).map(|q| 40 - life(&g)[q]).sum();
            assert_eq!(lost, 3 * (n - truths) as i32, "3 damage per consequences");
            assert_eq!(life(&g)[0], 40);
        }
    }
}

/// A later move of a player who voted isn't masked: nothing stays open for the next decision.
#[test]
fn a_second_truth_or_consequences_is_its_own_vote() {
    for n in [2, 4] {
        let (mut g, _, _) = truth_or_consequences(n);
        for _ in 0..n {
            act(&mut g, Action::Mode(0));
        }
        settle(&mut g);
        let c = hand(&mut g, 0, "Truth or Consequences");
        act(&mut g, Action::Cast(c));
        assert!(g.mpmd.vote.is_none(), "not before it resolves");
        while !matches!(g.pending, Pending::Decide(_)) {
            act(&mut g, Action::PassPriority);
        }
        let open = g.mpmd.vote.as_ref().expect("open again");
        assert_eq!((open.source, open.voted()), (c, vec![]));
    }
}

/// A player who leaves instead of voting (CR 800.4a) doesn't cost anyone else their vote.
#[test]
fn truth_or_consequences_everyone_left_votes_when_a_player_leaves() {
    for leaver in 1..4 {
        let (mut g, _, _) = truth_or_consequences(4);
        let mut asked = Vec::new();
        for _ in 0..4 {
            let Pending::Decide(q) = g.pending else { break };
            if q == leaver {
                g.concede(q);
                continue;
            }
            asked.push(q);
            act(&mut g, Action::Mode(0));
        }
        let want: Vec<PlayerId> = (0..4).filter(|&q| q != leaver).collect();
        assert_eq!(asked, want, "seat {leaver} left");
        assert!(g.mpmd.vote.is_none());
    }
}

// ---- Costs that tap other permanents don't target them ----

/// Puts Lightning Greaves ("Equipped creature has haste and shroud") on `c`.
fn greaves(g: &mut Game, p: usize, c: ObjId) {
    let e = put(g, p, "Lightning Greaves");
    let zcc = g.obj(c).zcc;
    g.objects[e.0 as usize].attached_to = Some((c, zcc));
    assert!(g.keywords(c).has(Keywords::SHROUD));
}

/// CR 118.3, 702.18a: shroud stops spells and abilities from targeting; paying a cost with the
/// creature doesn't target it.
#[test]
fn a_creature_with_shroud_taps_for_springleaf_drum() {
    for n in [2, 4] {
        let mut g = multi(n);
        let drum = put(&mut g, 0, "Springleaf Drum");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        greaves(&mut g, 0, bear);
        let ways: Vec<Action> = g
            .legal_actions()
            .into_iter()
            .filter(|a| matches!(a, Action::ActivateWith(d, _, _) if *d == drum))
            .collect();
        assert_eq!(ways.len(), 1, "{n} seats: {ways:?}");
        assert!(matches!(ways[0], Action::ActivateWith(_, _, c) if c == bear));
        act(&mut g, ways[0]);
        settle(&mut g);
        assert!(g.obj(bear).tapped && g.obj(drum).tapped && !g.obj(theirs).tapped);
        // It still can't be targeted.
        let shock = hand(&mut g, 0, "Shock");
        act(&mut g, Action::Cast(shock));
        let targets = object_targets(&g);
        assert!(targets.contains(&theirs) && !targets.contains(&bear));
    }
}

/// The same with several permanents to tap: Heritage Druid's three Elves.
#[test]
fn an_elf_with_shroud_is_one_of_heritage_druids_three() {
    for n in [2, 4] {
        let mut g = multi(n);
        let druid = put(&mut g, 0, "Heritage Druid");
        let mystic = put(&mut g, 0, "Elvish Mystic");
        let llanowar = put(&mut g, 0, "Llanowar Elves");
        greaves(&mut g, 0, mystic);
        let way = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::ActivateWith(d, _, c) if *d == druid && *c == mystic))
            .expect("three untapped Elves");
        act(&mut g, way);
        settle(&mut g);
        for x in [druid, mystic, llanowar] {
            assert!(g.obj(x).tapped, "{}", g.def_of(x).name);
        }
    }
}

// ---- "Double the number of +1/+1 counters" ----

fn counters(g: &mut Game, c: ObjId, plus: i32, stun: i32) {
    let o = &mut g.objects[c.0 as usize];
    o.counters = plus;
    o.stun = stun;
}

/// CR 122.1, 701.10e: only the kind of counter named is doubled.
#[test]
fn doubling_plus_counters_leaves_stun_counters_alone() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        counters(&mut g, bear, 2, 1);
        counters(&mut g, theirs, 1, 3);
        let s = hand(&mut g, 0, "Solidarity of Heroes");
        act(&mut g, Action::CastModal(s, 1));
        run(&mut g, pick(vec![Target::Object(bear), Target::Object(theirs)]));
        assert_eq!((g.obj(bear).counters, g.obj(bear).stun), (4, 1), "{n} seats");
        assert_eq!((g.obj(theirs).counters, g.obj(theirs).stun), (2, 3), "{n} seats");
        // Biogenic Upgrade: all three on one creature, then doubled.
        let u = hand(&mut g, 0, "Biogenic Upgrade");
        act(&mut g, Action::Cast(u));
        act(&mut g, Action::Target(Target::Object(bear)));
        act(&mut g, Action::No);
        settle(&mut g);
        assert_eq!((g.obj(bear).counters, g.obj(bear).stun), (14, 1), "{n} seats");
    }
}

/// -1/-1 counters aren't +1/+1 counters.
#[test]
fn doubling_plus_counters_adds_nothing_to_minus_counters() {
    let mut g = game2();
    let dreadmaw = put(&mut g, 0, "Colossal Dreadmaw");
    counters(&mut g, dreadmaw, -2, 0);
    let s = hand(&mut g, 0, "Solidarity of Heroes");
    act(&mut g, Action::CastModal(s, 0));
    run(&mut g, pick(vec![Target::Object(dreadmaw)]));
    assert_eq!(g.obj(dreadmaw).counters, -2);
}

/// "Double the number of each kind of counter": charge counters too.
#[test]
fn zimone_doubles_every_kind_of_counter() {
    for n in [2, 4] {
        let mut g = multi(n);
        let z = put(&mut g, 0, "Zimone, Paradox Sculptor");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let chalice = put(&mut g, 0, "Everflowing Chalice");
        counters(&mut g, bear, 2, 1);
        g.objects[chalice.0 as usize].kind_counters = 3;
        act(&mut g, Action::Activate(z, 0));
        act(&mut g, Action::Target(Target::Object(bear)));
        act(&mut g, Action::Target(Target::Object(chalice)));
        settle(&mut g);
        assert_eq!((g.obj(bear).counters, g.obj(bear).stun), (4, 2), "{n} seats");
        assert_eq!(g.obj(chalice).kind_counters, 6, "{n} seats");
    }
}

// ---- Damage equal to a creature's power ----

/// Seat 0 casts Grizzly Bears beside `card`, whose trigger targets the last seat; in response the
/// Bears, with three +1/+1 counters, are blinked (the second trigger targets the last seat too).
/// Gives the damage dealt, as (source, amount).
fn blinked_in_response(n: usize, card: &str) -> (ObjId, ObjId, Vec<(ObjId, i32)>) {
    let mut g = multi(n);
    let there = Target::Player(n - 1);
    let from = put(&mut g, 0, card);
    let bear = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bear));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Target(there));
    assert_eq!((g.items.len(), g.pending), (1, Pending::Priority(0)));
    counters(&mut g, bear, 3, 0);
    let blink = hand(&mut g, 0, "Cloudshift");
    act(&mut g, Action::Cast(blink));
    let mut events = act(&mut g, Action::Target(Target::Object(bear)));
    let mut guard = 0;
    while !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 200, "{:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => Action::Target(there), // the second trigger's
        };
        events.extend(act(&mut g, a));
    }
    let dealt = events
        .iter()
        .filter_map(|e| match *e {
            Event::Damage {
                source,
                target,
                amount,
            } if target == there => Some((source, amount)),
            _ => None,
        })
        .collect();
    (from, bear, dealt)
}

/// CR 400.7, 608.2h: the creature that entered first is gone, so its last known power counts, not
/// the power of the new object it became.
#[test]
fn warstorm_surge_uses_the_last_known_power_of_a_blinked_creature() {
    for n in [2, 4] {
        let (_, bear, dealt) = blinked_in_response(n, "Warstorm Surge");
        assert_eq!(dealt, [(bear, 2), (bear, 5)], "{n} seats");
    }
}

/// The same, and "this creature deals damage": Terror of the Peaks is the source.
#[test]
fn terror_of_the_peaks_deals_the_damage_itself() {
    for n in [2, 4] {
        let (terror, _, dealt) = blinked_in_response(n, "Terror of the Peaks");
        assert_eq!(dealt, [(terror, 2), (terror, 5)], "{n} seats");
    }
}

/// "This creature deals damage equal to its power to target player or planeswalker."
#[test]
fn leafkin_avenger_deals_its_power_to_a_player() {
    for n in [2, 4] {
        let mut g = multi(n);
        let there = Target::Player(n - 1);
        let leafkin = put(&mut g, 0, "Leafkin Avenger");
        act(&mut g, Action::Activate(leafkin, 1));
        act(&mut g, Action::Target(there));
        settle(&mut g);
        assert_eq!(life(&g)[n - 1], 36, "{n} seats");
        // Blinked in response, it deals its last known power (CR 608.2h).
        let mut g = multi(n);
        let leafkin = put(&mut g, 0, "Leafkin Avenger");
        counters(&mut g, leafkin, 2, 0);
        for _ in 0..5 {
            put(&mut g, 0, "Plains"); // one is left for Cloudshift
        }
        act(&mut g, Action::Activate(leafkin, 1));
        act(&mut g, Action::Target(there));
        let blink = hand(&mut g, 0, "Cloudshift");
        act(&mut g, Action::Cast(blink));
        run(&mut g, pick(vec![Target::Object(leafkin)]));
        assert_eq!(g.obj(leafkin).counters, 0, "a new object");
        assert_eq!(life(&g)[n - 1], 34, "{n} seats");
    }
}

// ---- Lands with different names ----

/// CR 708.2: a face-down land has no name, so Yedora's Forests don't count for Field of the Dead.
#[test]
fn a_face_down_land_has_no_name_for_field_of_the_dead() {
    for n in [2, 4] {
        for seventh in [false, true] {
            let mut g = multi(n);
            put(&mut g, 0, "Yedora, Grave Gardener");
            let bear = put(&mut g, 0, "Grizzly Bears");
            if seventh {
                put(&mut g, 0, "Command Tower");
            }
            let shock = hand(&mut g, 0, "Shock");
            act(&mut g, Action::Cast(shock));
            act(&mut g, Action::Target(Target::Object(bear)));
            run(&mut g, yes_or_first);
            assert_eq!(g.obj(bear).zone, Zone::Battlefield);
            assert!(g.obj(bear).face_down && g.types_of(bear).land);
            // The five basics and the Field itself: six names, and the seventh if there is one.
            let field = hand(&mut g, 0, "Field of the Dead");
            act(&mut g, Action::PlayLand(field));
            settle(&mut g);
            let made = g.permanents(0).filter(|&x| g.is_token(x)).count();
            assert_eq!(made, seventh as usize, "{n} seats, a seventh name: {seventh}");
        }
    }
}

// ---- "As this enters, choose ...", however it enters (CR 614.12) ----

/// The kind of the question asked now ("ChooseColor").
fn kind(g: &Game) -> String {
    let d = format!("{:?}", g.decision.as_ref().expect("a decision"));
    d.split([' ', '{', '(']).next().unwrap().to_string()
}

/// Seat 0 casts `spell` at `target`, answering each question with `f`: who was asked what.
fn asked_by(
    g: &mut Game,
    spell: &str,
    target: ObjId,
    f: impl Fn(&Game) -> Action,
) -> Vec<(PlayerId, String)> {
    let c = hand(g, 0, spell);
    let mut asked = Vec::new();
    act(g, Action::Cast(c));
    act(g, Action::Target(Target::Object(target)));
    run(g, |g| {
        let Pending::Decide(q) = g.pending else {
            panic!("{:?}", g.pending)
        };
        asked.push((q, kind(g)));
        f(g)
    });
    assert_eq!(g.obj(target).zone, Zone::Battlefield);
    assert_eq!(g.pending, Pending::Priority(0), "play goes on");
    asked
}

fn one(q: PlayerId, what: &str) -> Vec<(PlayerId, String)> {
    vec![(q, what.to_string())]
}

/// Reanimated from the last seat's graveyard: seat 0 controls it, so seat 0 chooses, not its owner.
#[test]
fn a_reanimated_metallic_mimics_controller_chooses_its_type() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Llanowar Elves");
        let mimic = graveyard(&mut g, n - 1, "Metallic Mimic");
        let asked = asked_by(&mut g, "Reanimate", mimic, first);
        assert_eq!(asked, one(0, "ChooseCreatureType"), "{n} seats");
        assert_eq!((g.obj(mimic).owner, g.obj(mimic).controller), (n - 1, 0));
        assert!(g.obj(mimic).chosen_type.is_some());
        // Blinked, it's a new object and the choice is made again.
        let asked = asked_by(&mut g, "Cloudshift", mimic, first);
        assert_eq!(asked, one(0, "ChooseCreatureType"), "{n} seats");
    }
}

/// Seat 0's Lions hit seat 1 for 2; with Saskia the player chosen is dealt 2 as well.
fn lions_hit_seat_1(mut g: Game, lions: ObjId) -> Vec<i32> {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlayer(lions, 1));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        g.step == Step::Main2 && matches!(g.pending, Pending::Priority(_))
    });
    life(&g)
}

/// Four seats: "As Saskia enters, choose a player", reanimated and then blinked.
#[test]
fn saskia_reanimated_or_blinked_chooses_a_player() {
    let mut g = multi(4);
    let lions = put(&mut g, 0, "Savannah Lions");
    let saskia = graveyard(&mut g, 0, "Saskia the Unyielding");
    let asked = asked_by(&mut g, "Zombify", saskia, |g| {
        let mut l = g.legal_actions();
        l.sort_by_key(|a| format!("{a:?}"));
        assert_eq!(l, (0..4).map(Action::ChoosePlayer).collect::<Vec<_>>());
        Action::ChoosePlayer(3)
    });
    assert_eq!(asked, one(0, "ChoosePlayer"));
    assert_eq!(lions_hit_seat_1(g.clone(), lions), [40, 38, 40, 38]);
    let asked = asked_by(&mut g, "Cloudshift", saskia, |_| Action::ChoosePlayer(2));
    assert_eq!(asked, one(0, "ChoosePlayer"));
    assert_eq!(lions_hit_seat_1(g, lions), [40, 38, 38, 40]);
}

/// The other choices: a color, a number, a card type, unleash.
#[test]
fn every_kind_of_enters_choice_is_asked_when_reanimated_and_blinked() {
    for n in [2, 4] {
        for (name, what) in [
            ("Quirion Elves", "ChooseColor"),
            ("Talion, the Kindly Lord", "ChooseNumber"),
            ("Serra's Emissary", "ChooseCardType"),
            ("Chaos Imps", "Unleash"),
        ] {
            let mut g = multi(n);
            let c = graveyard(&mut g, 0, name);
            let asked = asked_by(&mut g, "Zombify", c, first);
            assert_eq!(asked, one(0, what), "{n} seats: {name}");
            assert_eq!(g.obj(c).counters, (what == "Unleash") as i32);
            // Its own choice is gone: it asks again.
            let asked = asked_by(&mut g, "Cloudshift", c, no_or_first);
            assert_eq!(asked, one(0, what), "{n} seats: {name}, blinked");
            assert_eq!(g.obj(c).counters, 0);
        }
    }
}

/// Lands fetched: Cavern of Souls asks for a type, Thriving Heath for a color.
#[test]
fn a_fetched_land_asks_its_enters_choice() {
    for n in [2, 4] {
        for (name, what) in [
            ("Cavern of Souls", "ChooseCreatureType"),
            ("Thriving Heath", "ChooseColor"),
        ] {
            let mut g = multi(n);
            let land = g.add_card(0, cid(name), Zone::Library);
            let forest = named(&g, 0, "Forest")[0];
            let rotation = hand(&mut g, 0, "Crop Rotation");
            act(&mut g, Action::CastWith(rotation, forest));
            let mut asked = Vec::new();
            run(&mut g, |g| {
                if g.legal_actions().contains(&Action::Pick(land)) {
                    return Action::Pick(land);
                }
                if g.obj(land).zone == Zone::Battlefield {
                    asked.push(kind(g));
                }
                first(g)
            });
            assert_eq!(asked, [what], "{n} seats: {name}");
            assert_eq!(g.pending, Pending::Priority(0));
            let o = g.obj(land);
            assert!(o.chosen_type.is_some() || o.chosen_color.is_some());
        }
    }
}

/// Two that enter together each ask, one after the other.
#[test]
fn a_siege_and_an_artifact_returned_together_both_ask() {
    let mut g = game2();
    put(&mut g, 0, "Llanowar Elves");
    let siege = graveyard(&mut g, 0, "Outpost Siege");
    let horn = graveyard(&mut g, 0, "Herald's Horn");
    let vaults = hand(&mut g, 0, "Open the Vaults");
    let mut asked = Vec::new();
    cast_with(&mut g, vaults, |g| {
        asked.push(kind(g));
        first(g)
    });
    asked.sort();
    assert_eq!(asked, ["ChooseCreatureType", "ChooseEnterMode"]);
    assert!(g.obj(siege).chosen_mode.is_some() && g.obj(horn).chosen_type.is_some());
}

/// Cast, each asks once, as before.
#[test]
fn a_cast_permanent_still_asks_its_enters_choice_once() {
    for n in [2, 4] {
        for (name, what) in [
            ("Metallic Mimic", "ChooseCreatureType"),
            ("Quirion Elves", "ChooseColor"),
            ("Talion, the Kindly Lord", "ChooseNumber"),
            ("Serra's Emissary", "ChooseCardType"),
            ("Chaos Imps", "Unleash"),
            ("Outpost Siege", "ChooseEnterMode"),
        ] {
            let mut g = multi(n);
            put(&mut g, 0, "Llanowar Elves");
            let c = hand(&mut g, 0, name);
            let mut asked = Vec::new();
            cast_with(&mut g, c, |g| {
                asked.push(kind(g));
                first(g)
            });
            assert_eq!(asked, [what], "{n} seats: {name}");
            assert_eq!(g.pending, Pending::Priority(0));
        }
    }
}

/// `c` attacks `q`: with two players there's no one else to name.
fn attack(n: usize, c: ObjId, q: usize) -> Action {
    if n == 2 {
        Action::Attack(c)
    } else {
        Action::AttackPlayer(c, q)
    }
}

/// CR 603.2c: "Whenever a Snake you control deals combat damage to a player, you may draw a card"
/// triggers once for each Snake, also when they hit the same player, and each asks. A creature
/// that isn't a Snake doesn't trigger it.
#[test]
fn seshiro_triggers_for_each_snake() {
    for (n, hit) in [(2, [1, 1]), (4, [3, 3]), (4, [1, 2])] {
        for (answers, drawn) in [([Action::Yes, Action::Yes], 2), ([Action::Yes, Action::No], 1)] {
            let mut g = multi(n);
            put(&mut g, 0, "Seshiro the Anointed");
            let snakes = [
                put(&mut g, 0, "Sosuke, Son of Seshiro"),
                put(&mut g, 0, "Sakura-Tribe Elder"),
            ];
            let bears = put(&mut g, 0, "Grizzly Bears");
            let cards = g.players[0].hand.len();
            while !matches!(g.pending, Pending::DeclareAttackers(_)) {
                act(&mut g, Action::PassPriority);
            }
            for (x, q) in [(snakes[0], hit[0]), (snakes[1], hit[1]), (bears, hit[0])] {
                act(&mut g, attack(n, x, q));
            }
            act(&mut g, Action::FinishAttacks);
            let mut asked = 0;
            let mut guard = 0;
            while g.step != Step::Main2 {
                guard += 1;
                assert!(guard < 500, "{:?}", g.pending);
                let a = match g.pending {
                    Pending::DeclareBlockers(_) => Action::FinishBlocks,
                    Pending::Decide(0) => {
                        asked += 1;
                        *answers.get(asked - 1).expect("asked twice")
                    }
                    _ => Action::PassPriority,
                };
                act(&mut g, a);
            }
            assert_eq!(asked, 2, "{n} seats, {hit:?}");
            assert_eq!(g.players[0].hand.len(), cards + drawn, "{n} seats, {hit:?}");
        }
    }
}

/// CR 400.7: "put a +1/+1 counter on this creature" can't find the new object its creature became
/// after it left and came back. An activated ability, with and without a blink in response.
#[test]
fn a_counter_for_itself_doesnt_follow_a_blinked_creature() {
    for n in [2, 4] {
        for blinked in [false, true] {
            let mut g = multi(n);
            let jenara = put(&mut g, 0, "Jenara, Asura of War");
            let blink = hand(&mut g, 0, "Cloudshift");
            act(&mut g, Action::Activate(jenara, 0));
            assert_eq!(g.items.len(), 1);
            if blinked {
                cast_with(&mut g, blink, pick(vec![Target::Object(jenara)]));
            } else {
                settle(&mut g);
            }
            assert_eq!(g.obj(jenara).zone, Zone::Battlefield);
            assert_eq!(g.obj(jenara).counters, i32::from(!blinked), "{n} seats");
            // The new object's own ability works.
            act(&mut g, Action::Activate(jenara, 0));
            settle(&mut g);
            assert_eq!(g.obj(jenara).counters, 1 + i32::from(!blinked), "{n} seats");
        }
    }
}

/// The same for a triggered ability: both of Managorger Hydra's triggers (the Bears and Cloudshift)
/// are the first Hydra's.
#[test]
fn a_counter_trigger_doesnt_follow_a_blinked_creature() {
    for n in [2, 4] {
        for blinked in [false, true] {
            let mut g = multi(n);
            let hydra = put(&mut g, 0, "Managorger Hydra");
            let blink = hand(&mut g, 0, "Cloudshift");
            let bears = hand(&mut g, 0, "Grizzly Bears");
            act(&mut g, Action::Cast(bears));
            if blinked {
                cast_with(&mut g, blink, pick(vec![Target::Object(hydra)]));
            } else {
                settle(&mut g);
            }
            assert_eq!(g.obj(hydra).zone, Zone::Battlefield);
            assert_eq!(g.obj(hydra).counters, i32::from(!blinked), "{n} seats");
        }
    }
}

/// An ability that moves its own card onto the battlefield still finds it (CR 400.7): Gallia
/// returns with her counter.
#[test]
fn gallia_still_returns_with_her_counter() {
    for n in [2, 4] {
        let mut g = multi(n);
        let gallia = graveyard(&mut g, 0, "Gallia, Tragic Host");
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::ActivateWith(gallia, 0, bears));
        settle(&mut g);
        let o = g.obj(gallia);
        assert_eq!((o.zone, o.tapped, o.counters), (Zone::Battlefield, true, 1));
    }
}

// ---- The condition of a triggered ability whose source has left (CR 603.4, 608.2h, 113.7a) ----

/// Casts `name` in response, at `at`, and resolves everything, choosing `also` as a target when
/// it's offered.
fn respond(g: &mut Game, name: &str, at: ObjId, also: Vec<Target>) {
    assert!(!g.items.is_empty(), "nothing to respond to");
    supported(name);
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    let mut want = vec![Target::Object(at)];
    want.extend(also);
    let mut f = pick(want);
    run(g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            Action::Yes
        } else {
            f(g)
        }
    });
}

/// Until there's something on the stack and seat 0 has priority; targets from `want`.
fn until_triggered(g: &mut Game, want: Vec<Target>) {
    let mut guard = 0;
    let mut f = pick(want);
    while g.items.is_empty() || g.pending != Pending::Priority(0) {
        guard += 1;
        assert!(guard < 200, "{:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// "When this creature enters, if it was kicked": it was, whatever has become of it.
#[test]
fn a_kicked_creature_that_left_was_still_kicked() {
    for n in [2, 4] {
        for (response, there) in [("Unsummon", Zone::Hand), ("Cloudshift", Zone::Battlefield)] {
            let mut g = multi(n);
            let theirs = put(&mut g, n - 1, "Grizzly Bears");
            let k = hand(&mut g, 0, "Gatekeeper of Malakir");
            act(&mut g, Action::CastKicked(k));
            while g.obj(k).zone == Zone::Stack {
                act(&mut g, Action::PassPriority);
            }
            until_triggered(&mut g, vec![Target::Player(n - 1)]);
            respond(&mut g, response, k, vec![]);
            assert_eq!(g.obj(k).zone, there);
            assert_eq!(g.obj(theirs).zone, Zone::Graveyard, "{n} seats, {response}");
        }
    }
}

/// "When Zacama enters, if you cast it, untap all lands you control": the new object wasn't cast,
/// but the one the ability is about was.
#[test]
fn a_blinked_creature_was_still_cast() {
    for n in [2, 4] {
        let mut g = multi(n);
        let z = hand(&mut g, 0, "Zacama, Primal Calamity");
        act(&mut g, Action::Cast(z));
        while g.obj(z).zone == Zone::Stack {
            act(&mut g, Action::PassPriority);
        }
        until_triggered(&mut g, vec![]);
        assert!(g.permanents(0).any(|x| g.obj(x).tapped));
        respond(&mut g, "Cloudshift", z, vec![]);
        assert_eq!(g.obj(z).zone, Zone::Battlefield);
        assert!(!g.permanents(0).any(|x| g.obj(x).tapped), "{n} seats");
    }
}

/// A level's triggered ability on the stack doesn't need its Class any more (CR 113.7a).
#[test]
fn a_class_levels_trigger_resolves_without_the_class() {
    for n in [2, 4] {
        let mut g = multi(n);
        let class = put(&mut g, 0, "Wizard Class");
        g.objects[class.0 as usize].class_level = 3;
        let bears = put(&mut g, 0, "Grizzly Bears");
        let d = hand(&mut g, 0, "Opt");
        act(&mut g, Action::Cast(d));
        while g.obj(d).zone == Zone::Stack || g.items.is_empty() {
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                _ => pick(vec![Target::Object(bears)])(&g),
            };
            act(&mut g, a);
        }
        until_triggered(&mut g, vec![Target::Object(bears)]);
        respond(&mut g, "Disenchant", class, vec![Target::Object(bears)]);
        assert_eq!(g.obj(class).zone, Zone::Graveyard);
        assert_eq!(g.obj(bears).counters, 1, "{n} seats");
    }
}

/// An animated land's own "Whenever this creature attacks" too.
#[test]
fn den_of_the_bugbears_goblin_comes_when_the_den_is_bounced() {
    for n in [2, 4] {
        let mut g = multi(n);
        let den = put(&mut g, 0, "Den of the Bugbear");
        act(&mut g, Action::Activate(den, 0));
        settle(&mut g);
        g.objects[den.0 as usize].tapped = false;
        while !matches!(g.pending, Pending::DeclareAttackers(_)) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, attack(n, den, n - 1));
        act(&mut g, Action::FinishAttacks);
        until_triggered(&mut g, vec![]);
        respond(&mut g, "Unsummon", den, vec![]);
        assert_eq!(g.obj(den).zone, Zone::Hand);
        assert_eq!(tokens(&g, 0, "Goblin").len(), 1, "{n} seats");
    }
}

/// "If this enchantment has three or more quest counters on it": as many as it last had. With two
/// it doesn't trigger.
#[test]
fn bloodchief_ascension_counts_the_quest_counters_it_last_had() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        let a = put(&mut g, 0, "Bloodchief Ascension");
        g.objects[a.0 as usize].quest = 3;
        let theirs = put(&mut g, q, "Grizzly Bears");
        let kill = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(kill));
        act(&mut g, Action::Target(Target::Object(theirs)));
        while g.obj(theirs).zone == Zone::Battlefield {
            act(&mut g, Action::PassPriority);
        }
        until_triggered(&mut g, vec![]);
        let before = life(&g);
        respond(&mut g, "Disenchant", a, vec![]);
        assert_eq!(g.obj(a).zone, Zone::Graveyard);
        let mut after = before.clone();
        after[q] -= 2;
        after[0] += 2;
        assert_eq!(life(&g), after, "{n} seats");
    }
}

/// A condition about something else is still checked as the ability resolves (CR 603.4), also when
/// the source has left: "if you control an artifact".
#[test]
fn a_condition_that_became_false_still_stops_the_ability() {
    for (n, turn) in [(2, 5), (4, 7)] {
        for artifact_too in [false, true] {
            let mut g = multi(n);
            let network = put(&mut g, 0, "Thopter Spy Network");
            let ring = put(&mut g, 0, "Sol Ring");
            advance(&mut g, |g| {
                g.turn == turn && !g.items.is_empty() && g.pending == Pending::Priority(0)
            });
            assert_eq!((g.active, g.step), (0, Step::Upkeep));
            if artifact_too {
                let c = hand(&mut g, 0, "Disenchant");
                act(&mut g, Action::Cast(c));
                act(&mut g, Action::Target(Target::Object(ring)));
            }
            respond(&mut g, "Disenchant", network, vec![]);
            assert_eq!(g.obj(network).zone, Zone::Graveyard);
            let made = tokens(&g, 0, "Thopter").len();
            assert_eq!(made, usize::from(!artifact_too), "{n} seats");
        }
    }
}

// ---- Lands put onto the battlefield, tapped or not (CR 614.1c, 614.12) ----

/// Casts `spell`, finding `land` in seat 0's library, and returns whether it entered tapped.
fn found_land_is_tapped(g: &mut Game, spell: &str, land: ObjId) -> bool {
    supported(spell);
    let c = hand(g, 0, spell);
    cast_with(g, c, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(land)) {
            Action::Pick(land)
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(land).zone, Zone::Battlefield, "{spell}");
    g.obj(land).tapped
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// "Put that card onto the battlefield" doesn't untap a land with "This land enters tapped".
#[test]
fn a_searched_land_that_enters_tapped_enters_tapped() {
    for n in [2, 4] {
        for (spell, land, tapped) in [
            ("Nature's Lore", "Ketria Triome", true),
            ("Nature's Lore", "Forest", false),
            ("Farseek", "Ketria Triome", true),
            ("Farseek", "Island", true),
        ] {
            let mut g = multi(n);
            let c = library(&mut g, 0, land);
            assert_eq!(
                found_land_is_tapped(&mut g, spell, c),
                tapped,
                "{n} seats: {spell}, {land}"
            );
        }
    }
}

/// "Lands you control enter untapped" also applies to a land an effect puts onto the battlefield
/// tapped, but only to its controller's.
#[test]
fn spelunking_untaps_a_land_put_onto_the_battlefield_tapped() {
    for n in [2, 4] {
        for (whose, tapped) in [(0, false), (n - 1, true)] {
            for land in ["Ketria Triome", "Island"] {
                let mut g = multi(n);
                put(&mut g, whose, "Spelunking");
                let c = library(&mut g, 0, land);
                assert_eq!(
                    found_land_is_tapped(&mut g, "Farseek", c),
                    tapped,
                    "{n} seats: {land}"
                );
            }
        }
        let mut g = multi(n);
        put(&mut g, 0, "Spelunking");
        let c = library(&mut g, 0, "Ketria Triome");
        assert!(!found_land_is_tapped(&mut g, "Nature's Lore", c), "{n} seats");
    }
}

/// Whether the game is asking which of "enters tapped" and "enter untapped" comes last.
fn asks_untapped(g: &Game) -> bool {
    format!("{:?}", g.decision).contains("W4Bugs16EntersUntapped")
}

/// Resolves everything, picking from `want` in order and answering that question with `untapped`.
/// Gives how often it was asked.
fn settle_lands(g: &mut Game, want: &[ObjId], untapped: bool) -> usize {
    let mut asked = 0;
    run(g, |g| {
        let l = g.legal_actions();
        if asks_untapped(g) {
            asked += 1;
            assert_eq!(g.pending, Pending::Decide(0), "the land's controller");
            assert_eq!(l, vec![Action::Yes, Action::No]);
            return if untapped { Action::Yes } else { Action::No };
        }
        want.iter()
            .map(|&c| Action::Pick(c))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| no_or_first(g))
    });
    asked
}

/// A land that would enter tapped by a replacement effect, under "lands you control enter
/// untapped": its controller orders the two effects (CR 616.1), so they choose.
#[test]
fn spelunking_lets_the_player_choose_for_a_land_that_enters_tapped() {
    for n in [2, 4] {
        for untapped in [true, false] {
            for (spell, land) in [
                ("", "Ketria Triome"),
                ("", "Breeding Pool"),
                ("Nature's Lore", "Ketria Triome"),
                ("Nature's Lore", "Breeding Pool"),
                ("Farseek", "Ketria Triome"),
            ] {
                let mut g = multi(n);
                put(&mut g, 0, "Spelunking");
                let c = if spell.is_empty() {
                    let c = hand(&mut g, 0, land);
                    act(&mut g, Action::PlayLand(c));
                    c
                } else {
                    let c = library(&mut g, 0, land);
                    let s = hand(&mut g, 0, spell);
                    act(&mut g, Action::Cast(s));
                    c
                };
                let asked = settle_lands(&mut g, &[c], untapped);
                let what = format!("{n} seats: {spell} {land}, {untapped}");
                assert_eq!(g.obj(c).zone, Zone::Battlefield, "{what}");
                assert_eq!(asked, 1, "{what}");
                assert_eq!(g.obj(c).tapped, !untapped, "{what}");
                assert_eq!(life(&g)[0], 40, "{what}");
            }
        }
    }
}

/// The same when the other effect is an opponent's (Archon of Emeria), and for Vesuva.
#[test]
fn spelunking_lets_the_player_choose_whatever_taps_the_land() {
    for n in [2, 4] {
        for untapped in [true, false] {
            let mut g = multi(n);
            supported("Archon of Emeria");
            put(&mut g, 0, "Spelunking");
            put(&mut g, n - 1, "Archon of Emeria");
            let c = hand(&mut g, 0, "Command Tower");
            act(&mut g, Action::PlayLand(c));
            assert_eq!(settle_lands(&mut g, &[], untapped), 1, "{n} seats");
            assert_eq!(g.obj(c).tapped, !untapped, "{n} seats");

            let mut g = multi(n);
            put(&mut g, 0, "Spelunking");
            let plains = named(&g, 0, "Plains")[0];
            let c = hand(&mut g, 0, "Vesuva");
            act(&mut g, Action::PlayLand(c));
            assert_eq!(settle_lands(&mut g, &[plains], untapped), 1, "{n} seats");
            assert_eq!(g.def_of(c).name, "Plains", "{n} seats");
            assert_eq!(g.obj(c).tapped, !untapped, "{n} seats");
        }
    }
}

/// A land an effect puts onto the battlefield tapped, with nothing of its own: that's no
/// replacement effect, so there's nothing to order. It enters untapped, and nothing is asked.
#[test]
fn spelunking_asks_nothing_for_a_land_an_effect_puts_there_tapped() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Spelunking");
        let c = library(&mut g, 0, "Island");
        let s = hand(&mut g, 0, "Farseek");
        act(&mut g, Action::Cast(s));
        assert_eq!(settle_lands(&mut g, &[c], false), 0, "{n} seats");
        assert_eq!(g.obj(c).zone, Zone::Battlefield);
        assert!(!g.obj(c).tapped, "{n} seats");
    }
}

/// "Lands you control enter untapped" says nothing about a land that enters at the same time (CR
/// 614.12), whichever the game moves first.
#[test]
fn spelunking_doesnt_untap_a_land_that_enters_together_with_it() {
    for n in [2, 4] {
        for land_first in [true, false] {
            supported("Eerie Ultimatum");
            let mut g = multi(n);
            let land = graveyard(&mut g, 0, "Ketria Triome");
            let spelunking = graveyard(&mut g, 0, "Spelunking");
            let s = hand(&mut g, 0, "Eerie Ultimatum");
            let mut want = [land, spelunking];
            if !land_first {
                want.reverse();
            }
            act(&mut g, Action::Cast(s));
            assert_eq!(settle_lands(&mut g, &want, true), 0, "{n} seats, {land_first}");
            assert_eq!(g.obj(land).zone, Zone::Battlefield);
            assert_eq!(g.obj(spelunking).zone, Zone::Battlefield);
            assert!(g.obj(land).tapped, "{n} seats, {land_first}");
            // It does for the next one.
            let next = hand(&mut g, 0, "Savage Lands");
            act(&mut g, Action::PlayLand(next));
            assert_eq!(settle_lands(&mut g, &[], true), 1, "{n} seats");
            assert!(!g.obj(next).tapped, "{n} seats");

            // Gond Gate returned with another Gate, "tapped".
            supported("Splendid Reclamation");
            let mut g = multi(n);
            let mut gates = ["Gond Gate", "Heap Gate"];
            if land_first {
                gates.reverse();
            }
            let gates = gates.map(|name| graveyard(&mut g, 0, name));
            let s = hand(&mut g, 0, "Splendid Reclamation");
            act(&mut g, Action::Cast(s));
            assert_eq!(settle_lands(&mut g, &[], true), 0, "{n} seats, {land_first}");
            for c in gates {
                assert_eq!(g.obj(c).zone, Zone::Battlefield);
                assert!(g.obj(c).tapped, "{n} seats, {land_first}: {}", g.def_of(c).name);
            }
        }
    }
}

/// "Create a token for each creature card in your graveyard" doesn't untap tokens that something
/// has enter tapped (Authority of the Consuls, CR 614.1c).
#[test]
fn tokens_for_each_creature_card_enter_tapped_under_authority_of_the_consuls() {
    for n in [2, 4] {
        for (whose, tapped) in [(n - 1, true), (0, false)] {
            supported("Spider Spawning");
            let mut g = multi(n);
            put(&mut g, whose, "Authority of the Consuls");
            graveyard(&mut g, 0, "Grizzly Bears");
            graveyard(&mut g, 0, "Savannah Lions");
            let c = hand(&mut g, 0, "Spider Spawning");
            cast_with(&mut g, c, first);
            let spiders = tokens(&g, 0, "Spider");
            assert_eq!(spiders.len(), 2, "{n} seats");
            for t in spiders {
                assert_eq!(g.obj(t).tapped, tapped, "{n} seats");
            }
        }
    }
}

/// Two effects have Vesuva enter tapped (its own, as the copy, and Archon of Emeria's): it's still
/// one question, asked once it's known what it copies.
#[test]
fn spelunking_asks_once_about_a_vesuva_two_effects_have_enter_tapped() {
    for n in [2, 4] {
        for untapped in [true, false] {
            let mut g = multi(n);
            put(&mut g, 0, "Spelunking");
            put(&mut g, n - 1, "Archon of Emeria");
            let plains = named(&g, 0, "Plains")[0];
            let c = hand(&mut g, 0, "Vesuva");
            act(&mut g, Action::PlayLand(c));
            assert!(!asks_untapped(&g), "{n} seats: what it copies comes first");
            assert_eq!(settle_lands(&mut g, &[plains], untapped), 1, "{n} seats");
            assert_eq!(g.def_of(c).name, "Plains", "{n} seats");
            assert_eq!(g.obj(c).tapped, !untapped, "{n} seats");
        }
    }
}
