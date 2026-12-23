//! Push 3 core, lane W: teamwork (bolt-core game/w3c_w.rs) and its cards (src/scripts/w3_c_w.rs).
//! Helpers from lane S18's tests/w3_s18.rs.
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

// ---- teamwork ----

fn seat_card(g: &mut Game, p: usize, name: &str, zone: Zone) -> ObjId {
    g.add_card(p, cid(name), zone)
}

fn ob(g: &Game, x: ObjId) -> &bolt_core::game::Object {
    &g.objects[x.0 as usize]
}

fn tapped(g: &Game, x: ObjId) -> bool {
    ob(g, x).tapped
}

fn offers(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// The creatures `Decision::W3cWTeamwork` offers to tap now.
fn helpers(g: &Game) -> Vec<ObjId> {
    assert!(
        matches!(g.decision, Some(Decision::W3cWTeamwork { .. })),
        "{:?}",
        g.decision
    );
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

/// Answers the teamwork question by tapping `taps`.
fn tap_for_it(g: &mut Game, taps: &[ObjId]) {
    for &x in taps {
        act(g, Action::Pick(x));
    }
    act(g, Action::Yes);
}

/// Casts `card` using teamwork, tapping `taps`.
fn using_teamwork(g: &mut Game, card: ObjId, taps: &[ObjId]) {
    act(g, Action::CastKicked(card));
    tap_for_it(g, taps);
}

fn aim(g: &mut Game, targets: &[ObjId]) {
    for &x in targets {
        act(g, Action::Target(Target::Object(x)));
    }
}

/// Passes until seat `p` has priority with something on the stack.
fn to_seat(g: &mut Game, p: usize) {
    while g.pending != Pending::Priority(p) {
        assert!(!g.items.is_empty());
        act(g, Action::PassPriority);
    }
}

#[test]
fn every_w3_c_w_card_is_supported() {
    for &name in bolt_cards::scripts::W3_C_W_SCRIPTED {
        supported(name);
    }
}

/// The fence: only this lane's cards have teamwork, and a kicker is cast as it always was.
#[test]
fn cards_without_teamwork_are_unchanged() {
    let set = set("CMD").unwrap();
    for d in set.defs.iter() {
        let lane =
            bolt_cards::scripts::W3_C_W_SCRIPTED.contains(&d.name.as_str()) && d.name != "Agent Maria Hill";
        assert_eq!(d.zones.w3c_w_teamwork > 0, lane, "{}", d.name);
    }
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 0, "Ordinary Bear");
    let whoosh = hand(&mut g, 0, "Whoosh!");
    act(&mut g, Action::CastKicked(whoosh));
    assert_eq!(
        object_targets(&g).len(),
        g.legal_actions().len(),
        "straight to its target"
    );
    aim(&mut g, &[bear]);
    assert!(ob(&g, whoosh).kicked);
    settle(&mut g);
    assert_eq!(ob(&g, bear).zone, Zone::Hand);
}

#[test]
fn teamwork_is_offered_only_when_it_can_be_paid() {
    let mut g = game2();
    let theirs = put(&mut g, 1, "Yargle and Multani");
    let tactics = hand(&mut g, 0, "Team Tactics");
    let (plain, with) = (Action::Cast(tactics), Action::CastKicked(tactics));
    assert!(
        offers(&g, plain) && !offers(&g, with),
        "an opponent's creature doesn't help"
    );
    put(&mut g, 0, "Birds of Paradise");
    assert!(!offers(&g, with), "no power");
    let bear = put(&mut g, 0, "Grizzly Bears");
    g.objects[bear.0 as usize].tapped = true;
    assert!(!offers(&g, with), "tapped");
    g.objects[bear.0 as usize].tapped = false;
    g.objects[bear.0 as usize].since_turn = g.turn; // summoning-sick: fine (CR 302.6)
    assert!(offers(&g, plain) && offers(&g, with));
    using_teamwork(&mut g, tactics, &[bear]);
    aim(&mut g, &[theirs]);
    assert!(tapped(&g, bear) && !tapped(&g, theirs));
}

#[test]
fn the_player_picks_exactly_which_creatures_are_tapped() {
    let mut g = game2();
    let bears: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    let birds = put(&mut g, 0, "Birds of Paradise");
    let theirs = put(&mut g, 1, "Ordinary Bear");
    let nuts = hand(&mut g, 0, "Go Nuts!"); // teamwork 3
    act(&mut g, Action::CastKicked(nuts));
    let mut all = helpers(&g);
    all.sort();
    assert_eq!(
        all,
        [bears.clone(), vec![birds]].concat(),
        "any number, of any power"
    );
    assert!(!offers(&g, Action::Yes));
    act(&mut g, Action::Pick(bears[2]));
    assert!(!offers(&g, Action::Yes), "power 2 of 3");
    act(&mut g, Action::Pick(birds));
    assert!(!offers(&g, Action::Yes));
    act(&mut g, Action::Pick(bears[0]));
    assert!(offers(&g, Action::Yes));
    assert_eq!(helpers(&g), vec![bears[1]], "more than are needed may be tapped");
    // Backing out pays nothing.
    let mut back = g.clone();
    act(&mut back, Action::No);
    assert_eq!(back.pending, Pending::Priority(0));
    assert_eq!(ob(&back, nuts).zone, Zone::Hand);
    assert!(back.permanents(0).all(|x| !tapped(&back, x)));
    assert!(offers(&back, Action::CastKicked(nuts)));

    act(&mut g, Action::Yes);
    aim(&mut g, &[bears[1], bears[1], theirs]);
    let state: Vec<bool> = [bears[0], bears[1], bears[2], birds]
        .map(|x| tapped(&g, x))
        .into();
    assert_eq!(state, [true, false, true, true]);
    settle(&mut g);
}

/// A creature tapped for teamwork can't also make the spell's mana, and the picks never leave the
/// spell unpayable.
#[test]
fn a_creature_pays_only_one_part_of_the_cost() {
    let mut g = game_with(2, 0);
    let elf = put(&mut g, 0, "Llanowar Elves");
    let bear = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Grizzly Bears");
    let nuts = hand(&mut g, 0, "Go Nuts!"); // {G}, teamwork 3
    assert!(offers(&g, Action::CastModal(nuts, 0)));
    assert!(
        !offers(&g, Action::CastKicked(nuts)),
        "the elf is needed for both"
    );
    let elf2 = put(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::CastKicked(nuts));
    act(&mut g, Action::Pick(elf));
    assert_eq!(helpers(&g), vec![bear], "the other elf pays the mana");
    act(&mut g, Action::Pick(bear));
    assert!(helpers(&g).is_empty());
    act(&mut g, Action::Yes);
    let mine = object_targets(&g)[0];
    aim(&mut g, &[mine]);
    let (a, b) = (bear, g.permanents(1).next().unwrap());
    aim(&mut g, &[a, b]);
    assert!([elf, elf2, bear].iter().all(|&x| tapped(&g, x)));
    assert_eq!(ob(&g, nuts).zone, Zone::Stack);
}

#[test]
fn harmonize_and_flashback_ask_too() {
    let mut g = game2();
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Balduvian Bears"));
    let tactics = graveyard(&mut g, 0, "Team Tactics");
    g.objects[tactics.0 as usize].harmonize_eot = true;
    let mut h = g.clone();
    act(&mut h, Action::CastHarmonize(tactics, a));
    assert_eq!(
        helpers(&h),
        vec![b],
        "the creature tapped for harmonize is spoken for"
    );
    tap_for_it(&mut h, &[b]);
    aim(&mut h, &[a]);
    assert!(tapped(&h, a) && tapped(&h, b));
    settle(&mut h);
    assert!(h.keywords(a).has(Keywords::TRAMPLE));

    g.objects[tactics.0 as usize].harmonize_eot = false;
    g.objects[tactics.0 as usize].flashback_eot = true;
    for teamwork in [true, false] {
        let mut h = g.clone();
        act(&mut h, Action::CastFlashback(tactics));
        if teamwork {
            tap_for_it(&mut h, &[b]);
        } else {
            act(&mut h, Action::No); // cast without it
        }
        aim(&mut h, &[a]);
        settle(&mut h);
        assert_eq!(ob(&h, tactics).zone, Zone::Exile);
        assert_eq!(h.keywords(a).has(Keywords::TRAMPLE), teamwork);
        assert!(h.keywords(a).has(Keywords::DOUBLE_STRIKE));
        assert_eq!(tapped(&h, b), teamwork);
    }
}

/// A modal card given flashback: teamwork is asked on the way, and pays the flashback cost, never the
/// card's own cost from a graveyard.
#[test]
fn a_modal_flashback_cast_may_use_teamwork() {
    let mut g = game2();
    let helper = put(&mut g, 0, "Alpine Grizzly");
    let crab = put(&mut g, 0, "Ancient Crab"); // 1/5
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let bite = graveyard(&mut g, 0, "Widow's Bite");
    g.objects[bite.0 as usize].flashback_eot = true;
    assert!(!offers(&g, Action::CastKicked(bite)));
    // With or without a mode in the action: teamwork chooses both instead.
    let cast = g.legal_actions().into_iter().find(|a| match a {
        Action::CastFlashback(c) | Action::CastModal(c, _) => *c == bite,
        _ => false,
    });
    act(&mut g, cast.expect("castable with flashback"));
    tap_for_it(&mut g, &[helper]);
    aim(&mut g, &[crab, theirs]);
    settle(&mut g);
    assert!(g.keywords(crab).has(Keywords::DEATHTOUCH));
    assert_eq!(ob(&g, theirs).zone, Zone::Graveyard);
    assert_eq!(ob(&g, bite).zone, Zone::Exile, "flashback");
}

/// Hoarding Broodlord gives a spell cast from exile convoke: a creature tapped for teamwork can't
/// convoke too.
#[test]
fn a_creature_cant_pay_for_teamwork_and_convoke() {
    let mut g = game_with(2, 0);
    let broodlord = put(&mut g, 0, "Hoarding Broodlord");
    let trader = put(&mut g, 0, "Dwarven Trader"); // the only red one
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Balduvian Bears"));
    let tactics = seat_card(&mut g, 0, "Team Tactics", Zone::Exile); // {1}{R}, teamwork 1
    g.objects[tactics.0 as usize].playable = Some((0, g.turn));
    using_teamwork(&mut g, tactics, &[a]);
    aim(&mut g, &[b]);
    assert!(
        matches!(g.decision, Some(Decision::W3cPConvoke { .. })),
        "{:?}",
        g.decision
    );
    assert!(!offers(&g, Action::Pick(a)), "tapped for teamwork");
    assert!(offers(&g, Action::Pick(b)) && offers(&g, Action::Pick(broodlord)));
    act(&mut g, Action::Pick(b));
    if matches!(g.decision, Some(Decision::W3cPConvoke { .. })) {
        act(&mut g, Action::Yes);
    }
    assert_eq!(ob(&g, tactics).zone, Zone::Stack);
    let state = [broodlord, trader, a, b].map(|x| tapped(&g, x));
    assert_eq!(state, [false, true, true, true]);
    settle(&mut g);
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
}

/// An alternative cost (Fist of Suns) with teamwork's additional one, and a spell that has a legal
/// target only with teamwork.
#[test]
fn an_alternative_cost_can_be_paid_with_teamwork() {
    let mut g = game2();
    put(&mut g, 0, "Fist of Suns");
    let bear = put(&mut g, 0, "Grizzly Bears");
    g.objects[bear.0 as usize].tapped = true;
    let alliance = hand(&mut g, 0, "Cruel Alliance");
    let big = put(&mut g, 1, "Gigantosaurus");
    assert!(
        offers(&g, Action::CastAlternative(alliance)),
        "the bear is a target"
    );
    g.objects[bear.0 as usize].tapped = false;
    act(&mut g, Action::CastAlternative(alliance));
    tap_for_it(&mut g, &[bear]);
    aim(&mut g, &[big]);
    settle(&mut g);
    assert_eq!(ob(&g, big).zone, Zone::Exile);
    assert_eq!(life(&g), [43, 40]);
}

#[test]
fn a_free_cast_may_use_teamwork() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Omniscience");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let blast = hand(&mut g, 0, "Repulsor Blast");
    let theirs = put(&mut g, 1, "Ordinary Bear");
    using_teamwork(&mut g, blast, &[bear]);
    aim(&mut g, &[theirs]);
    settle(&mut g);
    assert_eq!(life(&g), [40, 38]);
    assert!(tapped(&g, bear));
}

