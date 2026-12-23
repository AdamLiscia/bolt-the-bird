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
// Petrified Hamlet: [needs:other] a land with its own mana ability and a granted "{T}: Add {C}": the payer has one entry per mana, so it can't hold "{B}{B}{B} or {C}" (nor "{U}{U} or {C}{C}" under Mirari's Wake), and paying life for or damage from the land's own ability would apply to the {C} too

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
    assert_eq!(bolt_cards::scripts::W4_C_CTYPE_SCRIPTED.len(), 19);
}

// The hooks need `w4cct.on`, which only these cards' static abilities set.
#[test]
fn other_cards_never_switch_the_hooks_on() {
    let ours = [
        "Annie Joins Up",
        "Cloud Key",
        "Erestor of the Council",
        "Isshin, Two Heavens as One",
        "Model of Unity",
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

// CR 603.10a: Annie leaves with them, whichever the engine moves first.
#[test]
fn annie_counts_for_what_leaves_together_with_her() {
    let life_after = |names: [&str; 2]| {
        let mut g = game2();
        for name in names {
            put(&mut g, 0, name);
        }
        let disk = put(&mut g, 0, "Nevinyrral's Disk");
        act(&mut g, Action::Activate(disk, 0));
        settle(&mut g);
        assert!(names.iter().all(|n| named(&g, 0, n).is_empty()));
        life(&g)
    };
    let (annie, kokusho) = ("Annie Joins Up", "Kokusho, the Evening Star");
    assert_eq!(life_after([annie, kokusho]), [50, 30]);
    assert_eq!(life_after([kokusho, annie]), [50, 30]);
    assert_eq!(life_after(["Sol Ring", kokusho]), [45, 35]);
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

// CR 603.7: a delayed trigger isn't doubled either.
#[test]
fn annie_leaves_a_delayed_trigger_alone() {
    let mut g = game2();
    put(&mut g, 0, "Annie Joins Up");
    let before = hands(&g)[0];
    cast(&mut g, "Casey Jones, Vigilante", &[]);
    assert_eq!(hands(&g)[0], before + 6); // his enters trigger, twice
    advance(&mut g, |g| (g.turn, g.step) == (4, Step::Main1));
    let held = hands(&g)[0]; // seven at most, after cleanup
    advance(&mut g, |g| (g.turn, g.step) == (5, Step::Draw));
    // Each resolution created one "discard three" for the next upkeep: two of them, not four, then
    // the turn's draw.
    assert!(held >= 6);
    assert_eq!(hands(&g)[0], held - 6 + 1);
}

/// The trigger numbers that effects of `d` create or grant, with the effect's name: read from the
/// definition's debug form, where they are `trigger: n`, `...Reflexive...(n)`, `Delayed...(n)` or
/// `...Next...(n)`.
fn made_by_effects(d: &bolt_core::CardDef) -> Vec<(usize, String)> {
    let s = format!("{d:?}");
    let ident_before = |i: usize| {
        let head = &s[..i];
        let from = head
            .rfind(|c: char| !c.is_alphanumeric() && c != '_')
            .map_or(0, |k| k + 1);
        head[from..].to_string()
    };
    let mut out = Vec::new();
    for n in 0..d.triggers.len() {
        for end in [",", " "] {
            for (i, _) in s.match_indices(&format!(" trigger: {n}{end}")) {
                // The brace that opens this effect.
                let (mut k, mut depth) = (i, 0);
                for (j, c) in s[..i].char_indices().rev() {
                    match c {
                        '}' => depth += 1,
                        '{' if depth == 0 => {
                            k = j;
                            break;
                        }
                        '{' => depth -= 1,
                        _ => {}
                    }
                }
                out.push((n, ident_before(k.saturating_sub(1))));
            }
        }
        for (i, _) in s.match_indices(&format!("({n})")) {
            let name = ident_before(i);
            let creates = ["Reflexive", "Delayed", "Next"].iter().any(|w| name.contains(w));
            if creates && !NOT_A_TRIGGER.contains(&name.as_str()) {
                out.push((n, name));
            }
        }
    }
    out
}

/// Effects with such a name whose number is a target slot or an amount, not a trigger.
const NOT_A_TRIGGER: &[&str] = &[
    "CantAttackUntilYourNextTurn",
    "CounterThenColorlessAtYourNextMain",
    "ExileGraveyardCardPlayableUntilYourNextTurn",
    "ExileReturnNextEndStepWithCounter",
    "ExileSlotCastableUntilNextTurnAnyColor",
    "ExileTopToPlayUntilNextTurnFreeIfCastFromGraveyard",
    "GainControlUntilEndOfYourNextTurn",
    "InstantSorceryDiscountUntilYourNextTurn",
    "NextAdaptIgnoresCounters",
    "ReturnAtNextEndStepAsBlackZombie",
    "ReturnAtNextEndStepUnderYou",
    "ReturnSlotAtNextEndStep",
    "ReturnSlotAtNextEndStepUnderYourControl",
    "ReturnSlotToHandAtNextEnd",
    "SkipNextUntap",
];

/// Effects that create or grant their card's trigger `n`, each read to end at a place in bolt-core
/// that calls `w4cct_apart`.
const MARKED: &[&str] = &[
    "AfterlifeYourCreaturesEot",
    "ChooseCreatureCombatDamageTrigger",
    "CopyHasteDiesDrawSacrifice",
    "CopyNextInstantOrSorceryThisTurn",
    "CopyNextSpellThisTurn",
    "DelayedAtYourNextUpkeep",
    "DelayedOnAttackThisTurn",
    "DelayedOnNextAttackThisTurn",
    "DelayedThisTurn",
    "DelayedWhenSlotDiesThisTurn",
    "DelayedWhenSlotToYourGraveyardThisTurn",
    "EachPlayerGetsXRad",
    "ExileTopFaceDownCreateLinkedToken",
    "ExileTopPowerFourPlayableUntilNextEndStep",
    "ExtraTurnThenLose",
    "FaramirChoose",
    "FightReflexiveOnExcess",
    "GetRad",
    "GrantCombatDamageTrigger",
    "GrantDiesTrigger",
    "GrantDiesUnderYourControl",
    "GrantTappedTrigger",
    "GrowReflexiveSacrificedPower",
    "MayDiscardReflexive",
    "MayDiscardReflexiveIfNonland",
    "NextCreatureSpellThisTurn",
    "OnAnySpellCast",
    "OnYourColorSpellCast",
    "PreventNextFromChosenSource",
    "PumpPerDiscardDrawOnHit",
    "Reflexive",
    "ReflexiveWithDiscardedManaValue",
    "SlotCombatDamageTrigger",
    "Triggered",
    "WatchCombatDamage",
];

/// Effects that grant a trigger which stays unmarked on purpose: a granted attack trigger's `extra`
/// is the creature that has it, so Isshin can double it.
const UNMARKED: &[&str] = &["GrantAttackTrigger"];

/// Effects that name a trigger by number although it's the card's own printed ability: only Zenos
/// yae Galvus's "When the chosen creature leaves the battlefield, transform Zenos".
const NAMES_ITS_OWN: &[&str] = &["ZenosChoose"];

/// Printed abilities that engine code fires in an unusual way, by card and trigger number. Never
/// marked. Share the Spoils' "When they do, exile the top card of their library" is a triggered
/// ability of its own, printed on the card, not one an effect creates as it resolves (so neither
/// delayed nor reflexive): something that doubles its triggers would double this one. No effect
/// names its number.
const PRINTED: &[(&str, usize)] = &[("Share the Spoils", 2)];

// Two tests over every card in the pool check that delayed and reflexive triggers are marked, so
// that Annie Joins Up and Splinter leave them alone.
//
// The first catches a card whose effect names a trigger number through an effect nobody has
// classified yet (a new kind of delayed or reflexive trigger), and a number used both as the card's
// own ability and as a created one. The second plays every such card and catches a created trigger
// that reaches the stack without its mark (a new place that creates one, or a mark that got lost).
//
// Neither catches: a trigger no effect names by number (engine code that finds it by a card flag or
// a `When`, as Codie's, Imoti's or Breathkeeper Seraph's, or lane C's `PayRepeatedly` and lane H's
// `AtEndOfCombat`, marked by hand); a trigger the random
// games never create (the second test prints those cards); or a card's own ability marked by mistake,
// except those in `PRINTED`.
#[test]
fn every_effect_that_creates_a_trigger_is_classified() {
    let mut unknown = Vec::new();
    for d in set("CMD").unwrap().defs.iter() {
        for (n, effect) in made_by_effects(d) {
            let e = effect.as_str();
            if ![MARKED, UNMARKED, NAMES_ITS_OWN].iter().any(|l| l.contains(&e)) {
                unknown.push(format!("{}: {effect}", d.name));
            }
            if MARKED.contains(&e) && PRINTED.contains(&(d.name.as_str(), n)) {
                unknown.push(format!("{}: {effect} creates its printed trigger {n}", d.name));
            }
            if d.triggers[n].when != bolt_core::effect::When::Never {
                unknown.push(format!("{}: {effect} names its own trigger {n}", d.name));
            }
        }
    }
    unknown.sort();
    unknown.dedup();
    assert!(unknown.is_empty(), "{unknown:#?}");
}

#[test]
fn created_triggers_are_marked_in_play() {
    let set = set("CMD").unwrap();
    let (mut played, mut unseen, mut bad) = (0, Vec::new(), Vec::new());
    for (i, d) in set.defs.iter().enumerate() {
        let made: Vec<usize> = made_by_effects(d)
            .into_iter()
            .filter(|(_, e)| MARKED.contains(&e.as_str()))
            .map(|(n, _)| n)
            .collect();
        let printed = |n: usize| PRINTED.contains(&(d.name.as_str(), n));
        let own = PRINTED.iter().any(|&(name, _)| d.name == name);
        if (made.is_empty() && !own) || !set.supported[i] || d.token {
            continue;
        }
        played += 1;
        let mut seen = false;
        for seed in 1..=4u64 {
            let mut g = game2();
            put(&mut g, 0, "Annie Joins Up"); // the marks are only kept with a doubler around
            for q in 0..2 {
                for name in ["Elvish Mystic", "Mulldrifter", "Sol Ring"] {
                    put(&mut g, q, name);
                }
            }
            for name in ["Shock", "Divination", "Elvish Visionary"] {
                hand(&mut g, 0, name);
            }
            g.add_card(0, i, Zone::Hand);
            if d.types.is_permanent() {
                let c = g.add_card(0, i, Zone::Battlefield);
                g.objects[c.0 as usize].since_turn = 0;
            }
            let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            for _ in 0..150 {
                if g.is_over() {
                    break;
                }
                let l = g.legal_actions();
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                act(&mut g, l[(x % l.len() as u64) as usize]);
                for t in g.items.iter().chain(&g.triggered) {
                    let bolt_core::StackKind::Trigger(n) = t.kind else {
                        continue;
                    };
                    if g.obj(t.source).def == i && (made.contains(&n) || printed(n)) {
                        seen = true;
                        if g.w4c_ctype_is_apart(t.source, n) == printed(n) {
                            bad.push(format!("{} trigger {n}", d.name));
                        }
                    }
                }
            }
        }
        if !seen {
            unseen.push(d.name.clone());
        }
    }
    bad.sort();
    bad.dedup();
    assert!(
        bad.is_empty(),
        "created without the mark, or printed and marked: {bad:#?}"
    );
    println!("{played} cards; never created in these games: {unseen:#?}");
    assert!(
        played > 0 && unseen.len() < played,
        "no created trigger was ever seen"
    );
}

/// `PRINTED`'s card for certain, as the random games may never play a land from its exile.
#[test]
fn share_the_spoils_when_they_do_is_its_own_ability() {
    let mut g = game2();
    put(&mut g, 0, "Annie Joins Up"); // the marks are only kept with a doubler around
    let spoils = hand(&mut g, 0, "Share the Spoils");
    act(&mut g, Action::Cast(spoils));
    settle(&mut g);
    let from_exile = |a: &Action| matches!(*a, Action::PlayLand(c) if g.obj(c).zone == Zone::Exile);
    let land = g
        .legal_actions()
        .into_iter()
        .find(from_exile)
        .expect("a Plains it exiled");
    act(&mut g, land);
    let fired =
        |t: &bolt_core::StackItem| t.source == spoils && matches!(t.kind, bolt_core::StackKind::Trigger(2));
    assert_eq!(g.items.iter().chain(&g.triggered).filter(|t| fired(t)).count(), 1);
    assert!(!g.w4c_ctype_is_apart(spoils, 2));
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

// CR 702.103b: cast with bestow, it's an Aura spell and no creature spell.
#[test]
fn cloud_key_sees_a_bestowed_spell_as_an_enchantment() {
    for (chosen, bestowed) in [(1, 5), (2, 4)] {
        let mut g = game2();
        cast(&mut g, "Cloud Key", &[(0, Mode(chosen))]);
        untap_all(&mut g, 0);
        assert_eq!(price(&mut g, "Boon Satyr"), 2, "an enchantment creature");
        untap_all(&mut g, 0);
        let on = put(&mut g, 0, "Mulldrifter");
        let before = untapped_lands(&g, 0);
        let c = hand(&mut g, 0, "Boon Satyr");
        act(&mut g, Action::CastAlternative(c));
        act(&mut g, on_card(on));
        assert_eq!(before - untapped_lands(&g, 0), bestowed);
        settle(&mut g);
    }
}

// "As this enters": what became a Cloud Key later chooses nothing and has no type; what entered as
// one chooses its own.
#[test]
fn a_cloud_key_that_didnt_enter_as_one_has_no_type() {
    let mut g = game2();
    cast(&mut g, "Cloud Key", &[(0, Mode(1))]);
    let key = named(&g, 0, "Cloud Key")[0];
    let mirror = put(&mut g, 0, "Mirage Mirror");
    act(&mut g, Action::Activate(mirror, 0));
    let log = answer(&mut g, &[(0, on_card(key))]);
    assert_eq!(g.def_of(mirror).name, "Cloud Key");
    assert!(seats_asked(&log, "W4cCtypeCardType").is_empty());
    untap_all(&mut g, 0);
    assert_eq!(price(&mut g, "Mulldrifter"), 4);
    untap_all(&mut g, 0);
    let log = cast(&mut g, "Sculpting Steel", &[(0, Pick(key)), (0, Mode(1))]);
    assert_eq!(seats_asked(&log, "W4cCtypeCardType"), [0]);
    untap_all(&mut g, 0);
    assert_eq!(price(&mut g, "Mulldrifter"), 3);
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

// CR 205.3m: a type an effect gave, a Kindred permanent's, and an object with every type.
#[test]
fn selfless_safewright_offers_the_types_your_permanents_have_now() {
    let mut start = multi(4);
    let ravine = put(&mut start, 0, "Raging Ravine");
    let blossom = put(&mut start, 0, "Bitterblossom");
    let shifter = put(&mut start, 0, "Universal Automaton");
    act(&mut start, Action::Activate(ravine, 0));
    settle(&mut start);
    let c = hand(&mut start, 0, "Selfless Safewright");
    act(&mut start, Action::Cast(c));
    until_asked(&mut start);
    let safe = |g: &Game| [ravine, blossom, shifter].map(|x| has(g, x, Keywords::INDESTRUCTIBLE));
    for (t, want) in [
        ("Elemental", [true, false, true]),
        ("Faerie", [false, true, true]),
        ("Shapeshifter", [false, false, true]),
    ] {
        let mut g = start.clone();
        let a = typed(&g, t);
        act(&mut g, a);
        settle(&mut g);
        assert_eq!(safe(&g), want, "{t}");
    }
}

// With more types in the deck than a decision can offer, those on the battlefield are offered.
#[test]
fn the_types_on_the_battlefield_come_before_the_limit_of_64() {
    let mut g = multi(4);
    let s = set("CMD").unwrap();
    let plain = |i: usize| {
        let d = &s.defs[i];
        s.supported[i] && !d.token && d.types.creature && d.triggers.is_empty() && d.statics.is_empty()
    };
    let is_zombie = |i: usize| s.defs[i].subtypes.iter().any(|t| t == "Zombie");
    for i in (0..s.supported.len()).filter(|&i| plain(i) && !is_zombie(i)) {
        if g.creature_types_known_to(0).len() == 64 {
            break;
        }
        let known = g.creature_types_known_to(0);
        let early = |t: &String| t.as_str() < "W";
        let new = s.defs[i].subtypes.iter().any(|t| !known.contains(t));
        if new && s.defs[i].subtypes.iter().all(early) {
            g.add_card(0, i, Zone::Library);
        }
    }
    assert_eq!(g.creature_types_known_to(0).len(), 64);
    let i = (0..s.supported.len())
        .find(|&i| plain(i) && is_zombie(i) && s.defs[i].toughness > 0)
        .unwrap();
    let zombie = g.add_card(0, i, Zone::Battlefield);
    let c = hand(&mut g, 0, "Selfless Safewright");
    act(&mut g, Action::Cast(c));
    until_asked(&mut g);
    assert_eq!(g.creature_type_options().len(), 64);
    let a = typed(&g, "Zombie");
    act(&mut g, a);
    settle(&mut g);
    assert!(has(&g, zombie, Keywords::HEXPROOF));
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

// CR 800.4a: the spell leaves the game with its caster, so nobody goes on voting and nothing is
// revealed, whoever was being asked.
#[test]
fn a_secret_vote_ends_when_its_caster_leaves() {
    for votes in 0..3 {
        let mut g = multi(4);
        let x = put(&mut g, 2, "Mulldrifter");
        let c = hand(&mut g, 0, "Trap the Trespassers");
        act(&mut g, Action::Cast(c));
        until_asked(&mut g);
        for _ in 0..votes {
            act(&mut g, Pick(x));
        }
        assert_eq!(g.pending, Pending::Decide(votes));
        assert!(g.mpmd.vote.is_some());
        g.concede(0);
        assert!(g.mpmd.vote.is_none() && g.decision.is_none() && g.resolving.is_none());
        assert!(!matches!(g.pending.player(), None | Some(0)), "{:?}", g.pending);
        assert_eq!((g.obj(x).stun, g.obj(x).tapped), (0, false));
        let ev = act(&mut g, Action::PassPriority);
        assert_eq!(reveals(&ev), 0);
        // The game goes on, and another secret vote works.
        turn_of(&mut g, 4, 1);
        let c = hand(&mut g, 1, "Trap the Trespassers");
        act(&mut g, Action::Cast(c));
        until_asked(&mut g);
        for q in [1, 2, 3] {
            assert_eq!(g.pending, Pending::Decide(q));
            let ev = act(&mut g, Pick(x));
            assert_eq!(reveals(&ev), if q == 3 { 3 } else { 0 });
        }
        settle(&mut g);
        assert_eq!(g.obj(x).stun, 3);
    }
}

#[test]
fn elronds_vote_ends_when_he_leaves_with_his_controller() {
    let mut g = multi(4);
    let a = put(&mut g, 1, "Elvish Mystic");
    let c = hand(&mut g, 0, "Elrond of the White Council");
    act(&mut g, Action::Cast(c));
    until_asked(&mut g);
    act(&mut g, Mode(0));
    act(&mut g, Mode(0));
    assert_eq!(g.pending, Pending::Decide(2));
    g.concede(0);
    assert!(g.mpmd.vote.is_none() && g.decision.is_none());
    turn_of(&mut g, 4, 1);
    assert_eq!((g.obj(a).controller, g.obj(a).counters), (1, 0));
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

// CR 800.4a: what left the game with a player can't be voted for, nor come back by the votes it had.
#[test]
fn what_left_with_a_conceding_player_stays_out_of_councils_judgment() {
    let start = |mine: bool| {
        let mut g = multi(4);
        let a = put(&mut g, 1, "Elvish Mystic");
        let b = put(&mut g, 3, "Mulldrifter");
        put(&mut g, 3, "Sol Ring");
        if !mine {
            g.move_card(a, Zone::Graveyard);
        }
        let c = hand(&mut g, 0, "Council's Judgment");
        act(&mut g, Action::Cast(c));
        until_asked(&mut g);
        act(&mut g, Pick(b));
        assert_eq!(g.pending, Pending::Decide(1));
        (g, a, b, c)
    };
    // Seat 1 is asked as seat 3 leaves: only what's still there is offered.
    let (mut g, a, b, _) = start(true);
    g.concede(3);
    assert_eq!(
        (g.pending, g.legal_actions()),
        (Pending::Decide(1), vec![Pick(a)])
    );
    act(&mut g, Pick(a));
    act(&mut g, Pick(a));
    settle(&mut g);
    assert_eq!([a, b].map(|x| g.obj(x).zone), [Zone::Exile, Zone::Left]);
    // It had the most votes already: it stays gone, and nothing else moves up.
    let (mut g, a, b, _) = start(true);
    act(&mut g, Pick(b));
    assert_eq!(g.pending, Pending::Decide(2));
    g.concede(3);
    assert_eq!(g.legal_actions(), [Pick(a)]);
    act(&mut g, Pick(a));
    settle(&mut g);
    assert_eq!([a, b].map(|x| g.obj(x).zone), [Zone::Battlefield, Zone::Left]);
    // Nothing is left to vote for: the question goes and the spell finishes.
    let (mut g, _, b, c) = start(false);
    g.concede(3);
    assert!(g.decision.is_none() && matches!(g.pending, Pending::Priority(_)));
    assert_eq!([b, c].map(|x| g.obj(x).zone), [Zone::Left, Zone::Graveyard]);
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

// ---- "Whenever players finish voting" ----

fn treasures(g: &Game) -> Vec<usize> {
    (0..g.n_players())
        .map(|q| tokens(g, q, "Treasure").len())
        .collect()
}

#[test]
fn erestor_pays_those_who_agreed_and_scries_for_the_rest() {
    let mut g = multi(4);
    put(&mut g, 0, "Erestor of the Council");
    let before = hands(&g)[0];
    let votes = [(0, Mode(1)), (1, Mode(1)), (2, Mode(0)), (3, Mode(1))];
    let log = cast(&mut g, "Plea for Power", &votes);
    assert_eq!(seats_asked(&log, "W4cCtypeVoteTimeOrKnowledge"), [0, 1, 2, 3]);
    assert_eq!(treasures(&g), [0, 1, 0, 1]);
    assert_eq!(seats_asked(&log, "Scry"), [0]); // X is 1
    assert_eq!(hands(&g)[0], before + 3 + 1);
    // Someone else's Erestor goes by its own controller's vote.
    let mut g = multi(4);
    put(&mut g, 2, "Erestor of the Council");
    let log = cast(&mut g, "Plea for Power", &votes);
    assert_eq!(treasures(&g), [0; 4]);
    assert_eq!(seats_asked(&log, "Scry"), [2, 2, 2]);
}

#[test]
fn erestor_sees_the_older_cards_votes() {
    let mut g = multi(4);
    put(&mut g, 0, "Erestor of the Council");
    let votes = [(0, Yes), (1, Action::No), (2, Yes), (3, Yes)];
    let log = cast(&mut g, "Expropriate", &votes);
    assert_eq!(treasures(&g), [0, 0, 1, 1]);
    assert_eq!(seats_asked(&log, "Scry"), [0]);
    // Tivit's controller votes for both, so everyone agreed with one of them and nobody voted for
    // something else. Two of the Treasures are for the bribery votes.
    let mut g = multi(4);
    put(&mut g, 0, "Erestor of the Council");
    let votes = [
        (0, Yes),
        (0, Yes), // votes again
        (0, Action::No),
        (1, Yes),
        (2, Action::No),
        (3, Yes),
    ];
    let log = cast(&mut g, "Tivit, Seller of Secrets", &votes);
    assert_eq!(treasures(&g), [2, 1, 1, 1]);
    assert!(seats_asked(&log, "Scry").is_empty());
    // A secret vote for players.
    let mut g = multi(4);
    put(&mut g, 0, "Erestor of the Council");
    let to = Action::ChoosePlayer;
    let votes = [(0, to(1)), (1, to(1)), (2, to(3)), (3, to(1))];
    let log = cast(&mut g, "C\u{ed}rdan the Shipwright", &votes);
    assert_eq!(treasures(&g), [0, 1, 0, 1]);
    assert_eq!(seats_asked(&log, "Scry"), [0]);
}

#[test]
fn model_of_unity_lets_you_and_those_who_agreed_scry() {
    let mut g = multi(4);
    put(&mut g, 0, "Model of Unity");
    let shock = top(&mut g, 2, "Shock");
    let votes = [
        (0, Mode(1)),
        (1, Mode(0)),
        (2, Mode(1)),
        (3, Mode(1)),
        (0, Action::No),
        (2, Yes),
        (3, Action::No),
    ];
    let log = cast(&mut g, "Plea for Power", &votes);
    assert_eq!(seats_asked(&log, "W4cCtypeMayScry"), [0, 2, 3]);
    assert_eq!(seats_asked(&log, "Scry"), [2, 2]);
    assert!(g.players[2].library[..2].contains(&shock)); // both to the bottom
                                                         // Who agreed but left since isn't asked.
    let mut g = multi(4);
    put(&mut g, 0, "Model of Unity");
    let c = hand(&mut g, 0, "Plea for Power");
    act(&mut g, Action::Cast(c));
    until_asked(&mut g);
    for _ in 0..4 {
        act(&mut g, Mode(1));
    }
    g.concede(2);
    let log = answer(&mut g, &[(0, Action::No), (1, Action::No), (3, Action::No)]);
    assert_eq!(seats_asked(&log, "W4cCtypeMayScry"), [0, 1, 3]);
}

// ---- Sail into the West, Fateful Tempest, Trial of a Time Lord, Vault 11 ----

#[test]
fn sail_into_the_west_returns_two_cards_each_and_is_exiled() {
    let mut g = multi(4);
    let a = graveyard(&mut g, 0, "Shock");
    let a2 = graveyard(&mut g, 0, "Mulldrifter");
    let b = ["Shock", "Forest", "Mulldrifter"].map(|n| graveyard(&mut g, 1, n));
    let d = graveyard(&mut g, 3, "Divination");
    let sail = hand(&mut g, 0, "Sail into the West");
    act(&mut g, Action::Cast(sail));
    let answers = [
        (0, Mode(0)),
        (1, Mode(0)),
        (2, Mode(1)),
        (3, Mode(0)),
        (0, Pick(a)),
        (0, Action::No),
        (1, Pick(b[0])),
        (1, Pick(b[1])),
        (3, Pick(d)),
    ];
    let log = answer(&mut g, &answers);
    assert_eq!(seats_asked(&log, "W4cCtypeVoteReturnOrEmbark"), [0, 1, 2, 3]);
    assert_eq!(seats_asked(&log, "W4cCtypeReturnFromGraveyard"), [0, 0, 1, 1, 3]);
    let zones = [a, a2, b[0], b[1], b[2], d, sail].map(|c| g.obj(c).zone);
    let (h, gy) = (Zone::Hand, Zone::Graveyard);
    assert_eq!(zones, [h, gy, h, h, gy, h, Zone::Exile]);
}

#[test]
fn sail_into_the_west_draws_seven_on_a_tie_for_whoever_wants() {
    let mut g = multi(4);
    let kept = hand(&mut g, 1, "Shock");
    let before = hands(&g);
    let sail = hand(&mut g, 0, "Sail into the West");
    act(&mut g, Action::Cast(sail));
    let answers = [
        (0, Mode(1)),
        (1, Mode(0)),
        (2, Mode(0)),
        (3, Mode(1)),
        (0, Yes),
        (1, Action::No),
        (2, Yes),
        (3, Action::No),
    ];
    let log = answer(&mut g, &answers);
    assert_eq!(seats_asked(&log, "W4cCtypeMayDiscardHandDrawSeven"), [0, 1, 2, 3]);
    assert_eq!(hands(&g), [7, before[1], 7, before[3]]);
    assert_eq!(g.players[0].graveyard.len(), before[0] + 1); // with the spell itself
    assert_eq!(
        (g.obj(kept).zone, g.obj(sail).zone),
        (Zone::Hand, Zone::Graveyard)
    );
}

#[test]
fn sail_into_the_west_ends_when_its_caster_leaves() {
    let mut g = multi(4);
    let before = hands(&g);
    let c = hand(&mut g, 0, "Sail into the West");
    act(&mut g, Action::Cast(c));
    until_asked(&mut g);
    for a in [Mode(1), Mode(1), Mode(1), Mode(1), Yes, Yes] {
        act(&mut g, a);
    }
    assert_eq!(g.pending, Pending::Decide(2));
    g.concede(0);
    assert!(g.decision.is_none() && g.resolving.is_none());
    assert_eq!(hands(&g)[1..], before[1..]);
    turn_of(&mut g, 4, 1);
}

#[test]
fn fateful_tempest_mills_for_past_and_exiles_for_present() {
    let mut g = multi(4);
    let land = top(&mut g, 0, "Forest");
    let elf = top(&mut g, 0, "Elvish Mystic");
    let fish = top(&mut g, 0, "Mulldrifter");
    let shock = top(&mut g, 0, "Shock");
    let votes = [(0, Mode(0)), (1, Mode(1)), (2, Mode(0)), (3, Mode(1))];
    let log = cast(&mut g, "Fateful Tempest", &votes);
    assert_eq!(seats_asked(&log, "W4cCtypeVotePastOrPresent"), [0, 1, 2, 3]);
    assert!(dead(&g, shock) && dead(&g, fish));
    assert_eq!(life(&g), [40, 34, 34, 34]); // 1 + 5
    assert!(can(&g, Action::Cast(elf)) && can(&g, Action::PlayLand(land)));
    // Until the end of your next turn, three other turns later.
    turn_of(&mut g, 7, 0);
    assert!(can(&g, Action::Cast(elf)));
    turn_of(&mut g, 11, 0);
    assert!(!can(&g, Action::Cast(elf)) && g.obj(elf).zone == Zone::Exile);
}

#[test]
fn a_player_who_left_has_no_vote() {
    let mut g = multi(4);
    g.concede(2);
    let log = cast(
        &mut g,
        "Fateful Tempest",
        &[(0, Mode(1)), (1, Mode(1)), (3, Mode(1))],
    );
    assert_eq!(seats_asked(&log, "W4cCtypeVotePastOrPresent"), [0, 1, 3]);
    assert_eq!(
        g.objects
            .iter()
            .filter(|o| o.zone == Zone::Exile && o.owner == 0)
            .count(),
        3
    );
    assert_eq!([life(&g)[1], life(&g)[3]], [40, 40]);
}

#[test]
fn trial_of_a_time_lord_puts_the_guilty_on_the_bottom() {
    let mut g = multi(4);
    let a = put(&mut g, 1, "Mulldrifter");
    let b = put(&mut g, 1, "Elvish Mystic");
    let c = put(&mut g, 2, "Mulldrifter");
    let saga = hand(&mut g, 0, "Trial of a Time Lord");
    act(&mut g, Action::Cast(saga));
    answer(&mut g, &[(0, on_card(a))]);
    assert_eq!(g.obj(a).zone, Zone::Exile);
    // Chapters II and III take the other two; IV is on turn 15.
    advance(&mut g, |g| {
        matches!(g.decision, Some(Decision::W4cCtypeVoteInnocentOrGuilty { .. }))
    });
    assert_eq!((g.turn, g.active), (15, 0));
    assert!([a, b, c].iter().all(|&x| g.obj(x).zone == Zone::Exile));
    let mut tied = g.clone();
    let votes = [
        (0, Mode(1)),
        (1, Mode(0)),
        (2, Mode(1)),
        (3, Mode(1)),
        (1, Pick(a)), // the order of their two
    ];
    let log = answer(&mut g, &votes);
    assert_eq!(seats_asked(&log, "W4cCtypeVoteInnocentOrGuilty"), [0, 1, 2, 3]);
    assert_eq!(seats_asked(&log, "BottomOrder"), [1]);
    assert_eq!(g.players[1].library[..2], [b, a]);
    assert_eq!(g.players[2].library[0], c);
    assert!(dead(&g, saga));
    // Not on a tie: they come back as the Saga leaves.
    let votes = [(0, Mode(1)), (1, Mode(0)), (2, Mode(0)), (3, Mode(1))];
    answer(&mut tied, &votes);
    assert!(dead(&tied, saga) && [a, b, c].iter().all(|&x| here(&tied, x)));
}

/// Vault 11's second chapter, seat 0 being asked first: with a creature of seats 1 and 2.
fn vault(erestor: bool) -> (Game, ObjId, ObjId) {
    let mut g = multi(4);
    cast(&mut g, "Vault 11: Voter's Dilemma", &[]);
    assert_eq!(g.creatures(0).count(), 3); // one per opponent
    let x = put(&mut g, 1, "Mulldrifter");
    let y = put(&mut g, 2, "Elvish Mystic");
    if erestor {
        put(&mut g, 1, "Erestor of the Council"); // keeps who voted for what
    }
    advance(&mut g, |g| {
        matches!(g.decision, Some(Decision::W4cCtypeVoteUpToOneCreature { .. }))
    });
    assert_eq!((g.turn, g.pending), (7, Pending::Decide(0)));
    (g, x, y)
}

#[test]
fn vault_11_destroys_the_creatures_with_the_most_votes() {
    let (start, x, y) = vault(false);
    let play = |votes: [Action; 4]| {
        let mut g = start.clone();
        let votes: Vec<(usize, Action)> = votes.into_iter().enumerate().collect();
        let log = answer(&mut g, &votes);
        assert_eq!(seats_asked(&log, "W4cCtypeVoteUpToOneCreature"), [0, 1, 2, 3]);
        g
    };
    let no = Action::No;
    let g = play([Pick(x), Pick(y), Pick(x), no]);
    assert!(dead(&g, x) && here(&g, y));
    let g = play([Pick(x), Pick(y), Pick(x), Pick(y)]);
    assert!(dead(&g, x) && dead(&g, y));
    let g = play([no, no, no, Pick(y)]); // one vote is the most
    assert!(here(&g, x) && dead(&g, y));
    assert_eq!(hands(&g), hands(&start));
    let g = play([no; 4]);
    assert!(here(&g, x) && here(&g, y));
    assert_eq!(hands(&g), hands(&start).iter().map(|n| n + 1).collect::<Vec<_>>());
    // Seat 2 leaves instead of voting.
    let mut g = start.clone();
    act(&mut g, Pick(x));
    act(&mut g, no);
    g.concede(2);
    assert_eq!(g.pending, Pending::Decide(3));
    assert_eq!(reveals(&act(&mut g, no)), 3);
    settle(&mut g);
    assert!(dead(&g, x));
}

// Everything a seat's view is built from while the vote is open (bolt-py `observation`: who is asked
// what, their legal actions, the open vote's record, the stack) and every event logged so far are the
// same whatever was voted, "none" included.
#[test]
fn vault_11_shows_nothing_until_every_vote_is_in() {
    let (start, x, y) = vault(true);
    let mine = start.creatures(0).next().unwrap();
    let options = [Pick(x), Pick(y), Pick(mine), Action::No];
    let mut first_seen: Option<Vec<String>> = None;
    for i in 0..64 {
        let mut g = start.clone();
        let mut seen = Vec::new();
        for k in [i % 4, i / 4 % 4, i / 16] {
            let ev = act(&mut g, options[k]);
            assert_eq!(reveals(&ev), 0);
            let v = g.mpmd.vote.as_ref().expect("still open");
            let zones: Vec<Zone> = g.objects.iter().map(|o| o.zone).collect();
            seen.push(format!(
                "{ev:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {} {zones:?}",
                g.pending,
                g.decision,
                g.legal_actions(),
                v.source,
                v.voted(),
                v.waiting(),
                g.items,
                g.triggered.len(),
            ));
        }
        assert_eq!(*first_seen.get_or_insert_with(|| seen.clone()), seen);
        assert_eq!(reveals(&act(&mut g, Action::No)), 4);
    }
}

#[test]
fn vault_11_doesnt_destroy_what_left_with_a_conceding_player() {
    let (mut g, x, y) = vault(false);
    act(&mut g, Pick(x));
    act(&mut g, Pick(x));
    assert_eq!(g.pending, Pending::Decide(2));
    g.concede(1);
    assert_eq!(g.pending, Pending::Decide(2));
    assert!(!can(&g, Pick(x)) && can(&g, Pick(y)) && can(&g, Action::No));
    act(&mut g, Action::No);
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!([x, y].map(|c| g.obj(c).zone), [Zone::Left, Zone::Battlefield]);
}

/// The open secret vote's choices so far, in order.
fn secrets(g: &Game) -> Vec<(usize, String)> {
    let v = g.mpmd.vote.as_ref().expect("an open vote");
    v.choices.iter().map(|e| (e.0, format!("{:?}", e.1))).collect()
}

// A search copy (`determinize`) guesses the others' secret votes, the same everywhere they're kept:
// what's destroyed is what the guess says. The viewer's own vote stays.
#[test]
fn a_search_copy_doesnt_know_vault_11s_votes() {
    let (mut start, x, y) = vault(true);
    let creatures: Vec<ObjId> = (0..4)
        .flat_map(|q| start.creatures(q).collect::<Vec<_>>())
        .collect();
    act(&mut start, Pick(x));
    act(&mut start, Pick(y));
    let name = |c: &ObjId| format!("Object({c:?})");
    let mut seen: [Vec<String>; 2] = Default::default();
    for seed in 0..60 {
        let mut g = start.clone();
        g.determinize(2, seed);
        assert_eq!(g.legal_actions(), start.legal_actions());
        let votes = secrets(&g);
        assert_eq!(votes.iter().map(|v| v.0).collect::<Vec<_>>(), [0, 1]);
        for (all, v) in seen.iter_mut().zip(&votes) {
            if !all.contains(&v.1) {
                all.push(v.1.clone());
            }
        }
        act(&mut g, Action::No);
        act(&mut g, Action::No);
        for c in &creatures {
            // One or two votes, for one or two creatures: each has the most.
            let voted = votes.iter().any(|v| v.1 == name(c));
            assert_eq!(here(&g, *c), !voted, "{votes:?}");
        }
        let mut own = start.clone();
        own.determinize(0, seed);
        assert_eq!(secrets(&own)[0], (0, name(&x)));
    }
    assert!(seen.iter().all(|s| s.len() == creatures.len() + 1), "{seen:?}");
}

#[test]
fn a_search_copy_doesnt_know_elronds_votes() {
    let mut start = multi(4);
    put(&mut start, 1, "Elvish Mystic");
    let c = hand(&mut start, 0, "Elrond of the White Council");
    act(&mut start, Action::Cast(c));
    until_asked(&mut start);
    act(&mut start, Mode(0));
    act(&mut start, Mode(1));
    let mut seen = Vec::new();
    for seed in 0..40 {
        let mut g = start.clone();
        g.determinize(2, seed);
        let votes = secrets(&g);
        act(&mut g, Mode(1));
        act(&mut g, Mode(1));
        // The fellowship voters of the guess choose a creature.
        let log = answer(&mut g, &[]);
        let gave = seats_asked(&log, "W4cCtypeGiveCreature");
        let voted = votes.iter().filter(|v| v.1.contains("fellowship")).map(|v| v.0);
        assert_eq!(gave, voted.collect::<Vec<_>>());
        if !seen.contains(&gave) {
            seen.push(gave);
        }
    }
    assert_eq!(seen.len(), 4, "{seen:?}");
}

// ---- Custodi Squire ----

#[test]
fn custodi_squire_returns_the_cards_with_the_most_votes() {
    let mut start = multi(4);
    let fish = graveyard(&mut start, 0, "Mulldrifter");
    let ring = graveyard(&mut start, 0, "Sol Ring");
    let key = graveyard(&mut start, 0, "Annie Joins Up");
    let shock = graveyard(&mut start, 0, "Shock");
    let theirs = graveyard(&mut start, 1, "Mulldrifter");
    let zones = |g: &Game| [fish, ring, key, shock, theirs].map(|c| g.obj(c).zone);
    let (h, gy) = (Zone::Hand, Zone::Graveyard);
    // A tie: both, and nothing else.
    let mut g = start.clone();
    let votes = [(0, Pick(ring)), (1, Pick(fish)), (2, Pick(ring)), (3, Pick(fish))];
    let log = cast(&mut g, "Custodi Squire", &votes);
    assert_eq!(seats_asked(&log, "W4cCtypeVoteCardInGraveyard"), [0, 1, 2, 3]);
    assert!(log.iter().all(|a| a.legal == [fish, ring, key].map(Pick)));
    assert_eq!(zones(&g), [h, h, gy, gy, gy]);
    // One with more than the others.
    let mut g = start.clone();
    let votes = [(0, Pick(key)), (1, Pick(fish)), (2, Pick(ring)), (3, Pick(key))];
    cast(&mut g, "Custodi Squire", &votes);
    assert_eq!(zones(&g), [gy, gy, h, gy, gy]);
    // Seat 2 leaves instead of voting: seat 3 is next, and three votes count.
    let mut g = start.clone();
    let c = hand(&mut g, 0, "Custodi Squire");
    act(&mut g, Action::Cast(c));
    until_asked(&mut g);
    act(&mut g, Pick(fish));
    act(&mut g, Pick(ring));
    g.concede(2);
    assert_eq!(g.pending, Pending::Decide(3));
    act(&mut g, Pick(ring));
    settle(&mut g);
    assert_eq!(zones(&g), [gy, h, gy, gy, gy]);
    // Nothing to vote for: nobody is asked.
    let mut g = multi(4);
    graveyard(&mut g, 0, "Shock");
    assert!(cast(&mut g, "Custodi Squire", &[]).is_empty());
}

// A card that has gone by the count stays where it is, and keeps its votes: with the most of them,
// it leaves nothing for the runner-up.
#[test]
fn custodi_squire_leaves_a_card_that_left_the_graveyard() {
    for (tied, zone) in [(false, Zone::Graveyard), (true, Zone::Hand)] {
        let mut g = multi(4);
        let fish = graveyard(&mut g, 0, "Mulldrifter");
        let ring = graveyard(&mut g, 0, "Sol Ring");
        let c = hand(&mut g, 0, "Custodi Squire");
        act(&mut g, Action::Cast(c));
        until_asked(&mut g);
        for v in [fish, fish, if tied { ring } else { fish }] {
            act(&mut g, Pick(v));
        }
        g.players[0].graveyard.retain(|&x| x != fish);
        g.exile.push(fish);
        g.objects[fish.0 as usize].zone = Zone::Exile;
        g.objects[fish.0 as usize].zcc += 1; // a new object
        act(&mut g, Pick(ring));
        settle(&mut g);
        assert_eq!((g.obj(fish).zone, g.obj(ring).zone), (Zone::Exile, zone));
    }
}
