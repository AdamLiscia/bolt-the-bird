//! Cards push 5, lane HA: park harvest (src/scripts/w5_ha.rs). Helpers from handoff/push4/test_helpers.rs.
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

fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn tap(g: &mut Game, id: ObjId) {
    g.objects[id.0 as usize].tapped = true;
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

/// Passes to the declare attackers decision (the first legal answer to anything else).
fn to_attacks(g: &mut Game) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// Declares the attacks (creature, seat) and resolves what triggers, answering with `f`.
fn attack_with(g: &mut Game, who: &[(ObjId, usize)], f: impl FnMut(&Game) -> Action) {
    to_attacks(g);
    for &(c, q) in who {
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

fn attack(g: &mut Game, who: &[(ObjId, usize)]) {
    attack_with(g, who, first);
}

/// Passes until blockers are asked for; the blocks offered then.
fn blocks_offered(g: &mut Game) -> Vec<(ObjId, ObjId)> {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        act(g, Action::PassPriority);
    }
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Block { blocker, attacker } => Some((blocker, attacker)),
            _ => None,
        })
        .collect()
}

/// Moves `p`'s hand to their library.
fn empty_hand(g: &mut Game, p: usize) {
    for c in std::mem::take(&mut g.players[p].hand) {
        g.objects[c.0 as usize].zone = Zone::Library;
        g.players[p].library.insert(0, c);
    }
}

/// Starts `start`, aims it at seat `victim` (choosing mode `mode` if asked) and resolves it, picking
/// `take` when the caster chooses from the hand; the picks offered.
fn hand_pick(g: &mut Game, start: Action, mode: u8, victim: usize, take: ObjId) -> Option<Vec<Action>> {
    act(g, start);
    let mut offered = None;
    run(g, |g: &Game| {
        let l = g.legal_actions();
        let target = Action::Target(Target::Player(victim));
        if l.contains(&Action::Mode(mode)) {
            return Action::Mode(mode);
        }
        if l.contains(&target) {
            return target;
        }
        if matches!(g.decision, Some(Decision::PickDiscard { .. })) {
            assert_eq!(g.pending, Pending::Decide(0), "the caster chooses");
            offered = Some(l.clone());
            if l.contains(&Action::Pick(take)) {
                return Action::Pick(take);
            }
        }
        l[0]
    });
    offered
}

/// Seat 2's hand: [Plains, Opt, Grizzly Bears, Sol Ring, Pacifism].
fn victim_hand(g: &mut Game) -> [ObjId; 5] {
    empty_hand(g, 2);
    ["Plains", "Opt", "Grizzly Bears", "Sol Ring", "Pacifism"].map(|n| hand(g, 2, n))
}

fn offered_of(offered: &[Action], cards: [ObjId; 5]) -> [bool; 5] {
    cards.map(|c| offered.contains(&Action::Pick(c)))
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn has(g: &Game, x: ObjId, k: Keywords) -> bool {
    g.keywords(x).has(k)
}

fn cast_card(g: &mut Game, name: &str) {
    let c = hand(g, 0, name);
    cast_with(g, c, first);
}

/// Seat 0 draws two (Divination).
fn draw_two(g: &mut Game) {
    cast_card(g, "Divination");
}

fn equip_to(g: &mut Game, eq: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[eq.0 as usize].attached_to = Some((to, zcc));
}

// ---- tests ----

#[test]
fn jiang_yanggu_makes_mowu_and_untaps_your_tokens_at_your_end_step() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Jiang Yanggu, Never Alone");
    cast_with(&mut g, c, first);
    let mowu = tokens(&g, 0, "Mowu");
    assert_eq!(mowu.len(), 1);
    let m = mowu[0];
    assert_eq!(pt(&g, m), (3, 3));
    assert!(g.def_of(m).colors[4] && g.def_of(m).types.legendary);
    let bears = put(&mut g, 0, "Grizzly Bears");
    tap(&mut g, m);
    tap(&mut g, bears);
    turn_of(&mut g, 4, 1);
    assert!(!g.obj(m).tapped, "the token untapped at your end step");
    assert!(g.obj(bears).tapped, "a nontoken creature didn't");
}

