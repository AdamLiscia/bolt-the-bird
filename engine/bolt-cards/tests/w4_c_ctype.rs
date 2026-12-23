//! Cards push 4 core, lane ctype: choose then act, votes, more triggers (bolt-core
//! game/w4c_ctype.rs). Scripts in src/scripts/w4_c_ctype.rs.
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

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

// Cards of this lane not scripted:
// Psychic Paper: [needs:other] a permanent's name changed by an effect (nothing reads a changed name), and its creature types replaced (lane type's piece, not on this branch)
// Oona, Queen of the Fae: [needs:token=1/1 blue and black Faerie Rogue with flying] the exile count by colour is small

/// One question: the seat asked, the decision's name and what it offered.
struct Ask {
    seat: usize,
    kind: String,
    legal: Vec<Action>,
}

fn kind_now(g: &Game) -> String {
    let s = format!("{:?}", g.decision.as_ref().expect("a decision"));
    s.split(|c: char| !c.is_alphanumeric())
        .next()
        .unwrap()
        .to_string()
}

/// Resolves everything, each seat's `answers` being used in order where legal (else the first legal
/// action). All of them must get used, targets too: the engine asks even for a lone legal target, so
/// an answer never asked for means it chose for a player. A target choice with more than one answer
/// ("none" of an "up to" included) must be listed. Stops at a free-cast window. Returns what was asked.
fn answer(g: &mut Game, answers: &[(usize, Action)]) -> Vec<Ask> {
    let mut left = answers.to_vec();
    let mut log = Vec::new();
    let mut guard = 0;
    loop {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let seat = match g.pending {
            Pending::ChooseTarget(p) | Pending::Decide(p) | Pending::Divide(p) => p,
            Pending::FreeCast(_) => break,
            _ if g.items.is_empty() && g.triggered.is_empty() => break,
            _ => {
                act(g, Action::PassPriority);
                continue;
            }
        };
        let legal = g.legal_actions();
        let i = left.iter().position(|(p, a)| *p == seat && legal.contains(a));
        assert!(
            i.is_some() || legal.len() == 1 || !matches!(g.pending, Pending::ChooseTarget(_)),
            "seat {seat} chooses a target the test doesn't name: {legal:?}"
        );
        let a = i.map_or(legal[0], |i| left.remove(i).1);
        if matches!(g.pending, Pending::Decide(_)) {
            let kind = kind_now(g);
            log.push(Ask { seat, kind, legal });
        }
        act(g, a);
    }
    assert!(left.is_empty(), "answers never asked for: {left:?}");
    log
}

fn seats_asked(log: &[Ask], kind: &str) -> Vec<usize> {
    log.iter().filter(|a| a.kind == kind).map(|a| a.seat).collect()
}

fn offered(log: &[Ask], seat: usize) -> Vec<ObjId> {
    let a = log.iter().find(|a| a.seat == seat).expect("asked");
    let ids = a.legal.iter().filter_map(|x| match x {
        Action::Pick(c) => Some(*c),
        _ => None,
    });
    ids.collect()
}

fn cast(g: &mut Game, name: &str, answers: &[(usize, Action)]) -> Vec<Ask> {
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    answer(g, answers)
}

fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn here(g: &Game, c: ObjId) -> bool {
    g.obj(c).zone == Zone::Battlefield
}

fn dead(g: &Game, c: ObjId) -> bool {
    g.obj(c).zone == Zone::Graveyard
}

fn at(p: usize) -> Action {
    Action::Target(Target::Player(p))
}