/// Isochron Scepter: teamwork is an additional cost, so the copy cast without paying its mana cost
/// may be cast using it (CR 118.9d, 707.12).
#[test]
fn isochron_scepters_copy_may_use_teamwork() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Ordinary Bear");
    let tactics = hand(&mut g, 0, "Team Tactics");
    let scepter = hand(&mut g, 0, "Isochron Scepter");
    act(&mut g, Action::Cast(scepter));
    run(&mut g, |g| {
        let imprint = Action::Pick(tactics);
        if offers(g, imprint) {
            imprint
        } else {
            first(g)
        }
    });
    assert_eq!(ob(&g, tactics).zone, Zone::Exile);
    let window = |g: &mut Game| -> Vec<Action> {
        act(g, Action::Activate(scepter, 0));
        advance(g, |g| matches!(g.pending, Pending::FreeCast(0)));
        g.legal_actions()
    };
    let with = |l: &[Action]| {
        l.iter().find_map(|a| match a {
            Action::CastKicked(c) => Some(*c),
            _ => None,
        })
    };
    // Nothing to tap: only the plain cast.
    let mut h = g.clone();
    h.objects[bear.0 as usize].tapped = true;
    let l = window(&mut h);
    assert!(l.iter().any(|a| matches!(a, Action::Cast(_))) && with(&l).is_none());

    let l = window(&mut g);
    let copy = with(&l).expect("the copy is offered with teamwork");
    assert_ne!(copy, tactics, "a copy, not the exiled card");
    assert!(l.contains(&Action::Cast(copy)));
    for teamwork in [true, false] {
        let mut h = g.clone();
        if teamwork {
            using_teamwork(&mut h, copy, &[bear]);
        } else {
            act(&mut h, Action::Cast(copy));
        }
        aim(&mut h, &[theirs]);
        settle(&mut h);
        assert_eq!(tapped(&h, bear), teamwork);
        assert!(h.keywords(theirs).has(Keywords::DOUBLE_STRIKE));
        assert_eq!(h.keywords(theirs).has(Keywords::TRAMPLE), teamwork);
        assert_eq!(ob(&h, tactics).zone, Zone::Exile, "still imprinted");
    }
}