#[test]
fn solve_for_disappointment_takes_a_nonland_permanent_card_and_empowers_jace() {
    let mut g = multi(4);
    let cards = victim_hand(&mut g);
    let c = hand(&mut g, 0, "Solve for Disappointment");
    let offered = hand_pick(&mut g, Action::Cast(c), 0, 2, cards[3]).expect("a pick");
    assert_eq!(offered_of(&offered, cards), [false, false, true, true, true]);
    assert_eq!(zone(&g, cards[3]), Zone::Graveyard);
    assert_eq!(g.players[2].hand.len(), 4);
    assert_eq!(g.players[1].hand.len(), 7, "the adjacent seat is untouched");
    let jace = tokens(&g, 0, "Jace");
    assert_eq!(jace.len(), 1);
    assert_eq!(g.obj(jace[0]).loyalty, 1);
}

#[test]
fn spy_kit_pumps_and_untaps_a_lone_attacker() {
    for alone in [true, false] {
        let mut g = game2();
        let bear = put(&mut g, 0, "Grizzly Bears");
        let other = put(&mut g, 0, "Memnite");
        let kit = put(&mut g, 0, "S.H.I.E.L.D. Spy Kit");
        equip_to(&mut g, kit, bear);
        assert_eq!(pt(&g, bear), (3, 3));
        let who: Vec<(ObjId, usize)> = if alone {
            vec![(bear, 1)]
        } else {
            vec![(bear, 1), (other, 1)]
        };
        attack(&mut g, &who);
        assert_eq!(g.obj(bear).tapped, !alone, "alone {alone}");
    }
}

#[test]
fn spy_kit_equips_for_one() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let kit = put(&mut g, 0, "S.H.I.E.L.D. Spy Kit");
    act(&mut g, Action::Activate(kit, 0));
    run(&mut g, pick(vec![obj(bear)]));
    assert_eq!(pt(&g, bear), (3, 3));
}

#[test]
fn april_o_neil_cant_be_blocked_by_power_3_or_greater() {
    let mut g = game2();
    let c = hand(&mut g, 0, "April O'Neil, Kunoichi Trainee");
    cast_with(&mut g, c, first);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    let april = put(&mut g, 0, "April O'Neil, Kunoichi Trainee");
    let small = put(&mut g, 1, "Grizzly Bears");
    let big = put(&mut g, 1, "Serra Angel");
    attack(&mut g, &[(april, 1)]);
    let offered = blocks_offered(&mut g);
    assert!(offered.contains(&(small, april)));
    assert!(!offered.contains(&(big, april)), "power 4");
}

#[test]
fn skystinger_gets_plus_five_blocking_a_flier() {
    for flier in [true, false] {
        let mut g = game2();
        let sky = put(&mut g, 0, "Skystinger");
        let attacker = put(&mut g, 1, if flier { "Serra Angel" } else { "Grizzly Bears" });
        turn_of(&mut g, 4, 1);
        attack(&mut g, &[(attacker, 0)]);
        assert!(blocks_offered(&mut g).contains(&(sky, attacker)));
        act(
            &mut g,
            Action::Block {
                blocker: sky,
                attacker,
            },
        );
        act(&mut g, Action::FinishBlocks);
        run(&mut g, first);
        assert_eq!(g.power(sky), if flier { 8 } else { 3 }, "flier {flier}");
    }
}

#[test]
fn poison_the_waters_shrinks_every_creature() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Serra Angel");
    let elf = put(&mut g, 1, "Llanowar Elves");
    let c = hand(&mut g, 0, "Poison the Waters");
    act(&mut g, Action::CastModal(c, 0));
    settle(&mut g);
    assert_eq!([pt(&g, mine), pt(&g, theirs)], [(1, 1), (3, 3)]);
    assert_eq!(zone(&g, elf), Zone::Graveyard);
}