fn on_card(c: ObjId) -> Action {
    Action::Target(Target::Object(c))
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

/// Untaps what seat `p` controls (mana payments may have tapped any of it).
fn untap_all(g: &mut Game, p: usize) {
    let all: Vec<ObjId> = g.permanents(p).collect();
    for c in all {
        g.objects[c.0 as usize].tapped = false;
    }
}

/// Seat `q`'s upkeep, its triggers waiting.
fn upkeep(g: &mut Game, turn: u32, q: usize) {
    g.start_turn(turn, q);
    assert_eq!((g.active, g.step), (q, Step::Upkeep));
}

/// Plays on to the end step of `turn`, its triggers waiting (or to the stop there if none).
fn end_step(g: &mut Game, turn: u32) {
    advance(g, |g| g.turn == turn && g.step == Step::End);
}

/// The active player declares `c` attacking seat `q`, the attack triggers waiting.
fn attack(g: &mut Game, c: ObjId, q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    if g.multi_combat {
        act(g, Action::AttackPlayer(c, q));
    } else {
        act(g, Action::Attack(c));
    }
    act(g, Action::FinishAttacks);
}

use Action::{Mode, Pick, Yes};

/// Passes priority until a decision comes up.
fn until_asked(g: &mut Game) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::Decide(_)) {
        guard += 1;
        assert!(guard < 50, "nobody is asked: {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// The answer naming creature type `t`.
fn typed(g: &Game, t: &str) -> Action {
    let i = g.creature_type_options().iter().position(|x| x == t);
    Mode(i.unwrap_or_else(|| panic!("{t} isn't offered")) as u8)
}

fn has(g: &Game, c: ObjId, k: Keywords) -> bool {
    g.keywords(c).has(k)
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| !g.obj(x).tapped && g.def_of(x).types.land)
        .count()
}

/// Mana the player taps to cast `name` from hand (the spell is then left to resolve).
fn price(g: &mut Game, name: &str) -> usize {
    let before = untapped_lands(g, 0);
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    let paid = before - untapped_lands(g, 0);
    settle(g);
    paid
}

#[test]
fn every_lane_w4_c_ctype_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_CTYPE_SCRIPTED {
        supported(name);
    }
    assert_eq!(bolt_cards::scripts::W4_C_CTYPE_SCRIPTED.len(), 13);
}

// The hooks need `w4cct.on`, which only these cards' static abilities set.
#[test]
fn other_cards_never_switch_the_hooks_on() {
    let ours = [
        "Annie Joins Up",
        "Cloud Key",
        "Isshin, Two Heavens as One",
        "Petrified Hamlet",
        "Splinter, Radical Rat",
    ];
    for d in set("CMD").unwrap().defs.iter() {
        let on = d.lp_pb.w4c_ctype != bolt_core::W4cCtypeExt::default();
        assert_eq!(on, ours.contains(&d.name.as_str()), "{}", d.name);
    }
    let mut g = game2();
    let hero = put(&mut g, 0, "Hero of Bladehold");
    attack(&mut g, hero, 1);
    answer(&mut g, &[]);
    assert!(!g.w4cct.on);
    assert_eq!(tokens(&g, 0, "Soldier").len(), 2);
}

// ---- Isshin ----

#[test]
fn isshin_doubles_whenever_this_attacks_for_its_controller_only() {
    for (seat, soldiers) in [(0, 4), (1, 2)] {
        let mut g = game2();
        put(&mut g, seat, "Isshin, Two Heavens as One");
        let hero = put(&mut g, 0, "Hero of Bladehold");
        attack(&mut g, hero, 1);
        answer(&mut g, &[]);
        assert_eq!(tokens(&g, 0, "Soldier").len(), soldiers, "Isshin at seat {seat}");
    }
}

#[test]
fn isshin_doubles_whenever_you_attack_at_four_seats() {
    let mut g = multi(4);
    put(&mut g, 0, "Isshin, Two Heavens as One");
    let adeline = put(&mut g, 0, "Adeline, Resplendent Cathar");
    attack(&mut g, adeline, 2);
    answer(&mut g, &[]);
    // One Human for each of three opponents, twice.
    assert_eq!(tokens(&g, 0, "Human").len(), 6);
}

#[test]
fn isshin_and_windcrag_siege_add_up() {
    let mut g = game2();
    put(&mut g, 0, "Isshin, Two Heavens as One");
    let siege = put(&mut g, 0, "Windcrag Siege");
    g.objects[siege.0 as usize].chosen_mode = Some(0);
    let hero = put(&mut g, 0, "Hero of Bladehold");
    attack(&mut g, hero, 1);
    answer(&mut g, &[]);
    // CR 603.2d: once, and an additional time for each of the two.
    assert_eq!(tokens(&g, 0, "Soldier").len(), 6);
}