/// In a free-cast window, backing out of the creatures returns to the window.
#[test]
fn backing_out_in_a_free_cast_window_keeps_the_window() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Ordinary Bear");
    let expertise = hand(&mut g, 0, "Rishkar's Expertise");
    let blast = hand(&mut g, 0, "Repulsor Blast");
    act(&mut g, Action::Cast(expertise));
    advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(0)));
    act(&mut g, Action::CastKicked(blast));
    act(&mut g, Action::No);
    assert_eq!(g.pending, Pending::FreeCast(0));
    using_teamwork(&mut g, blast, &[bear]);
    aim(&mut g, &[theirs]);
    settle(&mut g);
    assert_eq!(life(&g), [40, 38]);
    assert_eq!(ob(&g, theirs).zone, Zone::Graveyard);
}

/// CR 707.10: a copy of a spell cast using teamwork was "cast using teamwork" too.
#[test]
fn a_copy_keeps_teamwork() {
    for teamwork in [true, false] {
        let mut g = game2();
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Indomitable Ancients"); // 2/10
        let blast = hand(&mut g, 0, "Repulsor Blast");
        let twincast = hand(&mut g, 0, "Twincast");
        if teamwork {
            using_teamwork(&mut g, blast, &[bear]);
        } else {
            act(&mut g, Action::Cast(blast));
        }
        aim(&mut g, &[theirs]);
        act(&mut g, Action::Cast(twincast));
        aim(&mut g, &[blast]);
        run(&mut g, |g| {
            let keep = Action::Target(Target::Object(theirs));
            if offers(g, keep) {
                keep
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(life(&g), [40, if teamwork { 36 } else { 40 }]);
        assert_eq!(ob(&g, theirs).zone, Zone::Graveyard, "5 and 5");
    }
}

#[test]
fn a_countered_spell_leaves_the_creatures_tapped() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Ordinary Bear");
    let blast = hand(&mut g, 0, "Repulsor Blast");
    let no = hand(&mut g, 1, "Counterspell");
    using_teamwork(&mut g, blast, &[bear]);
    aim(&mut g, &[theirs]);
    to_seat(&mut g, 1);
    act(&mut g, Action::Cast(no));
    aim(&mut g, &[blast]);
    settle(&mut g);
    assert_eq!(life(&g), [40, 40]);
    assert_eq!(ob(&g, blast).zone, Zone::Graveyard);
    assert_eq!(ob(&g, theirs).zone, Zone::Battlefield);
    assert!(tapped(&g, bear));
}

/// Teamwork isn't a kicker: "whenever you cast a kicked spell" doesn't see it.
#[test]
fn a_teamwork_spell_is_not_kicked() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Lullmage's Familiar");
    let tactics = hand(&mut g, 0, "Team Tactics");
    let whoosh = hand(&mut g, 0, "Whoosh!");
    using_teamwork(&mut g, tactics, &[bear]);
    aim(&mut g, &[bear]);
    settle(&mut g);
    assert_eq!(life(&g)[0], 40);
    act(&mut g, Action::CastKicked(whoosh));
    aim(&mut g, &[bear]);
    settle(&mut g);
    assert_eq!(life(&g)[0], 42);
}

// ---- the cards ----

#[test]
fn agent_maria_hill_triggers_only_for_teamwork() {
    let mut g = game2();
    let maria = put(&mut g, 0, "Agent Maria Hill");
    let theirs = put(&mut g, 1, "Agent Maria Hill");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let (a, b) = (hand(&mut g, 0, "Team Tactics"), hand(&mut g, 0, "Team Tactics"));
    let cards = g.players[0].hand.len();
    // Another creature pays: nothing.
    using_teamwork(&mut g, a, &[bear]);
    aim(&mut g, &[bear]);
    settle(&mut g);
    assert_eq!((g.players[0].hand.len(), ob(&g, maria).counters), (cards - 1, 0));
    // She pays: a counter and a card, before the spell resolves.
    using_teamwork(&mut g, b, &[maria]);
    aim(&mut g, &[maria]);
    assert_eq!(g.items.len(), 2);
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert_eq!((g.players[0].hand.len(), ob(&g, maria).counters), (cards - 1, 1));
    assert_eq!(ob(&g, b).zone, Zone::Stack);
    settle(&mut g);
    assert_eq!(ob(&g, theirs).counters, 0);
}

#[test]
fn agent_maria_hill_ignores_other_ways_to_tap() {
    let mut g = game2();
    let maria = put(&mut g, 0, "Agent Maria Hill");
    let cards = g.players[0].hand.len();
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(maria));
    act(&mut g, Action::FinishAttacks);
    assert!(tapped(&g, maria));
    assert!(g.items.is_empty() && g.triggered.is_empty());
    assert_eq!((g.players[0].hand.len(), ob(&g, maria).counters), (cards, 0));
}