#[test]
fn poison_the_waters_takes_an_artifact_or_creature_card_from_a_far_seat() {
    let mut g = multi(4);
    let cards = victim_hand(&mut g);
    let c = hand(&mut g, 0, "Poison the Waters");
    let offered = hand_pick(&mut g, Action::CastModal(c, 1), 1, 2, cards[2]).expect("a pick");
    assert_eq!(offered_of(&offered, cards), [false, false, true, true, false]);
    assert_eq!(zone(&g, cards[2]), Zone::Graveyard);
    assert_eq!(g.players[1].hand.len(), 7, "the adjacent seat is untouched");
}

#[test]
fn thornfist_striker_pumps_your_creatures_the_turn_you_gain_life() {
    let mut g = game2();
    let striker = put(&mut g, 0, "Thornfist Striker");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert_eq!(pt(&g, bears), (2, 2));
    assert!(!has(&g, bears, Keywords::TRAMPLE));
    cast_card(&mut g, "Revitalize");
    assert_eq!([pt(&g, bears), pt(&g, striker)], [(3, 2), (4, 3)]);
    assert!(has(&g, bears, Keywords::TRAMPLE) && has(&g, striker, Keywords::TRAMPLE));
    assert_eq!(pt(&g, theirs), (2, 2), "yours only");
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, bears), (2, 2), "a new turn");
}

#[test]
fn tenured_concocter_infusion_and_may_draw_when_an_opponent_targets_it() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tenured Concocter");
    assert_eq!(g.power(t), 4);
    cast_card(&mut g, "Revitalize");
    assert_eq!(g.power(t), 6);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.power(t), 4);
    let before = g.players[0].hand.len();
    let shock = hand(&mut g, 1, "Shock");
    act(&mut g, Action::Cast(shock));
    let mut asked = false;
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(obj(t))) {
            Action::Target(obj(t))
        } else if l.contains(&Action::Yes) {
            asked = true;
            Action::Yes
        } else {
            l[0]
        }
    });
    assert!(asked, "the draw is a may");
    assert_eq!(g.players[0].hand.len(), before + 1);
}

#[test]
fn ulna_alley_shopkeep_gets_plus_two_the_turn_you_gain_life() {
    let mut g = game2();
    let u = put(&mut g, 0, "Ulna Alley Shopkeep");
    assert_eq!(pt(&g, u), (2, 3));
    cast_card(&mut g, "Revitalize");
    assert_eq!(pt(&g, u), (4, 3));
}

#[test]
fn messenger_hawk_makes_a_clue_and_grows_after_two_draws() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Messenger Hawk");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
    assert_eq!(g.power(c), 1);
    draw_two(&mut g);
    assert_eq!(g.power(c), 3);
}

#[test]
fn foggy_swamp_hunters_has_lifelink_and_menace_after_two_draws() {
    let mut g = game2();
    let f = put(&mut g, 0, "Foggy Swamp Hunters");
    let both = Keywords::LIFELINK.with(Keywords::MENACE);
    assert!(!has(&g, f, Keywords::LIFELINK) && !has(&g, f, Keywords::MENACE));
    draw_two(&mut g);
    assert!(has(&g, f, both));
}

#[test]
fn june_is_unblockable_after_two_draws_and_sacrifices_for_a_clue_on_your_turn() {
    let mut g = game2();
    let june = put(&mut g, 0, "June, Bounty Hunter");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert!(!has(&g, june, Keywords::UNBLOCKABLE));
    draw_two(&mut g);
    assert!(has(&g, june, Keywords::UNBLOCKABLE));
    act(&mut g, Action::ActivateWith(june, 0, bears));
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(zone(&g, june), Zone::Battlefield, "another creature");
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
    // Not during an opponent's turn.
    put(&mut g, 0, "Memnite");
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    let mine = |a: &Action| matches!(a, Action::Activate(x, _) | Action::ActivateWith(x, _, _) if *x == june);
    assert!(!g.legal_actions().iter().any(mine));
}

#[test]
fn lake_town_toymaker_pumps_another_creature_after_two_draws() {
    for drew in [false, true] {
        let mut g = game2();
        let toy = put(&mut g, 0, "Lake-town Toymaker");
        let bears = put(&mut g, 0, "Grizzly Bears");
        if drew {
            draw_two(&mut g);
        }
        to_attacks(&mut g);
        assert_eq!(g.power(toy), 3, "another creature");
        assert_eq!(g.power(bears), if drew { 5 } else { 2 }, "drew {drew}");
        assert_eq!(has(&g, bears, Keywords::FIRST_STRIKE), drew);
    }
}