#[test]
fn isshin_counts_an_opponents_creature_attacking() {
    let mut g = game2();
    put(&mut g, 0, "Isshin, Two Heavens as One");
    put(&mut g, 0, "Najeela, the Blade-Blossom");
    let warrior = put(&mut g, 1, "Selfless Safewright");
    turn_of(&mut g, 4, 1);
    attack(&mut g, warrior, 0);
    answer(&mut g, &[(0, Yes), (0, Yes)]);
    assert_eq!(tokens(&g, 1, "Warrior").len(), 2);
}

/// Cards drawn when Ninja of the Deep Hours connects with `helper` out.
fn ninja_draws(helper: Option<&str>) -> usize {
    let mut g = game2();
    if let Some(h) = helper {
        put(&mut g, 0, h);
    }
    let ninja = put(&mut g, 0, "Ninja of the Deep Hours");
    attack(&mut g, ninja, 1);
    let before = hands(&g)[0];
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g)[1], 38);
    hands(&g)[0] - before
}

#[test]
fn damage_triggers_are_splinters_not_isshins_or_annies() {
    assert_eq!(ninja_draws(None), 1);
    assert_eq!(ninja_draws(Some("Isshin, Two Heavens as One")), 1);
    // Annie: Ninja of the Deep Hours isn't legendary.
    assert_eq!(ninja_draws(Some("Annie Joins Up")), 1);
    assert_eq!(ninja_draws(Some("Splinter, Radical Rat")), 2);
}

#[test]
fn splinter_makes_a_ninja_unblockable() {
    let mut g = game2();
    let splinter = put(&mut g, 0, "Splinter, Radical Rat");
    let ninja = put(&mut g, 0, "Ninja of the Deep Hours");
    let elf = put(&mut g, 0, "Elvish Mystic");
    act(&mut g, Action::Activate(splinter, 0));
    let mut on: Vec<ObjId> = object_targets(&g);
    on.sort();
    assert_eq!(on, [splinter, ninja]);
    answer(&mut g, &[(0, on_card(ninja))]);
    assert!(has(&g, ninja, Keywords::UNBLOCKABLE) && !has(&g, elf, Keywords::UNBLOCKABLE));
    turn_of(&mut g, 4, 1);
    assert!(!has(&g, ninja, Keywords::UNBLOCKABLE));
}

// ---- Annie Joins Up ----

#[test]
fn annie_enters_with_five_damage_to_a_creature_an_opponent_controls() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Mulldrifter");
    let theirs = put(&mut g, 2, "Kokusho, the Evening Star");
    let other = put(&mut g, 3, "Mulldrifter");
    let c = hand(&mut g, 0, "Annie Joins Up");
    act(&mut g, Action::Cast(c));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert!(!object_targets(&g).contains(&mine));
    answer(&mut g, &[(0, on_card(theirs))]);
    // Annie isn't a creature: once. Kokusho isn't yours: once, too (5 from each of three).
    assert!(dead(&g, theirs) && here(&g, other));
    assert_eq!(life(&g), [35, 35, 55, 35]);
}

#[test]
fn annie_doubles_a_legendary_creatures_dies_trigger_looking_back() {
    let mut g = game2();
    put(&mut g, 0, "Annie Joins Up");
    put(&mut g, 0, "Kokusho, the Evening Star");
    put(&mut g, 1, "Kokusho, the Evening Star");
    let log = cast(&mut g, "Magister of Worth", &[(0, Mode(1)), (1, Mode(1))]);
    assert_eq!(seats_asked(&log, "W4cCtypeVoteGraceOrCondemnation"), [0, 1]);
    assert_eq!(life(&g), [45, 35]);
}

#[test]
fn annie_doubles_legendary_creatures_only_and_adds_to_isshin() {
    let mut g = game2();
    put(&mut g, 0, "Annie Joins Up");
    let before = hands(&g)[0];
    cast(&mut g, "Mulldrifter", &[]);
    assert_eq!(hands(&g)[0], before + 2);
    put(&mut g, 0, "Isshin, Two Heavens as One");
    let najeela = put(&mut g, 0, "Najeela, the Blade-Blossom");
    attack(&mut g, najeela, 1);
    answer(&mut g, &[(0, Yes), (0, Yes), (0, Yes)]);
    assert_eq!(tokens(&g, 0, "Warrior").len(), 3);
}