#[test]
fn cruel_alliance_exiles_anything_with_teamwork() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Alpine Grizzly");
    let small = put(&mut g, 1, "Grizzly Bears");
    let big = put(&mut g, 1, "Gigantosaurus");
    let alliance = hand(&mut g, 0, "Cruel Alliance");
    let mut plain = g.clone();
    act(&mut plain, Action::Cast(alliance));
    assert!(!object_targets(&plain).contains(&big), "mana value 5");
    aim(&mut plain, &[small]);
    settle(&mut plain);
    assert_eq!(ob(&plain, small).zone, Zone::Exile);
    assert_eq!(life(&plain), [40, 40]);

    using_teamwork(&mut g, alliance, &[mine]);
    aim(&mut g, &[big]);
    settle(&mut g);
    assert_eq!(ob(&g, big).zone, Zone::Exile);
    assert_eq!(life(&g), [43, 40]);
}

/// With no small creature it can be cast only using teamwork.
#[test]
fn cruel_alliance_with_only_a_big_target() {
    let mut g = game2();
    let big = put(&mut g, 0, "Gigantosaurus");
    let alliance = hand(&mut g, 0, "Cruel Alliance");
    assert!(!offers(&g, Action::Cast(alliance)));
    // The same for an alternative cost; there, not tapping goes back to before the cast.
    let mut alt = g.clone();
    put(&mut alt, 0, "Fist of Suns");
    let cast = Action::CastAlternative(alliance);
    act(&mut alt, cast);
    act(&mut alt, Action::No);
    assert_eq!(alt.pending, Pending::Priority(0));
    assert_eq!(ob(&alt, alliance).zone, Zone::Hand);
    act(&mut alt, cast);
    tap_for_it(&mut alt, &[big]);
    aim(&mut alt, &[big]);
    settle(&mut alt);
    assert_eq!(ob(&alt, big).zone, Zone::Exile);
    using_teamwork(&mut g, alliance, &[big]);
    aim(&mut g, &[big]);
    settle(&mut g);
    assert_eq!(ob(&g, big).zone, Zone::Exile);
}