#[test]
fn first_time_flyer_grows_with_a_lesson_in_your_graveyard() {
    let mut g = game2();
    let f = put(&mut g, 0, "First-Time Flyer");
    graveyard(&mut g, 1, "Accumulate Wisdom");
    graveyard(&mut g, 0, "Opt");
    assert_eq!(pt(&g, f), (1, 2), "an opponent's Lesson and your non-Lesson");
    graveyard(&mut g, 0, "Accumulate Wisdom");
    assert_eq!(pt(&g, f), (2, 3));
}

#[test]
fn walltop_sentries_gains_two_on_death_with_a_lesson() {
    for lesson in [false, true] {
        let mut g = game2();
        let w = put(&mut g, 0, "Walltop Sentries");
        if lesson {
            graveyard(&mut g, 0, "Environmental Sciences");
        }
        let m = hand(&mut g, 0, "Murder");
        cast_with(&mut g, m, pick(vec![obj(w)]));
        assert_eq!(zone(&g, w), Zone::Graveyard);
        assert_eq!(g.players[0].life, if lesson { 42 } else { 40 }, "lesson {lesson}");
    }
}

#[test]
fn dragonfly_swarm_counts_noncreature_nonland_cards_and_draws_with_a_lesson() {
    for lesson in [false, true] {
        let mut g = game2();
        let d = put(&mut g, 0, "Dragonfly Swarm");
        for n in ["Opt", "Pacifism", "Grizzly Bears", "Plains"] {
            graveyard(&mut g, 0, n);
        }
        graveyard(&mut g, 1, "Shock");
        assert_eq!(pt(&g, d), (2, 3));
        assert!(has(&g, d, Keywords::FLYING));
        if lesson {
            graveyard(&mut g, 0, "Accumulate Wisdom");
            assert_eq!(g.power(d), 3);
        }
        let library = g.players[0].library.len();
        let m = hand(&mut g, 0, "Murder");
        cast_with(&mut g, m, pick(vec![obj(d)]));
        assert_eq!(zone(&g, d), Zone::Graveyard);
        let drew = library - g.players[0].library.len();
        assert_eq!(drew, usize::from(lesson), "lesson {lesson}");
    }
}

#[test]
fn illvoi_infiltrator_is_unblockable_after_two_spells_and_draws_on_hitting_a_far_seat() {
    let mut g = multi(4);
    let i = put(&mut g, 0, "Illvoi Infiltrator");
    put(&mut g, 2, "Grizzly Bears");
    cast_card(&mut g, "Opt");
    assert!(!has(&g, i, Keywords::UNBLOCKABLE), "one spell");
    cast_card(&mut g, "Opt");
    assert!(has(&g, i, Keywords::UNBLOCKABLE));
    let library = g.players[0].library.len();
    attack(&mut g, &[(i, 2)]);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
    assert_eq!(library - g.players[0].library.len(), 1);
}

#[test]
fn brightspear_zealot_gets_plus_two_after_two_spells() {
    let mut g = game2();
    let z = put(&mut g, 0, "Brightspear Zealot");
    cast_card(&mut g, "Opt");
    assert_eq!(pt(&g, z), (2, 4));
    cast_card(&mut g, "Opt");
    assert_eq!(pt(&g, z), (4, 4));
}

#[test]
fn ghitu_lavarunner_with_two_instants_or_sorceries_in_your_graveyard() {
    let mut g = game2();
    let r = put(&mut g, 0, "Ghitu Lavarunner");
    graveyard(&mut g, 0, "Opt");
    graveyard(&mut g, 0, "Grizzly Bears");
    assert_eq!(g.power(r), 1);
    assert!(!has(&g, r, Keywords::HASTE));
    graveyard(&mut g, 0, "Divination");
    assert_eq!(g.power(r), 2);
    assert!(has(&g, r, Keywords::HASTE));
}