// CR 603.2d: a reflexive trigger isn't doubled, the attack trigger that makes it is.
#[test]
fn annie_leaves_a_reflexive_trigger_alone() {
    let run_with = |annie: bool| {
        let mut g = game2();
        if annie {
            put(&mut g, 0, "Annie Joins Up");
        }
        let auron = put(&mut g, 0, "Auron, Venerated Guardian");
        let theirs: Vec<ObjId> = (0..4).map(|_| put(&mut g, 1, "Elvish Mystic")).collect();
        attack(&mut g, auron, 1);
        run(&mut g, first);
        let exiled = theirs.iter().filter(|&&c| g.obj(c).zone == Zone::Exile).count();
        (g.obj(auron).counters, exiled)
    };
    assert_eq!(run_with(false), (1, 1));
    assert_eq!(run_with(true), (2, 2));
}

// ---- Choose, then act ----

#[test]
fn cloud_key_asks_as_it_enters_and_discounts_that_type() {
    let mut g = game2();
    let log = cast(&mut g, "Cloud Key", &[(0, Mode(4))]);
    assert_eq!(seats_asked(&log, "W4cCtypeCardType"), [0]);
    assert_eq!(log[0].legal, (0..5).map(Mode).collect::<Vec<_>>());
    untap_all(&mut g, 0);
    assert_eq!(price(&mut g, "Divination"), 2); // a sorcery
    assert_eq!(price(&mut g, "Mulldrifter"), 5);
    // However it entered, and a second one counts on its own: an enchantment creature.
    let mut g = game2();
    put(&mut g, 0, "Cloud Key");
    put(&mut g, 0, "Cloud Key");
    put(&mut g, 1, "Cloud Key");
    let c = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(c));
    answer(&mut g, &[(0, at(1)), (0, Mode(1)), (0, Mode(2)), (1, Mode(1))]);
    untap_all(&mut g, 0);
    assert_eq!(price(&mut g, "Spirited Companion"), 1); // {1}{W}: never less than {W}
    assert_eq!(price(&mut g, "Mulldrifter"), 4); // the opponent's doesn't help
}

#[test]
fn selfless_safewright_protects_your_other_permanents_of_the_type() {
    let mut g = multi(4);
    let elf = put(&mut g, 0, "Elvish Mystic");
    let fish = put(&mut g, 0, "Mulldrifter");
    let theirs = put(&mut g, 2, "Elvish Mystic");
    let c = hand(&mut g, 0, "Selfless Safewright");
    act(&mut g, Action::Cast(c));
    until_asked(&mut g);
    assert_eq!(
        (g.pending, kind_now(&g).as_str()),
        (Pending::Decide(0), "ChooseCreatureType")
    );
    let a = typed(&g, "Elf");
    act(&mut g, a);
    settle(&mut g);
    let safe = |g: &Game, c| has(g, c, Keywords::HEXPROOF) && has(g, c, Keywords::INDESTRUCTIBLE);
    assert!(safe(&g, elf));
    assert!(!safe(&g, c) && !safe(&g, fish) && !safe(&g, theirs));
    // One that comes later isn't affected; the rest ends with the turn.
    let late = put(&mut g, 0, "Elvish Mystic");
    assert!(!safe(&g, late));
    turn_of(&mut g, 4, 1);
    assert!(!safe(&g, elf));
}

#[test]
fn and_they_shall_know_no_fear_pumps_your_creatures_of_the_type() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Elvish Mystic");
    let fish = put(&mut g, 0, "Mulldrifter");
    let theirs = put(&mut g, 1, "Elvish Mystic");
    let c = hand(&mut g, 0, "And They Shall Know No Fear");
    act(&mut g, Action::Cast(c));
    until_asked(&mut g);
    let a = typed(&g, "Elf");
    act(&mut g, a);
    settle(&mut g);
    assert_eq!([g.power(elf), g.power(fish), g.power(theirs)], [2, 2, 1]);
    assert!(has(&g, elf, Keywords::INDESTRUCTIBLE) && !has(&g, elf, Keywords::HEXPROOF));
    assert!(!has(&g, fish, Keywords::INDESTRUCTIBLE) && !has(&g, theirs, Keywords::INDESTRUCTIBLE));
    turn_of(&mut g, 4, 1);
    assert_eq!(g.power(elf), 1);
}