#[test]
fn earths_mightiest_heroes_puts_one_or_any_number() {
    for teamwork in [true, false] {
        let mut g = game2();
        let big = put(&mut g, 0, "Gigantosaurus");
        let spell = hand(&mut g, 0, "Earth's Mightiest Heroes");
        let ninth = seat_card(&mut g, 0, "Serra Angel", Zone::Library);
        let names = [
            "Grizzly Bears",
            "Forest",
            "Ordinary Bear",
            "Alpine Grizzly",
            "Forest",
            "Whoosh!",
            "Forest",
            "Memnite",
        ];
        let top: Vec<ObjId> = names.map(|n| seat_card(&mut g, 0, n, Zone::Library)).into();
        if teamwork {
            using_teamwork(&mut g, spell, &[big]);
        } else {
            act(&mut g, Action::Cast(spell));
        }
        let want = [top[0], top[2], top[7]];
        run(&mut g, |g| {
            let l = g.legal_actions();
            assert!(!l.contains(&Action::Pick(top[1])), "a land");
            assert!(!l.contains(&Action::Pick(ninth)));
            let next = want.iter().map(|&x| Action::Pick(x)).find(|a| l.contains(a));
            next.unwrap_or(if teamwork { Action::Yes } else { Action::No })
        });
        let kept: Vec<ObjId> = top
            .iter()
            .copied()
            .filter(|&x| ob(&g, x).zone == Zone::Battlefield)
            .collect();
        assert_eq!(kept, if teamwork { want.to_vec() } else { vec![top[0]] });
        for x in top {
            assert!(kept.contains(&x) || ob(&g, x).zone == Zone::Graveyard);
        }
        assert_eq!(g.players[0].library.last(), Some(&ninth));
    }
}

/// "Any number" may be none, and "you may" too.
#[test]
fn earths_mightiest_heroes_may_put_none() {
    for teamwork in [true, false] {
        let mut g = game2();
        let big = put(&mut g, 0, "Gigantosaurus");
        let spell = hand(&mut g, 0, "Earth's Mightiest Heroes");
        let bear = seat_card(&mut g, 0, "Grizzly Bears", Zone::Library);
        if teamwork {
            using_teamwork(&mut g, spell, &[big]);
        } else {
            act(&mut g, Action::Cast(spell));
        }
        run(&mut g, |_| if teamwork { Action::Yes } else { Action::No });
        assert_eq!(ob(&g, bear).zone, Zone::Graveyard);
        assert_eq!(g.players[0].graveyard.len(), 9, "all eight, and the spell");
    }
}