#[test]
fn emeritus_of_woe_enters_prepared_and_reprepares_after_two_deaths() {
    for deaths in [1, 2] {
        let mut g = game2();
        let e = hand(&mut g, 0, "Emeritus of Woe // Demonic Tutor");
        cast_with(&mut g, e, first);
        assert!(g.is_prepared(e), "enters prepared");
        let hand_before = g.players[0].hand.len();
        act(&mut g, Action::CastOmen(e));
        settle(&mut g);
        assert!(!g.is_prepared(e));
        assert_eq!(g.players[0].hand.len(), hand_before + 1, "Demonic Tutor");
        for _ in 0..deaths {
            let bears = put(&mut g, 1, "Grizzly Bears");
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            cast_with(&mut g, bolt, pick(vec![obj(bears)]));
        }
        turn_of(&mut g, 4, 1);
        assert_eq!(g.is_prepared(e), deaths == 2, "{deaths} deaths");
    }
}

#[test]
fn bloodline_recollector_prepares_at_any_end_step_and_craving_hits_a_far_seat() {
    let mut g = multi(4);
    let b = put(&mut g, 0, "Bloodline Recollector // Ancestral Craving");
    assert!(!g.is_prepared(b));
    turn_of(&mut g, 4, 1);
    for _ in 0..3 {
        let bears = put(&mut g, 3, "Grizzly Bears");
        let bolt = hand(&mut g, 1, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![obj(bears)]));
    }
    assert!(!g.is_prepared(b));
    turn_of(&mut g, 5, 2);
    assert!(g.is_prepared(b), "seat 1's end step");
    turn_of(&mut g, 7, 0);
    let library = g.players[2].library.len();
    act(&mut g, Action::CastOmen(b));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
    assert_eq!(library - g.players[2].library.len(), 3);
    assert!(!g.is_prepared(b));
}

#[test]
fn bloodline_recollector_two_deaths_are_not_enough() {
    let mut g = game2();
    let b = put(&mut g, 0, "Bloodline Recollector // Ancestral Craving");
    for _ in 0..2 {
        let bears = put(&mut g, 1, "Grizzly Bears");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![obj(bears)]));
    }
    turn_of(&mut g, 4, 1);
    assert!(!g.is_prepared(b));
}

#[test]
fn killmonger_may_sacrifice_to_destroy_a_far_opponents_nonland_permanent() {
    let mut g = multi(4);
    let fodder = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 2, "Sol Ring");
    let near = put(&mut g, 1, "Sol Ring");
    let k = hand(&mut g, 0, "Killmonger, Scourge of Wakanda");
    act(&mut g, Action::Cast(k));
    let mut asked = false;
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(obj(ring))) {
            Action::Target(obj(ring))
        } else if l.contains(&Action::Pick(fodder)) {
            Action::Pick(fodder)
        } else if l.contains(&Action::Yes) {
            asked = true;
            Action::Yes
        } else {
            l[0]
        }
    });
    let _ = asked; // declining: killmonger_declining_destroys_nothing
    assert_eq!(zone(&g, fodder), Zone::Graveyard);
    assert_eq!(
        [zone(&g, ring), zone(&g, near)],
        [Zone::Graveyard, Zone::Battlefield]
    );
    assert_eq!(zone(&g, k), Zone::Battlefield);
    // One creature card in your graveyard: no bonus; two: +2/+1.
    assert_eq!(pt(&g, k), (3, 3));
    graveyard(&mut g, 2, "Serra Angel");
    assert_eq!(pt(&g, k), (3, 3), "an opponent's graveyard");
    graveyard(&mut g, 0, "Serra Angel");
    assert_eq!(pt(&g, k), (5, 4));
}

#[test]
fn killmonger_declining_destroys_nothing() {
    let mut g = game2();
    let fodder = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 1, "Sol Ring");
    let k = hand(&mut g, 0, "Killmonger, Scourge of Wakanda");
    cast_with(&mut g, k, no_or_first);
    assert_eq!(
        [zone(&g, fodder), zone(&g, ring)],
        [Zone::Battlefield, Zone::Battlefield]
    );
}