#[test]
fn petrified_hamlet_names_a_known_land_and_stops_its_abilities() {
    let setup = || {
        let mut g = game2();
        let passage = put(&mut g, 1, "Fabled Passage");
        let moor = hand(&mut g, 0, "Barren Moor");
        let secret = hand(&mut g, 1, "Wasteland");
        let hamlet = hand(&mut g, 0, "Petrified Hamlet");
        (g, passage, moor, secret, hamlet)
    };
    // The opponent's Fabled Passage: it can't be activated, but taps for {C}.
    let ring_from_passage = |g: &mut Game, passage: ObjId| {
        turn_of(g, 4, 1);
        let lands: Vec<ObjId> = g.permanents(1).filter(|&x| x != passage).collect();
        for x in lands {
            g.objects[x.0 as usize].tapped = true;
        }
        let ring = hand(g, 1, "Sol Ring");
        (can(g, Action::Cast(ring)), can(g, Action::Activate(passage, 0)))
    };
    let (mut g, passage, ..) = setup();
    assert_eq!(ring_from_passage(&mut g, passage), (false, true));
    let (mut g, passage, moor, secret, hamlet) = setup();
    act(&mut g, Action::PlayLand(hamlet));
    let log = answer(&mut g, &[(0, Pick(passage))]);
    assert_eq!(seats_asked(&log, "W4cCtypeNameLand"), [0]);
    let names = offered(&log, 0);
    assert!(names.contains(&moor), "your own hand");
    assert!(!names.contains(&secret), "never an opponent's");
    let mut unique: Vec<&str> = names.iter().map(|&x| g.def_of(x).name.as_str()).collect();
    let all = unique.len();
    unique.dedup();
    assert_eq!(unique.len(), all, "one card per name");
    let cycle = |g: &Game| {
        g.legal_actions()
            .iter()
            .any(|&a| matches!(a, Action::Activate(x, _) if x == moor))
    };
    assert!(cycle(&g));
    assert_eq!(ring_from_passage(&mut g, passage), (true, false));
    // Barren Moor: its cycling is an activated ability in any zone.
    let (mut g, _, moor, _, hamlet) = setup();
    act(&mut g, Action::PlayLand(hamlet));
    answer(&mut g, &[(0, Pick(moor))]);
    assert!(!g
        .legal_actions()
        .iter()
        .any(|&a| matches!(a, Action::Activate(x, _) if x == moor)));
}

// ---- Votes ----

/// Seat 2 casts Split Decision on seat 0's Shock at seat 1.
fn split_decision(votes: &[(usize, Action)]) -> (Game, Vec<Ask>) {
    let mut g = multi(4);
    let shock = hand(&mut g, 0, "Shock");
    let split = hand(&mut g, 2, "Split Decision");
    act(&mut g, Action::Cast(shock));
    act(&mut g, at(1));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(split));
    let mut all = vec![(2, on_card(shock))];
    all.extend(votes);
    let log = answer(&mut g, &all);
    (g, log)
}

#[test]
fn split_decision_counters_or_copies() {
    let kind = "W4cCtypeVoteDenialOrDuplication";
    let (g, log) = split_decision(&[(2, Mode(0)), (3, Mode(0)), (0, Mode(1)), (1, Mode(0))]);
    assert_eq!(seats_asked(&log, kind), [2, 3, 0, 1]); // starting with its caster
    assert_eq!(life(&g), [40; 4]);
    // A tie copies it, for the caster, who may choose a new target.
    let votes = [(2, Mode(1)), (3, Mode(0)), (0, Mode(0)), (1, Mode(1)), (2, at(3))];
    let (g, _) = split_decision(&votes);
    assert_eq!(life(&g), [40, 38, 40, 38]);
}