#[test]
fn atlantis_attacks_does_one_or_both_4_seats() {
    let mut g = multi(4);
    let helper = put(&mut g, 0, "Gigantosaurus");
    let ring = put(&mut g, 1, "Sol Ring");
    let bear = put(&mut g, 3, "Grizzly Bears");
    let attacks = hand(&mut g, 0, "Atlantis Attacks");
    let leviathans = |g: &Game| -> Vec<usize> { (0..4).map(|p| tokens(g, p, "Leviathan").len()).collect() };
    let zones = |g: &Game| [ring, bear].map(|x| ob(g, x).zone);
    let there = Zone::Battlefield;

    // The token alone, for any player.
    let mut one = g.clone();
    act(&mut one, Action::CastModal(attacks, 0));
    for p in 0..4 {
        assert!(offers(&one, Action::Target(Target::Player(p))));
    }
    act(&mut one, Action::Target(Target::Player(2)));
    settle(&mut one);
    assert_eq!(leviathans(&one), [0, 0, 1, 0]);
    let t = tokens(&one, 2, "Leviathan")[0];
    assert_eq!((one.power(t), one.toughness(t)), (6, 5));
    assert!(one.keywords(t).has(Keywords::HEXPROOF));
    assert_eq!(zones(&one), [there, there]);
    assert!(!tapped(&one, helper));

    // One or two nonland permanents, different ones.
    let mut back = g.clone();
    act(&mut back, Action::CastModal(attacks, 1));
    let mut all = object_targets(&back);
    all.sort();
    assert_eq!(all, [helper, ring, bear], "no lands");
    assert!(!offers(&back, Action::No), "at least one");
    aim(&mut back, &[ring]);
    assert!(!object_targets(&back).contains(&ring));
    let mut two = back.clone();
    act(&mut back, Action::No);
    settle(&mut back);
    assert_eq!(zones(&back), [Zone::Hand, there]);
    assert!(back.players[1].hand.contains(&ring));
    aim(&mut two, &[bear]);
    settle(&mut two);
    assert_eq!(zones(&two), [Zone::Hand, Zone::Hand]);
    assert!(two.players[3].hand.contains(&bear));
    assert_eq!(leviathans(&two), [0; 4]);

    // Both, with one permanent or two.
    using_teamwork(&mut g, attacks, &[helper]);
    act(&mut g, Action::Target(Target::Player(2)));
    assert!(!offers(&g, Action::No));
    aim(&mut g, &[ring]);
    let mut single = g.clone();
    act(&mut single, Action::No);
    settle(&mut single);
    assert_eq!(leviathans(&single), [0, 0, 1, 0]);
    assert_eq!(zones(&single), [Zone::Hand, there]);
    aim(&mut g, &[bear]);
    settle(&mut g);
    assert_eq!(leviathans(&g), [0, 0, 1, 0]);
    assert_eq!(zones(&g), [Zone::Hand, Zone::Hand]);
    assert!(tapped(&g, helper));
}

#[test]
fn go_nuts_does_one_or_both_4_seats() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let helper = put(&mut g, 0, "Alpine Grizzly");
    let theirs = put(&mut g, 2, "Elvish Warrior"); // 2/3
    let nuts = hand(&mut g, 0, "Go Nuts!");
    // One: the fight alone.
    let mut one = g.clone();
    act(&mut one, Action::CastModal(nuts, 1));
    assert_eq!(object_targets(&one).len(), 2, "a creature you control");
    aim(&mut one, &[mine]);
    assert_eq!(object_targets(&one), vec![theirs]);
    aim(&mut one, &[theirs]);
    settle(&mut one);
    assert_eq!(ob(&one, theirs).zone, Zone::Battlefield, "2 damage of 3");
    assert_eq!(ob(&one, mine).zone, Zone::Graveyard);
    assert!(!tapped(&one, helper));
    // Both, in order: the counter first, on the same creature.
    using_teamwork(&mut g, nuts, &[helper]);
    aim(&mut g, &[mine, mine, theirs]);
    settle(&mut g);
    assert_eq!(ob(&g, theirs).zone, Zone::Graveyard);
    assert_eq!((ob(&g, mine).zone, g.power(mine)), (Zone::Battlefield, 3));
}

/// Both modes need their targets, so without an artifact only the other mode is there.
#[test]
fn hulk_smash_does_one_or_both() {
    let mut g = game2();
    let hulk = put(&mut g, 0, "Alpine Grizzly");
    let helper = put(&mut g, 0, "Ordinary Bear");
    let theirs = put(&mut g, 1, "Ordinary Bear"); // 4/5
    let memnite = put(&mut g, 1, "Memnite");
    let smash = hand(&mut g, 0, "HULK SMASH!");
    assert!(offers(&g, Action::CastModal(smash, 1)));
    assert!(!offers(&g, Action::CastModal(smash, 0)), "an artifact creature");
    assert!(!offers(&g, Action::CastKicked(smash)));
    let ring = put(&mut g, 1, "Sol Ring");
    let mut one = g.clone();
    act(&mut one, Action::CastModal(smash, 0));
    assert_eq!(object_targets(&one), vec![ring]);
    aim(&mut one, &[ring]);
    settle(&mut one);
    assert_eq!(ob(&one, ring).zone, Zone::Graveyard);

    using_teamwork(&mut g, smash, &[helper]);
    aim(&mut g, &[ring, hulk, memnite]);
    settle(&mut g);
    assert_eq!(ob(&g, ring).zone, Zone::Graveyard);
    assert_eq!(ob(&g, memnite).zone, Zone::Graveyard);
    assert_eq!(ob(&g, hulk).zone, Zone::Battlefield, "it isn't a fight");
    assert_eq!(ob(&g, theirs).zone, Zone::Battlefield);
}