#[test]
fn dawnstrike_vanguard_counters_the_others_with_two_tapped_creatures() {
    for tapped in [1, 2] {
        let mut g = game2();
        let v = put(&mut g, 0, "Dawnstrike Vanguard");
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Memnite");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        tap(&mut g, theirs);
        tap(&mut g, a);
        if tapped == 2 {
            tap(&mut g, b);
        }
        turn_of(&mut g, 4, 1);
        let got = usize::from(tapped == 2) as i32;
        assert_eq!(
            [g.obj(a).counters, g.obj(b).counters],
            [got, got],
            "{tapped} tapped"
        );
        assert_eq!(
            [g.obj(v).counters, g.obj(theirs).counters],
            [0, 0],
            "other than this; yours"
        );
    }
}

#[test]
fn sami_makes_a_tapped_robot_with_two_tapped_creatures() {
    for tapped in [1, 2] {
        let mut g = game2();
        put(&mut g, 0, "Sami, Ship's Engineer");
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Memnite");
        tap(&mut g, a);
        if tapped == 2 {
            tap(&mut g, b);
        }
        advance(&mut g, |g| g.step == Step::Cleanup);
        let robots = tokens(&g, 0, "Robot");
        assert_eq!(robots.len(), usize::from(tapped == 2), "{tapped} tapped");
        if let Some(&r) = robots.first() {
            assert!(g.obj(r).tapped && g.types_of(r).artifact);
            assert_eq!(pt(&g, r), (2, 2));
        }
    }
}

#[test]
fn emeritus_of_truce_gives_an_inkling_and_prepares_if_an_opponent_has_more_creatures() {
    // (seat the Inkling goes to, seat 2 had a creature already, prepared)
    for (to, had, want) in [(2, true, true), (2, false, false), (0, true, false)] {
        let mut g = multi(4);
        if had {
            put(&mut g, 2, "Grizzly Bears");
        }
        let e = hand(&mut g, 0, "Emeritus of Truce // Swords to Plowshares");
        cast_with(&mut g, e, pick(vec![Target::Player(to)]));
        let ink = tokens(&g, to, "Inkling");
        assert_eq!(ink.len(), 1);
        assert_eq!(pt(&g, ink[0]), (1, 1));
        assert!(has(&g, ink[0], Keywords::FLYING));
        let c = g.def_of(ink[0]).colors;
        assert!(c[0] && c[2] && !c[1] && !c[3] && !c[4], "white and black");
        assert_eq!(g.is_prepared(e), want, "to {to}, had {had}");
    }
}

#[test]
fn emeritus_of_truce_swords_copy_exiles_and_gains_its_controller_life() {
    let mut g = game2();
    put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 1, "Grizzly Bears");
    let e = hand(&mut g, 0, "Emeritus of Truce // Swords to Plowshares");
    cast_with(&mut g, e, pick(vec![Target::Player(1)]));
    assert!(g.is_prepared(e));
    let angel = put(&mut g, 1, "Serra Angel");
    act(&mut g, Action::CastOmen(e));
    run(&mut g, pick(vec![obj(angel)]));
    assert_eq!(zone(&g, angel), Zone::Exile);
    assert_eq!(life(&g), vec![40, 44]);
}

#[test]
fn edgar_grows_at_end_step_only_if_you_cast_no_spell() {
    for cast in [false, true] {
        let mut g = game2();
        let e = put(&mut g, 0, "Edgar, Moonlit Sovereign");
        if cast {
            cast_card(&mut g, "Opt");
        }
        turn_of(&mut g, 4, 1);
        assert_eq!(g.obj(e).counters, if cast { 0 } else { 2 }, "cast {cast}");
        // Seat 1 casts nothing, and Edgar's controller casts nothing on seat 1's turn: "your" end
        // step only.
        turn_of(&mut g, 5, 0);
        assert_eq!(
            g.obj(e).counters,
            if cast { 0 } else { 2 },
            "not at an opponent's end step"
        );
    }
}