#[test]
fn magister_of_worth_returns_everyones_creatures_or_destroys_the_rest() {
    let setup = || {
        let mut g = multi(4);
        let back = [
            graveyard(&mut g, 1, "Elvish Mystic"),
            graveyard(&mut g, 3, "Mulldrifter"),
        ];
        let sorcery = graveyard(&mut g, 2, "Divination");
        let out = [put(&mut g, 0, "Elvish Mystic"), put(&mut g, 2, "Mulldrifter")];
        (g, back, sorcery, out)
    };
    let (mut g, back, sorcery, out) = setup();
    let grace = [(0, Mode(0)), (1, Mode(1)), (2, Mode(0)), (3, Mode(0))];
    let log = cast(&mut g, "Magister of Worth", &grace);
    assert_eq!(seats_asked(&log, "W4cCtypeVoteGraceOrCondemnation"), [0, 1, 2, 3]);
    assert!(back.iter().chain(&out).all(|&c| here(&g, c)) && dead(&g, sorcery));
    assert_eq!([g.obj(back[0]).controller, g.obj(back[1]).controller], [1, 3]);
    let (mut g, back, _, out) = setup();
    let tie = [(0, Mode(0)), (1, Mode(1)), (2, Mode(0)), (3, Mode(1))];
    cast(&mut g, "Magister of Worth", &tie);
    assert!(back.iter().chain(&out).all(|&c| dead(&g, c)));
    assert_eq!(named(&g, 0, "Magister of Worth").len(), 1);
}

#[test]
fn plea_for_power_takes_a_turn_or_draws_three() {
    let mut g = multi(4);
    let time = [(0, Mode(0)), (1, Mode(1)), (2, Mode(0)), (3, Mode(0))];
    let before = hands(&g)[0];
    let log = cast(&mut g, "Plea for Power", &time);
    assert_eq!(seats_asked(&log, "W4cCtypeVoteTimeOrKnowledge"), [0, 1, 2, 3]);
    assert_eq!(hands(&g)[0], before);
    turn_of(&mut g, 4, 0);
    turn_of(&mut g, 5, 1);
    let mut g = multi(4);
    let tie = [(0, Mode(0)), (1, Mode(1)), (2, Mode(1)), (3, Mode(0))];
    cast(&mut g, "Plea for Power", &tie);
    assert_eq!(hands(&g)[0], before + 3);
    turn_of(&mut g, 4, 1);
}

#[test]
fn councils_judgment_exiles_the_permanents_with_the_most_votes() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Elvish Mystic");
    let a = put(&mut g, 1, "Elvish Mystic");
    let b = put(&mut g, 2, "Sol Ring");
    let c = put(&mut g, 3, "Mulldrifter");
    let tie = [(0, Pick(a)), (1, Pick(b)), (2, Pick(a)), (3, Pick(b))];
    let log = cast(&mut g, "Council's Judgment", &tie);
    for q in 0..4 {
        assert_eq!(offered(&log, q), [a, b, c], "nonland, not the caster's");
    }
    assert_eq!([a, b].map(|x| g.obj(x).zone), [Zone::Exile; 2]);
    assert!(here(&g, c) && here(&g, mine));
    // Nothing to vote for: nobody's asked.
    let log = cast(&mut g, "Council's Judgment", &[(3, Pick(c))]);
    assert_eq!(log.len(), 4);
    assert!(cast(&mut g, "Council's Judgment", &[]).is_empty());
}

fn reveals(ev: &[bolt_core::Event]) -> usize {
    ev.iter()
        .filter(|e| format!("{e:?}").starts_with("SecretChoiceRevealed"))
        .count()
}

#[test]
fn trap_the_trespassers_votes_stay_secret_then_stun() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Elvish Mystic");
    let x = put(&mut g, 1, "Elvish Mystic");
    let y = put(&mut g, 2, "Mulldrifter");
    let z = put(&mut g, 3, "Mulldrifter");
    let c = hand(&mut g, 0, "Trap the Trespassers");
    act(&mut g, Action::Cast(c));
    until_asked(&mut g);
    let mut decisions = Vec::new();
    for (q, v) in [(0, x), (1, x), (2, y), (3, x)] {
        assert_eq!(g.pending, Pending::Decide(q));
        assert_eq!(g.legal_actions(), [x, y, z].map(Pick));
        decisions.push(format!("{:?}", g.decision));
        let ev = act(&mut g, Pick(v));
        // Nothing until the last vote, then all four at once.
        assert_eq!(reveals(&ev), if q == 3 { 4 } else { 0 });
    }
    // What's asked is the same whatever was voted before.
    assert!(decisions.iter().all(|d| *d == decisions[0]));
    settle(&mut g);
    let now = |g: &Game, c| (g.obj(c).stun, g.obj(c).tapped);
    assert_eq!([now(&g, x), now(&g, y)], [(3, true), (1, true)]);
    assert_eq!([now(&g, z), now(&g, mine)], [(0, false), (0, false)]);
    turn_of(&mut g, 5, 2);
    assert_eq!(now(&g, y), (0, true));
    turn_of(&mut g, 9, 2);
    assert_eq!(now(&g, y), (0, false));
}