#[test]
fn helicarrier_strike_deals_two_or_four() {
    for teamwork in [true, false] {
        let mut g = game2();
        let attacker = put(&mut g, 0, "Ancient Crab"); // 1/5
        let helper = put(&mut g, 0, "Grizzly Bears");
        let blocker = put(&mut g, 1, "Wall of Omens"); // 0/4
        let strike = hand(&mut g, 0, "Helicarrier Strike");
        assert!(!offers(&g, Action::Cast(strike)), "no combat");
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
        act(&mut g, Action::Attack(attacker));
        act(&mut g, Action::FinishAttacks);
        while !matches!(g.pending, Pending::DeclareBlockers(_)) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::Block { blocker, attacker });
        act(&mut g, Action::FinishBlocks);
        if teamwork {
            using_teamwork(&mut g, strike, &[helper]);
        } else {
            act(&mut g, Action::Cast(strike));
        }
        let mut both = object_targets(&g);
        both.sort();
        assert_eq!(both, vec![attacker, blocker]);
        aim(&mut g, &[blocker]);
        settle(&mut g);
        let dead = ob(&g, blocker).zone == Zone::Graveyard;
        assert_eq!(dead, teamwork);
    }
}

#[test]
fn murdocks_crusade_exiles_one_or_both() {
    let mut g = game2();
    let helper = put(&mut g, 0, "Alpine Grizzly"); // 4/2
    let tough = put(&mut g, 1, "Kraken Hatchling"); // 0/4
    let strong = put(&mut g, 1, "Kalakscion, Hunger Tyrant"); // 7/2
    let cheap = put(&mut g, 1, "Propaganda"); // mana value 3
    let crusade = hand(&mut g, 0, "Murdock's Crusade");
    assert!(!offers(&g, Action::CastModal(crusade, 1)), "mana value 3");
    assert!(!offers(&g, Action::CastKicked(crusade)));
    let omni = put(&mut g, 1, "Omniscience");
    let mut one = g.clone();
    act(&mut one, Action::CastModal(crusade, 1));
    assert_eq!(object_targets(&one), vec![omni]);
    aim(&mut one, &[omni]);
    settle(&mut one);
    assert_eq!(ob(&one, omni).zone, Zone::Exile);
    assert_eq!(ob(&one, tough).zone, Zone::Battlefield);

    using_teamwork(&mut g, crusade, &[helper]);
    assert_eq!(object_targets(&g), vec![tough], "toughness, not power");
    aim(&mut g, &[tough, omni]);
    settle(&mut g);
    assert_eq!(
        (ob(&g, tough).zone, ob(&g, omni).zone),
        (Zone::Exile, Zone::Exile)
    );
    assert_eq!(ob(&g, strong).zone, Zone::Battlefield);
    assert_eq!(ob(&g, cheap).zone, Zone::Battlefield);
}

#[test]
fn repulsor_blast_hits_the_right_controller_4_seats() {
    for teamwork in [true, false] {
        let mut g = multi(4);
        let helper = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 2, "Ordinary Bear"); // 4/5
        let blast = hand(&mut g, 0, "Repulsor Blast");
        if teamwork {
            using_teamwork(&mut g, blast, &[helper]);
        } else {
            act(&mut g, Action::Cast(blast));
        }
        aim(&mut g, &[theirs]);
        settle(&mut g);
        assert_eq!(ob(&g, theirs).zone, Zone::Graveyard);
        assert_eq!(life(&g), [40, 40, if teamwork { 38 } else { 40 }, 40]);
    }
}

#[test]
fn team_tactics_lasts_until_end_of_turn() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Grizzly Bears");
    let tactics = hand(&mut g, 0, "Team Tactics");
    let mut plain = g.clone();
    act(&mut plain, Action::Cast(tactics));
    aim(&mut plain, &[bear]);
    settle(&mut plain);
    let k = plain.keywords(bear);
    assert!(k.has(Keywords::DOUBLE_STRIKE) && !k.has(Keywords::TRAMPLE));

    using_teamwork(&mut g, tactics, &[other]);
    aim(&mut g, &[bear]);
    settle(&mut g);
    let k = g.keywords(bear);
    assert!(k.has(Keywords::DOUBLE_STRIKE) && k.has(Keywords::TRAMPLE));
    turn_of(&mut g, 4, 1);
    let k = g.keywords(bear);
    assert!(!k.has(Keywords::DOUBLE_STRIKE) && !k.has(Keywords::TRAMPLE));
}

#[test]
fn too_evil_to_stay_dead_returns_a_card() {
    let mut g = game2();
    let helper = put(&mut g, 0, "Alpine Grizzly");
    let small = graveyard(&mut g, 0, "Ordinary Bear"); // mana value 4
    let big = graveyard(&mut g, 0, "Gigantosaurus"); // mana value 5
    graveyard(&mut g, 0, "Sol Ring");
    graveyard(&mut g, 1, "Grizzly Bears");
    let evil = hand(&mut g, 0, "Too Evil to Stay Dead");
    let mut plain = g.clone();
    act(&mut plain, Action::Cast(evil));
    assert_eq!(object_targets(&plain), vec![small]);
    aim(&mut plain, &[small]);
    settle(&mut plain);
    assert_eq!(ob(&plain, small).zone, Zone::Battlefield);

    using_teamwork(&mut g, evil, &[helper]);
    assert_eq!(object_targets(&g).len(), 2);
    aim(&mut g, &[big]);
    settle(&mut g);
    assert_eq!((ob(&g, big).zone, ob(&g, big).controller), (Zone::Battlefield, 0));
    assert!(!tapped(&g, big));
    assert_eq!(ob(&g, small).zone, Zone::Graveyard);
}