#[test]
fn edgar_counters_each_of_your_creatures_with_a_counter() {
    let mut g = game2();
    let e = put(&mut g, 0, "Edgar, Moonlit Sovereign");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Memnite");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    g.objects[a.0 as usize].counters = 1;
    g.objects[theirs.0 as usize].counters = 1;
    act(&mut g, Action::Activate(e, 0));
    settle(&mut g);
    assert_eq!(
        [
            g.obj(a).counters,
            g.obj(b).counters,
            g.obj(e).counters,
            g.obj(theirs).counters
        ],
        [2, 0, 0, 1]
    );
}

#[test]
fn invasive_maneuvers_deals_five_with_a_spacecraft() {
    for craft in [false, true] {
        let mut g = game2();
        if craft {
            put(&mut g, 0, "Uthros Research Craft");
        }
        let target = put(&mut g, 1, "Serra Angel");
        let c = hand(&mut g, 0, "Invasive Maneuvers");
        cast_with(&mut g, c, pick(vec![obj(target)]));
        if craft {
            assert_eq!(zone(&g, target), Zone::Graveyard, "5 damage to a 4/4");
        } else {
            assert_eq!((zone(&g, target), g.obj(target).damage), (Zone::Battlefield, 3));
        }
    }
}

#[test]
// A copy of it (not cast) counts the original as another instant or sorcery: the run reads the
// stack item, and only a cast spell subtracts itself (w3c_a's OtherInstantsSorceriesCast). No
// copy-without-casting effect is handy for a test.
fn burrog_barrage_pumps_only_after_another_instant_or_sorcery() {
    for other in [false, true] {
        let mut g = game2();
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Serra Angel");
        if other {
            cast_card(&mut g, "Opt");
        }
        let c = hand(&mut g, 0, "Burrog Barrage");
        cast_with(&mut g, c, pick(vec![obj(mine), obj(theirs)]));
        assert_eq!(g.obj(theirs).damage, if other { 3 } else { 2 }, "other {other}");
    }
}

#[test]
fn flight_deck_coordinator_and_frontline_war_rager_with_two_tapped_creatures() {
    for tapped in [1, 2] {
        let mut g = game2();
        let f = put(&mut g, 0, "Flight-Deck Coordinator");
        let w = put(&mut g, 0, "Frontline War-Rager");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        tap(&mut g, theirs);
        tap(&mut g, f);
        if tapped == 2 {
            tap(&mut g, w);
        }
        turn_of(&mut g, 4, 1);
        let two = tapped == 2;
        assert_eq!(g.players[0].life, if two { 42 } else { 40 }, "{tapped} tapped");
        assert_eq!(g.obj(w).counters, i32::from(two));
    }
}

#[test]
fn emeritus_of_woe_ignores_an_opponents_end_step() {
    let mut g = game2();
    let e = hand(&mut g, 0, "Emeritus of Woe // Demonic Tutor");
    cast_with(&mut g, e, first);
    act(&mut g, Action::CastOmen(e));
    settle(&mut g);
    assert!(!g.is_prepared(e));
    turn_of(&mut g, 4, 1);
    for _ in 0..2 {
        let bears = put(&mut g, 0, "Grizzly Bears");
        let bolt = hand(&mut g, 1, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![obj(bears)]));
    }
    turn_of(&mut g, 5, 0);
    assert!(!g.is_prepared(e), "two deaths, but at seat 1's end step");
}

#[test]
fn dragonfly_swarm_power_is_defined_in_every_zone() {
    let mut g = game2();
    for n in ["Opt", "Pacifism", "Grizzly Bears"] {
        graveyard(&mut g, 0, n);
    }
    let h = hand(&mut g, 0, "Dragonfly Swarm");
    assert_eq!(pt(&g, h), (2, 3), "in hand");
    let gy = graveyard(&mut g, 0, "Dragonfly Swarm");
    assert_eq!(pt(&g, gy), (2, 3), "in the graveyard");
}

#[test]
fn every_lane_w5_ha_card_is_supported() {
    // Harvest round 2, still parked:
    // Doc Ock, Sinister Scientist: [needs:other] a static's base_pt applies whatever its condition (base 8/8 only while eight or more cards are in your graveyard).
    for &name in bolt_cards::scripts::W5_HA_SCRIPTED {
        supported(name);
    }
}