#[test]
fn a_voter_who_leaves_is_passed_over() {
    let mut g = multi(4);
    let x = put(&mut g, 2, "Mulldrifter");
    let y = put(&mut g, 3, "Elvish Mystic");
    let c = hand(&mut g, 0, "Trap the Trespassers");
    act(&mut g, Action::Cast(c));
    until_asked(&mut g);
    act(&mut g, Pick(x));
    assert_eq!(g.pending, Pending::Decide(1));
    g.concede(1);
    assert_eq!(g.pending, Pending::Decide(2));
    act(&mut g, Pick(x));
    act(&mut g, Pick(y));
    settle(&mut g);
    assert_eq!([g.obj(x).stun, g.obj(y).stun], [2, 1]);
}

#[test]
fn elrond_takes_what_fellowship_voters_choose_and_counts_aid() {
    let mut g = multi(4);
    let a = put(&mut g, 1, "Elvish Mystic");
    let a2 = put(&mut g, 1, "Mulldrifter");
    let b = put(&mut g, 2, "Mulldrifter");
    let c = put(&mut g, 3, "Mulldrifter");
    let c2 = put(&mut g, 3, "Elvish Mystic");
    let votes = [
        (0, Mode(1)),
        (1, Mode(0)),
        (2, Mode(1)),
        (3, Mode(0)),
        (1, Pick(a)),
        (3, Pick(c)),
    ];
    let log = cast(&mut g, "Elrond of the White Council", &votes);
    assert_eq!(seats_asked(&log, "W4cCtypeVoteFellowshipOrAid"), [0, 1, 2, 3]);
    assert_eq!(seats_asked(&log, "W4cCtypeGiveCreature"), [1, 3]);
    let give = log.iter().find(|l| l.kind == "W4cCtypeGiveCreature").unwrap();
    assert_eq!(give.legal, [Pick(a), Pick(a2)]);
    let elrond = named(&g, 0, "Elrond of the White Council")[0];
    for x in [elrond, a, c] {
        assert_eq!((g.obj(x).controller, g.obj(x).counters), (0, 2));
    }
    for (x, q) in [(a2, 1), (b, 2), (c2, 3)] {
        assert_eq!((g.obj(x).controller, g.obj(x).counters), (q, 0));
    }
    // Neither can attack its owner; anyone else is fine.
    turn_of(&mut g, 7, 0);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    let at_whom = |c| [1, 2, 3].map(|q| can(&g, Action::AttackPlayer(c, q)));
    assert_eq!(at_whom(a), [false, true, true]);
    assert_eq!(at_whom(c), [true, true, false]);
    assert_eq!(at_whom(elrond), [true; 3]);
    assert!(g.clone().apply(Action::AttackPlayer(a, 1)).is_err());
    act(&mut g, Action::AttackPlayer(a, 3));
}

#[test]
fn elronds_gift_cant_attack_at_all_with_two_players() {
    let mut g = game2();
    let a = put(&mut g, 1, "Elvish Mystic");
    let mine = put(&mut g, 0, "Mulldrifter");
    cast(
        &mut g,
        "Elrond of the White Council",
        &[(0, Mode(0)), (1, Mode(0)), (0, Pick(mine)), (1, Pick(a))],
    );
    assert_eq!((g.obj(a).controller, g.obj(a).counters), (0, 0));
    turn_of(&mut g, 5, 0);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    assert!(!can(&g, Action::Attack(a)) && can(&g, Action::Attack(mine)));
    assert!(g.clone().apply(Action::Attack(a)).is_err());
    act(&mut g, Action::FinishAttacks);
}