/// Seat 2 answers seat 0's spell: seat 0 is the one who pays {2}, or {4} with teamwork.
#[test]
fn we_say_thee_nay_taxes_the_spells_controller_4_seats() {
    for (teamwork, pays) in [(true, true), (true, false), (false, true), (false, false)] {
        let mut g = multi(4);
        let helper = put(&mut g, 2, "Grizzly Bears");
        let bear = hand(&mut g, 0, "Runeclaw Bear");
        let nay = hand(&mut g, 2, "We Say Thee Nay!");
        act(&mut g, Action::Cast(bear));
        to_seat(&mut g, 2);
        if teamwork {
            using_teamwork(&mut g, nay, &[helper]);
        } else {
            act(&mut g, Action::Cast(nay));
        }
        aim(&mut g, &[bear]);
        while !matches!(g.pending, Pending::Decide(_)) {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(g.pending, Pending::Decide(0));
        let Some(Decision::PayOrCountered { cost, .. }) = &g.decision else {
            panic!("{:?}", g.decision)
        };
        assert_eq!(cost.generic, if teamwork { 4 } else { 2 });
        act(&mut g, if pays { Action::Yes } else { Action::No });
        settle(&mut g);
        let zone = if pays { Zone::Battlefield } else { Zone::Graveyard };
        assert_eq!(ob(&g, bear).zone, zone);
    }
}

#[test]
fn widows_bite_may_name_one_creature_twice() {
    let mut g = game2();
    let helper = put(&mut g, 0, "Alpine Grizzly");
    let crab = put(&mut g, 0, "Ancient Crab"); // 1/5
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let bite = hand(&mut g, 0, "Widow's Bite");
    let mut one = g.clone();
    act(&mut one, Action::CastModal(bite, 0));
    aim(&mut one, &[crab]);
    settle(&mut one);
    assert!(one.keywords(crab).has(Keywords::DEATHTOUCH));
    assert_eq!(one.toughness(crab), 5);
    let mut two = g.clone();
    act(&mut two, Action::CastModal(bite, 1));
    aim(&mut two, &[theirs]);
    settle(&mut two);
    assert_eq!(ob(&two, theirs).zone, Zone::Graveyard);

    using_teamwork(&mut g, bite, &[helper]);
    let mut same = g.clone();
    aim(&mut same, &[crab, crab]);
    settle(&mut same);
    assert!(same.keywords(crab).has(Keywords::DEATHTOUCH));
    assert_eq!((same.power(crab), same.toughness(crab)), (-1, 3));
    turn_of(&mut same, 4, 1);
    assert_eq!(same.toughness(crab), 5);
    assert!(!same.keywords(crab).has(Keywords::DEATHTOUCH));

    aim(&mut g, &[crab, theirs]);
    settle(&mut g);
    assert!(g.keywords(crab).has(Keywords::DEATHTOUCH));
    assert_eq!(ob(&g, theirs).zone, Zone::Graveyard);
}

/// If one of the two targets is gone, the other half still happens (CR 608.2b).
#[test]
fn both_modes_do_what_they_can() {
    let mut g = game2();
    let helper = put(&mut g, 0, "Alpine Grizzly");
    let crab = put(&mut g, 0, "Ancient Crab");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let bite = hand(&mut g, 0, "Widow's Bite");
    let whoosh = hand(&mut g, 1, "Whoosh!");
    using_teamwork(&mut g, bite, &[helper]);
    aim(&mut g, &[crab, theirs]);
    to_seat(&mut g, 1);
    act(&mut g, Action::Cast(whoosh));
    aim(&mut g, &[crab]);
    settle(&mut g);
    assert_eq!(ob(&g, crab).zone, Zone::Hand);
    assert_eq!(ob(&g, theirs).zone, Zone::Graveyard);
}

/// A copy of a "choose both" spell does both too.
#[test]
fn a_copy_of_both_modes_does_both() {
    let mut g = game2();
    let helper = put(&mut g, 0, "Alpine Grizzly");
    let crab = put(&mut g, 0, "Ancient Crab"); // 1/5
    let theirs = put(&mut g, 1, "Indomitable Ancients"); // 2/10
    let bite = hand(&mut g, 0, "Widow's Bite");
    let twincast = hand(&mut g, 0, "Twincast");
    using_teamwork(&mut g, bite, &[helper]);
    aim(&mut g, &[crab, theirs]);
    act(&mut g, Action::Cast(twincast));
    aim(&mut g, &[bite]);
    // The copy, aimed at the other creature each time.
    let mut aims = vec![crab, theirs];
    run(&mut g, |g| match aims.pop() {
        Some(x) if offers(g, Action::Target(Target::Object(x))) => Action::Target(Target::Object(x)),
        _ => no_or_first(g),
    });
    assert!(g.keywords(crab).has(Keywords::DEATHTOUCH));
    let shrunk = (10 - g.toughness(theirs)) + (5 - g.toughness(crab));
    assert_eq!(shrunk, 4, "-2/-2 twice");
    assert!(!tapped(&g, crab));
}
