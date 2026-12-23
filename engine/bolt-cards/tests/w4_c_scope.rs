//! Cards push 4, engine lane "scope". Scripts in src/scripts/w4_c_scope.rs. Helpers copied from
//! tests/w4_c_p5.rs.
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
    let names = ["Yargle, Glutton of Urborg", "Tuktuk the Explorer"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p.min(1)])]).collect();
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

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn has(g: &Game, x: ObjId, k: Keywords) -> bool {
    g.keywords(x).has(k)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

/// Casts seat 0's commander, Yargle (a black 9/3), from the command zone.
fn yargle(g: &mut Game) -> ObjId {
    let y = g.commanders[0].expect("a commander");
    act(g, Action::Cast(y));
    settle(g);
    assert_eq!(zone(g, y), Zone::Battlefield);
    y
}

/// Seat `q`'s commander, a Tuktuk (a red legendary 1/1), on the battlefield.
fn tuktuk(g: &mut Game, q: usize) -> ObjId {
    let t = put(g, q, "Tuktuk the Explorer");
    g.commanders[q] = Some(t);
    t
}

/// Passes to seat `q`'s priority in this phase; then `q` casts `name` at `at`, answering ward with
/// `pay`. Returns how many ward triggers asked.
fn respond(g: &mut Game, q: usize, name: &str, at: ObjId, pay: Action) -> usize {
    let card = hand(g, q, name);
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
    }
    act(g, Action::Cast(card));
    let mut wards = 0;
    run(g, |g| match g.decision {
        Some(Decision::PayWard { .. }) => {
            wards += 1;
            pay
        }
        _ => pick(vec![obj(at)])(g),
    });
    wards
}

/// From the main phase: `attackers` attack seat `q`, and their attack triggers resolve.
fn attack(g: &mut Game, attackers: &[ObjId], q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        let a = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    settle(g);
}

fn to_main2(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

/// Seat 0 casts `name` at `at`.
fn cast_at(g: &mut Game, name: &str, at: ObjId) -> ObjId {
    let card = hand(g, 0, name);
    cast_with(g, card, pick(vec![obj(at)]));
    card
}

/// `what` is attached to `to`.
fn attach(g: &mut Game, what: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[what.0 as usize].attached_to = Some((to, zcc));
}

/// Whether `blocker` may block each of `attackers` now.
fn can_block(g: &Game, blocker: ObjId, attackers: &[ObjId]) -> Vec<bool> {
    let l = g.legal_actions();
    attackers
        .iter()
        .map(|&attacker| l.contains(&Action::Block { blocker, attacker }))
        .collect()
}

/// The objects offered as targets for `name`, cast by seat 0 now.
fn targets_of(g: &Game, name: &str) -> Vec<ObjId> {
    let mut h = g.clone();
    let card = hand(&mut h, 0, name);
    act(&mut h, Action::Cast(card));
    object_targets(&h)
}

/// `x` has `n` +1/+1 counters.
fn counters(g: &mut Game, x: ObjId, n: i32) {
    g.objects[x.0 as usize].counters = n;
}

fn activate_x(g: &mut Game, id: ObjId, x: u8) {
    act(
        g,
        Action::ActivateX {
            id,
            n: 0,
            victim: None,
            x,
        },
    );
    settle(g);
}

#[test]
fn every_lane_w4_c_scope_card_is_supported() {
    // Waiting for other lanes, one line per card:
    // Kirri, Talented Sprout: [needs:choice] a target filter for "Plant, Treefolk, or land card" in your graveyard (lane p11's AnyOf). The static is ready: +2/+0 for [You, Other, Any([Subtype("Plant"), Subtype("Treefolk")])]
    // Rienne, Angel of Rebirth: [needs:keyword-trigger] "whenever another multicolored creature you control dies" that also sees creatures dying at the same time as Rienne (lane p1's dies triggers). The static is ready: P5Is::Multicolored
    // Hungry Lynx: [needs:token=rat_1_1_black_deathtouch][needs:keyword-trigger] the Rat token, and "whenever a Rat dies" for Rats dying at the same time (lane p1). Ready: protection_from: Some("Rat"), CountersOnGroup
    // Crossway Troublemakers: [needs:keyword-trigger] "whenever a Vampire you control dies" that also sees Vampires dying at the same time as the source (lane p1). The static is ready
    // Vihaan, Goldwaker: [needs:other] Treasures become 3/3 creatures in addition to their other types until end of turn (lane type). The static is ready
    // Glory to the Empire!: [needs:keyword-trigger] creatures you control have melee (lane p2's trigger grants)
    // Extraction Integrant: [needs:keyword-trigger] a trigger once for each creature blocking this creature, naming it, given to artifact creatures you control (lane p2's grants and a hook as blockers are declared)
    // Flatline, Inkfathom Witch, Mass Diminish, Harmonious Archon, Graaz, Unstoppable Juggernaut, The Flesh Is Weak: [needs:other] base power and toughness or types set for a group, in timestamp order (lane type)
    // Exterminatus: [needs:other] lose indestructible in timestamp order (lane type), then destroy all nonland permanents at once (lane mass)
    // The Bears of Littjara: [needs:other] base power and toughness 4/4 for good on any number of targets (lane type). The token is t.shapeshifter_changeling_blue
    // Dune Chanter: [needs:other] land cards you own off the battlefield are Deserts
    for &name in bolt_cards::scripts::W4_C_SCOPE_SCRIPTED {
        supported(name);
    }
}

#[test]
fn games_without_this_lanes_cards_leave_its_hooks_off() {
    let mut g = multi(4);
    put(&mut g, 0, "Glorious Anthem");
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Thalia, Heretic Cathar");
    let ascetic = put(&mut g, 2, "Troll Ascetic");
    let rat = put(&mut g, 0, "Pack Rat");
    assert_eq!([bears, rat].map(|x| pt(&g, x)), [(3, 3), (2, 2)]);
    // Thalia taps her opponents' creatures as they enter, and only those.
    let card = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, card, first);
    assert!(g.obj(card).tapped);
    turn_of(&mut g, 4, 1);
    let hers = hand(&mut g, 1, "Grizzly Bears");
    cast_with(&mut g, hers, first);
    assert!(!g.obj(hers).tapped);
    assert!(has(&g, ascetic, Keywords::HEXPROOF));
    let s = &g.w4c_scope;
    assert!(!s.protects && !s.floor && !s.attacks && s.hexless.is_empty());
}

// ---- statics ----

#[test]
fn glen_elendra_liege_counts_each_color_and_leaves_itself_out() {
    let mut g = multi(4);
    let l = put(&mut g, 0, "Glen Elendra Liege");
    let strix = put(&mut g, 0, "Baleful Strix"); // blue and black
    let one_color = put(&mut g, 0, "Invisible Stalker");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Baleful Strix");
    assert_eq!(
        [l, strix, one_color, bears, theirs].map(|x| pt(&g, x)),
        [(2, 3), (3, 3), (2, 2), (2, 2), (1, 1)]
    );
    assert!(has(&g, l, Keywords::FLYING));
    let second = put(&mut g, 0, "Glen Elendra Liege");
    assert_eq!([l, second, strix].map(|x| pt(&g, x)), [(4, 5), (4, 5), (5, 5)]);
}

#[test]
fn balefire_liege_strengthens_red_and_white_and_answers_each_color_cast() {
    let mut g = multi(4);
    let l = put(&mut g, 0, "Balefire Liege");
    let [lions, goblin] = ["Savannah Lions", "Tuktuk the Explorer"].map(|n| put(&mut g, 0, n));
    let theirs = put(&mut g, 2, "Savannah Lions");
    assert_eq!(
        [l, lions, goblin, theirs].map(|x| pt(&g, x)),
        [(2, 4), (3, 2), (2, 2), (2, 1)]
    );
    // A red spell: 3 damage to a player or planeswalker, never a creature.
    let mut h = g.clone();
    let shock = hand(&mut h, 0, "Shock");
    let mut creature_offered = Vec::new();
    act(&mut h, Action::Cast(shock));
    run(&mut h, |g| {
        creature_offered.push(!object_targets(g).is_empty());
        pick(vec![Target::Player(2)])(g)
    });
    assert_eq!(creature_offered, [true, false], "Shock, then the trigger");
    assert_eq!(life(&h), [40, 40, 35, 40]);
    // A white one: 3 life.
    let mut h = g.clone();
    let bears = put(&mut h, 1, "Grizzly Bears");
    cast_at(&mut h, "Swords to Plowshares", bears);
    assert_eq!(life(&h), [43, 42, 40, 40]);
    // One that's both: both. The first mode is 4 damage to target player.
    let charm = hand(&mut g, 0, "Boros Charm");
    cast_with(&mut g, charm, pick(vec![Target::Player(3)]));
    assert_eq!(life(&g), [43, 40, 40, 33]);
}

#[test]
fn on_the_shoulders_of_giants_lifts_your_historic_creatures() {
    let mut g = multi(4);
    let e = put(&mut g, 0, "On the Shoulders of Giants");
    let [construct, legend, bears] =
        ["Steel Overseer", "Tuktuk the Explorer", "Grizzly Bears"].map(|n| put(&mut g, 0, n));
    let theirs = put(&mut g, 2, "Tuktuk the Explorer");
    let flies = |g: &Game| [construct, legend, bears, theirs].map(|x| has(g, x, Keywords::FLYING));
    assert_eq!(flies(&g), [true, true, false, false]);
    cast_at(&mut g, "Disenchant", e);
    assert_eq!(flies(&g), [false; 4]);
}

#[test]
fn celestial_crusader_strengthens_everyones_white_creatures_and_has_split_second() {
    let mut g = multi(4);
    let [lions, bears] = ["Savannah Lions", "Grizzly Bears"].map(|n| put(&mut g, 0, n));
    let theirs = put(&mut g, 2, "Savannah Lions");
    let shock = hand(&mut g, 0, "Shock");
    let answer = hand(&mut g, 1, "Shock");
    let c = hand(&mut g, 0, "Celestial Crusader");
    assert!(g.legal_actions().contains(&Action::Cast(shock)));
    act(&mut g, Action::Cast(c));
    assert!(!g.legal_actions().contains(&Action::Cast(shock)));
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(1));
    assert!(!g.legal_actions().contains(&Action::Cast(answer)));
    settle(&mut g);
    assert!(has(&g, c, Keywords::FLASH) && has(&g, c, Keywords::FLYING));
    assert_eq!(
        [c, lions, bears, theirs].map(|x| pt(&g, x)),
        [(2, 2), (3, 2), (2, 2), (3, 2)]
    );
    assert!(g.legal_actions().contains(&Action::Cast(shock)));
    let second = put(&mut g, 3, "Celestial Crusader");
    assert_eq!([c, second, theirs].map(|x| pt(&g, x)), [(3, 3), (3, 3), (4, 3)]);
}

#[test]
fn one_borg_evolved_equips_your_artifact_creatures_with_everything() {
    let mut g = multi(4);
    let one = put(&mut g, 0, "One, Borg Evolved");
    let [construct, bears] = ["Steel Overseer", "Grizzly Bears"].map(|n| put(&mut g, 0, n));
    let theirs = put(&mut g, 2, "Steel Overseer");
    for k in [
        Keywords::FLYING,
        Keywords::DOUBLE_STRIKE,
        Keywords::VIGILANCE,
        Keywords::MENACE,
        Keywords::LIFELINK,
    ] {
        assert_eq!(
            [one, construct, bears, theirs].map(|x| has(&g, x, k)),
            [true, true, false, false]
        );
    }
    let mut h = g.clone();
    assert_eq!(respond(&mut h, 2, "Shock", construct, Action::No), 1);
    assert_eq!(zone(&h, construct), Zone::Battlefield, "ward countered it");
    let mut h = g.clone();
    assert_eq!(respond(&mut h, 2, "Shock", construct, Action::Yes), 1);
    assert_eq!(zone(&h, construct), Zone::Graveyard, "ward was paid");
    assert_eq!(respond(&mut g, 2, "Shock", bears, Action::No), 0);
}

#[test]
fn crescendo_of_war_counts_every_upkeep_and_strengthens_attackers_and_your_blockers() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Crescendo of War");
    let [mine, home] = [0, 0].map(|q| put(&mut g, q, "Grizzly Bears"));
    let [at_me, at_two, idle] = [1, 1, 1].map(|q| put(&mut g, q, "Grizzly Bears"));
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let all = [mine, home, at_me, at_two, idle, theirs];
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(c).kind_counters, 1);
    assert_eq!(all.map(|x| pt(&g, x)), [(2, 2); 6]);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(at_me, 0));
    act(&mut g, Action::AttackPlayer(at_two, 2));
    act(&mut g, Action::FinishAttacks);
    assert_eq!([at_me, at_two, idle].map(|x| pt(&g, x)), [(3, 2), (3, 2), (2, 2)]);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    while matches!(g.pending, Pending::DeclareBlockers(_)) {
        for (blocker, attacker) in [(mine, at_me), (theirs, at_two)] {
            if can_block(&g, blocker, &[attacker])[0] {
                act(&mut g, Action::Block { blocker, attacker });
            }
        }
        act(&mut g, Action::FinishBlocks);
    }
    let combat = g.combat.as_ref().unwrap();
    assert!(combat.is_blocking(mine) && combat.is_blocking(theirs));
    assert_eq!(
        all.map(|x| pt(&g, x).0),
        [3, 2, 3, 3, 2, 2],
        "your blocker, both attackers; not seat 2's blocker"
    );
    turn_of(&mut g, 5, 2);
    assert_eq!(g.obj(c).kind_counters, 2);
    assert_eq!(pt(&g, home), (2, 2));
}

// ---- protection ----

#[test]
fn pristine_angel_is_protected_only_while_untapped() {
    let mut g = multi(4);
    let angel = put(&mut g, 2, "Pristine Angel");
    let bears = put(&mut g, 2, "Grizzly Bears");
    let artifact = put(&mut g, 0, "Triskelion");
    counters(&mut g, artifact, 3);
    let offered = |g: &Game, x: ObjId| {
        let mut h = g.clone();
        act(&mut h, Action::Activate(artifact, 0));
        let spells = [
            "Shock",
            "Murder",
            "Swords to Plowshares",
            "Unsummon",
            "Giant Growth",
        ];
        spells
            .iter()
            .map(|n| targets_of(g, n).contains(&x))
            .chain([object_targets(&h).contains(&x)])
            .collect::<Vec<_>>()
    };
    assert_eq!(offered(&g, angel), [false; 6]);
    assert_eq!(offered(&g, bears), [true; 6]);
    g.objects[angel.0 as usize].tapped = true;
    assert_eq!(offered(&g, angel), [true; 6]);
    // Without abilities it has none of it, untapped too.
    g.objects[angel.0 as usize].tapped = false;
    let aura = put(&mut g, 2, "Kenrith's Transformation");
    attach(&mut g, aura, angel);
    assert_eq!(offered(&g, angel), [true; 6]);
}

#[test]
fn pristine_angel_untaps_as_you_cast_and_stops_artifact_attackers() {
    let mut g = multi(4);
    let angel = put(&mut g, 0, "Pristine Angel");
    for (answer, tapped) in [(Action::No, true), (Action::Yes, false)] {
        let mut h = g.clone();
        h.objects[angel.0 as usize].tapped = true;
        let card = hand(&mut h, 0, "Grizzly Bears");
        cast_with(&mut h, card, |g| {
            let l = g.legal_actions();
            if l.contains(&answer) {
                answer
            } else {
                l[0]
            }
        });
        assert_eq!(h.obj(angel).tapped, tapped);
    }
    // Attacking, it's tapped, so an artifact creature with flying may block it.
    let strix = put(&mut g, 1, "Pilgrim's Eye");
    let mut h = g.clone();
    attack(&mut h, &[angel], 1);
    advance(&mut h, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    assert_eq!(can_block(&h, strix, &[angel]), [true]);
    // Untapped by a spell cast before blocks, it can't be blocked by one.
    attack(&mut g, &[angel], 1);
    let shock = hand(&mut g, 0, "Shock");
    assert_eq!(g.pending, Pending::Priority(0));
    act(&mut g, Action::Cast(shock));
    run(&mut g, |g| {
        let l = g.legal_actions();
        let face = Action::Target(Target::Player(2));
        if l.contains(&face) {
            face
        } else {
            yes_or_first(g)
        }
    });
    assert!(!g.obj(angel).tapped);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    assert_eq!(can_block(&g, strix, &[angel]), [false]);
}

#[test]
fn voice_of_all_has_protection_from_the_color_chosen_as_it_entered() {
    let mut g = multi(4);
    let v = hand(&mut g, 0, "Voice of All");
    let mut asked = 0;
    act(&mut g, Action::Cast(v));
    run(&mut g, |g| {
        assert!(matches!(g.decision, Some(Decision::ChooseColor { .. })));
        asked += 1;
        Action::Mode(3)
    });
    assert_eq!((asked, zone(&g, v)), (1, Zone::Battlefield));
    assert_eq!(g.protection(v), [false, false, false, true, false]);
    let two = put(&mut g, 2, "Voice of All"); // no color chosen: none
    assert_eq!(g.protection(two), [false; 5]);
    assert!(!targets_of(&g, "Shock").contains(&v));
    assert!(targets_of(&g, "Murder").contains(&v) && targets_of(&g, "Shock").contains(&two));
    // It's a new object after Cloudshift: the choice is made again, blue now.
    let blink = hand(&mut g, 0, "Cloudshift");
    act(&mut g, Action::Cast(blink));
    run(&mut g, |g| match g.decision {
        Some(Decision::ChooseColor { .. }) => Action::Mode(1),
        _ => pick(vec![obj(v)])(g),
    });
    assert_eq!(g.protection(v), [false, true, false, false, false]);
    assert!(targets_of(&g, "Shock").contains(&v) && !targets_of(&g, "Unsummon").contains(&v));
    // And none without its abilities.
    let aura = put(&mut g, 0, "Kenrith's Transformation");
    attach(&mut g, aura, v);
    assert_eq!(g.protection(v), [false; 5]);
}

// ---- False Floor ----

#[test]
fn false_floor_taps_everyones_creatures_as_they_enter() {
    let mut g = multi(4);
    let before = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, before, first);
    let floor = hand(&mut g, 0, "False Floor");
    cast_with(&mut g, floor, first);
    assert!(g.obj(floor).tapped && !g.obj(before).tapped);
    let [mine, relic] = ["Grizzly Bears", "Bonesplitter"].map(|n| hand(&mut g, 0, n));
    for c in [mine, relic] {
        cast_with(&mut g, c, first);
    }
    assert_eq!([mine, relic].map(|x| g.obj(x).tapped), [true, false]);
    // A token too.
    let e = put(&mut g, 0, "General's Enforcer");
    let dead = graveyard(&mut g, 2, "Grizzly Bears");
    act(&mut g, Action::Activate(e, 0));
    run(&mut g, pick(vec![obj(dead)]));
    let soldiers = tokens(&g, 0, "Human Soldier");
    assert!(soldiers.len() == 1 && g.obj(soldiers[0]).tapped);
    turn_of(&mut g, 4, 1);
    let theirs = hand(&mut g, 1, "Grizzly Bears");
    cast_with(&mut g, theirs, first);
    assert!(g.obj(theirs).tapped);
}

#[test]
fn false_floor_exiles_every_untapped_creature_at_sorcery_speed() {
    let mut g = multi(4);
    let floor = put(&mut g, 0, "False Floor");
    let ids: Vec<ObjId> = (0..4).map(|q| put(&mut g, q, "Grizzly Bears")).collect();
    let tapped: Vec<ObjId> = [0, 2].map(|q| put(&mut g, q, "Grizzly Bears")).to_vec();
    let artifact = put(&mut g, 1, "Steel Overseer");
    let relic = put(&mut g, 1, "Bonesplitter");
    for &x in &tapped {
        g.objects[x.0 as usize].tapped = true;
    }
    let mut h = g.clone();
    attack(&mut h, &[ids[0]], 1);
    assert!(
        !h.legal_actions().contains(&Action::Activate(floor, 0)),
        "in combat"
    );
    act(&mut g, Action::Activate(floor, 0));
    assert_eq!(zone(&g, floor), Zone::Exile, "exiled as a cost");
    settle(&mut g);
    for &x in ids.iter().chain([&artifact]) {
        assert_eq!(zone(&g, x), Zone::Exile);
    }
    for &x in tapped.iter().chain([&relic]) {
        assert_eq!(zone(&g, x), Zone::Battlefield);
    }
}

// ---- exile a card, and a token for a creature card ----

#[test]
fn generals_enforcer_shields_legendary_humans_and_makes_soldiers_of_creature_cards() {
    let mut g = multi(4);
    let e = put(&mut g, 0, "General's Enforcer");
    let [thalia, goblin] = ["Thalia, Heretic Cathar", "Tuktuk the Explorer"].map(|n| put(&mut g, 0, n));
    let theirs = put(&mut g, 2, "Thalia, Heretic Cathar");
    assert_eq!(
        [e, thalia, goblin, theirs].map(|x| has(&g, x, Keywords::INDESTRUCTIBLE)),
        [false, true, false, false]
    );
    let creature = graveyard(&mut g, 2, "Grizzly Bears");
    let instant = graveyard(&mut g, 0, "Shock");
    for (card, made) in [(instant, 0), (creature, 1)] {
        act(&mut g, Action::Activate(e, 0));
        assert!(object_targets(&g).contains(&card));
        run(&mut g, pick(vec![obj(card)]));
        assert_eq!(zone(&g, card), Zone::Exile);
        let soldiers = tokens(&g, 0, "Human Soldier");
        assert_eq!(soldiers.len(), made);
        assert!(soldiers.iter().all(|&x| pt(&g, x) == (1, 1) && g.colors_of(x)[0]));
    }
    assert!(tokens(&g, 2, "Human Soldier").is_empty());
}

#[test]
fn feral_appetite_grows_pests_that_attack_and_pay_life_as_they_die() {
    let mut g = multi(4);
    let e = put(&mut g, 0, "Feral Appetite");
    let instant = graveyard(&mut g, 1, "Shock");
    let creatures = [0, 2].map(|q| graveyard(&mut g, q, "Grizzly Bears"));
    for card in [instant, creatures[0], creatures[1]] {
        act(&mut g, Action::Activate(e, 0));
        run(&mut g, pick(vec![obj(card)]));
        assert_eq!(zone(&g, card), Zone::Exile);
    }
    let pests = tokens(&g, 0, "Pest");
    assert_eq!(pests.len(), 2);
    assert_eq!(g.colors_of(pests[0]), [false, false, true, false, true]);
    g.objects[pests[0].0 as usize].since_turn = 0;
    attack(&mut g, &[pests[0]], 2);
    assert_eq!([pests[0], pests[1]].map(|x| pt(&g, x)), [(2, 1), (1, 1)]);
    assert_eq!(
        [pests[0], pests[1]].map(|x| has(&g, x, Keywords::DEATHTOUCH)),
        [true, false]
    );
    to_main2(&mut g);
    assert_eq!((life(&g)[2], pt(&g, pests[0])), (38, (1, 1)));
    cast_at(&mut g, "Shock", pests[1]);
    assert_eq!(life(&g)[0], 41);
}

// ---- base power and toughness ----

#[test]
fn duskana_draws_for_base_two_twos_whatever_their_size() {
    let mut g = multi(4);
    let [_plain, grown, not] =
        ["Grizzly Bears", "Grizzly Bears", "Llanowar Elves"].map(|n| put(&mut g, 0, n));
    counters(&mut g, grown, 1);
    counters(&mut g, not, 1); // a 2/2, but its base is 1/1
    let rats = ["Pack Rat", "Pack Rat"].map(|n| put(&mut g, 0, n)); // `*`: two Rats, so 2/2 each
    put(&mut g, 2, "Grizzly Bears");
    assert_eq!([grown, not, rats[0]].map(|x| pt(&g, x)), [(3, 3), (2, 2), (2, 2)]);
    let d = hand(&mut g, 0, "Duskana, the Rage Mother");
    let before = g.players[0].hand.len();
    cast_with(&mut g, d, first);
    assert_eq!(g.players[0].hand.len(), before - 1 + 4);
}

#[test]
fn duskana_grows_each_attacker_with_base_two_two() {
    let mut g = multi(4);
    let d = put(&mut g, 0, "Duskana, the Rage Mother");
    let [bears, grown, elves] =
        ["Grizzly Bears", "Grizzly Bears", "Llanowar Elves"].map(|n| put(&mut g, 0, n));
    let home = put(&mut g, 0, "Grizzly Bears");
    counters(&mut g, grown, 1);
    let ids = [d, bears, grown, elves, home];
    let mut h = g.clone();
    attack(&mut h, &[d, bears, grown, elves], 2);
    assert_eq!(ids.map(|x| pt(&h, x)), [(5, 5), (5, 5), (6, 6), (1, 1), (2, 2)]);
    turn_of(&mut h, 4, 1);
    assert_eq!(pt(&h, bears), (2, 2), "only until end of turn");
    // Another player's attackers: nothing.
    let theirs = put(&mut h, 1, "Grizzly Bears");
    attack(&mut h, &[theirs], 0);
    assert_eq!(pt(&h, theirs), (2, 2));
    // Mirror Entity for 2 makes the base of all your creatures 2/2, Duskana's too.
    let m = put(&mut g, 0, "Mirror Entity");
    activate_x(&mut g, m, 2);
    attack(&mut g, &[d, elves], 2);
    assert_eq!([d, elves].map(|x| pt(&g, x)), [(5, 5), (5, 5)]);
}

#[test]
fn duskana_doesnt_grow_an_attacker_that_left_and_came_back() {
    let mut g = multi(2);
    put(&mut g, 0, "Duskana, the Rage Mother");
    let bears = put(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    assert_eq!(g.items.len(), 1, "the trigger");
    let blink = hand(&mut g, 0, "Cloudshift");
    cast_with(&mut g, blink, pick(vec![obj(bears)]));
    assert_eq!((zone(&g, bears), pt(&g, bears)), (Zone::Battlefield, (2, 2)));
}

#[test]
fn a_set_base_replaces_the_star() {
    let mut g = multi(4);
    let goyf = put(&mut g, 0, "Tarmogoyf");
    graveyard(&mut g, 1, "Shock");
    graveyard(&mut g, 2, "Grizzly Bears");
    assert_eq!((pt(&g, goyf), g.w4c_scope_base_pt(goyf)), ((2, 3), (2, 3)));
    counters(&mut g, goyf, 2);
    put(&mut g, 0, "Glorious Anthem");
    assert_eq!((pt(&g, goyf), g.w4c_scope_base_pt(goyf)), ((5, 6), (2, 3)));
    // Maha sets the toughness alone, to what Tarmogoyf has printed before its `*`.
    let mut h = g.clone();
    put(&mut h, 3, "Maha, Its Feathers Night");
    assert_eq!(h.w4c_scope_base_pt(goyf), (2, 1));
    let mut h = g.clone();
    put(&mut h, 3, "Godhead of Awe");
    assert_eq!(h.w4c_scope_base_pt(goyf), (1, 1));
    let m = put(&mut g, 0, "Mirror Entity");
    activate_x(&mut g, m, 4);
    assert_eq!(g.w4c_scope_base_pt(goyf), (4, 4));
}

/// Every supported card with `*` in its printed power or toughness, alone: with no counters and no
/// other bonus, its base power and toughness are its power and toughness.
#[test]
fn every_star_card_has_its_star_in_its_base() {
    let set = set("CMD").unwrap();
    let base = include_str!("../../../assets/CMD_oracle.json");
    let ext = include_str!("../../../assets/CMD_oracle_ext.json");
    let mut g = game2();
    for (p, name) in [
        (0, "Grizzly Bears"),
        (0, "Shock"),
        (0, "Steel Overseer"),
        (0, "Forest"),
        (1, "Glorious Anthem"),
        (1, "Wrath of God"),
        (1, "Savannah Lions"),
    ] {
        graveyard(&mut g, p, name);
    }
    let mut seen = 0;
    let mut wrong = Vec::new();
    for json in [base, ext] {
        for r in serde_json::from_str::<Vec<serde_json::Value>>(json).unwrap() {
            let star = |k: &str| r[k].as_str().is_some_and(|v| v.contains('*'));
            let name = r["name"].as_str().unwrap_or("");
            if !(star("power") || star("toughness")) || !set.index_of(name).is_some_and(|i| set.supported[i])
            {
                continue;
            }
            let mut h = g.clone();
            let x = put(&mut h, 0, name);
            seen += 1;
            if h.w4c_scope_base_pt(x) != pt(&h, x) {
                wrong.push((name.to_string(), h.w4c_scope_base_pt(x), pt(&h, x)));
            }
        }
    }
    assert!(seen > 60, "{seen}");
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// Every supported card with numbers for power and toughness: its base ones are the printed ones.
/// (Cards with `*`: the test above.) It's the turn of the other player, for what a card has "during
/// your turn".
#[test]
fn every_printed_power_and_toughness_is_the_base() {
    let set = set("CMD").unwrap();
    let g = game2();
    let mut seen = 0;
    let mut wrong = Vec::new();
    for json in [
        include_str!("../../../assets/CMD_oracle.json"),
        include_str!("../../../assets/CMD_oracle_ext.json"),
    ] {
        for r in serde_json::from_str::<Vec<serde_json::Value>>(json).unwrap() {
            let printed = |k: &str| r[k].as_str().and_then(|v| v.parse::<i32>().ok());
            let (Some(power), Some(toughness)) = (printed("power"), printed("toughness")) else {
                continue;
            };
            let name = r["name"].as_str().unwrap_or("");
            if !set.index_of(name).is_some_and(|i| set.supported[i]) {
                continue;
            }
            let mut h = g.clone();
            let x = put(&mut h, 1, name);
            seen += 1;
            let base = h.w4c_scope_base_pt(x);
            if base != (power, toughness) {
                wrong.push(format!("{name}: {base:?}, printed {:?}", (power, toughness)));
            }
        }
    }
    assert!(seen > 1000, "{seen}");
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_bonus_for_each_other_is_not_in_the_base() {
    let mut g = multi(4);
    let [a, b] = [0; 2].map(|q| put(&mut g, q, "Rat Colony"));
    let stalker = put(&mut g, 0, "Persistent Marshstalker");
    let theirs = put(&mut g, 2, "Rat Colony");
    let goblins = [0; 2].map(|q| put(&mut g, q, "Boneclub Berserker"));
    let bases = |g: &Game| [a, b, stalker, theirs, goblins[0]].map(|x| g.w4c_scope_base_pt(x));
    let printed = [(2, 1), (2, 1), (3, 1), (2, 1), (2, 4)];
    assert_eq!(
        [a, b, stalker, theirs, goblins[0]].map(|x| pt(&g, x)),
        [(4, 1), (4, 1), (5, 1), (2, 1), (4, 4)]
    );
    assert_eq!(bases(&g), printed);
    // Minn's token, and an Illusion token without the bonus.
    let set = set("CMD").unwrap();
    let mut seen = [0, 0];
    for (n, d) in set.defs.iter().enumerate() {
        if !d.token || d.name != "Illusion" || (d.toughness, d.power > 1) != (1, false) {
            continue;
        }
        let x = g.add_card(3, n, Zone::Battlefield);
        assert_eq!(g.w4c_scope_base_pt(x), (1, 1));
        seen[usize::from(d.statics.is_empty())] += 1;
    }
    assert!(seen[0] == 1 && seen[1] >= 1, "{seen:?}");
    // An effect that sets the base replaces it.
    let m = put(&mut g, 0, "Mirror Entity");
    activate_x(&mut g, m, 4);
    assert_eq!(bases(&g), [(4, 4), (4, 4), (4, 4), (2, 1), (4, 4)]);
}

// ---- Arcane Lighthouse ----

/// Seat 0 uses an Arcane Lighthouse.
fn lighthouse(g: &mut Game) {
    let l = put(g, 0, "Arcane Lighthouse");
    act(g, Action::Activate(l, 0));
    settle(g);
}

#[test]
fn arcane_lighthouse_strips_opponents_creatures_and_keeps_them_stripped() {
    let mut g = multi(4);
    let swallower = put(&mut g, 1, "Simic Sky Swallower"); // shroud
    let [troll, bears] = ["Troll Ascetic", "Grizzly Bears"].map(|n| put(&mut g, 2, n));
    let mine = put(&mut g, 0, "Invisible Stalker");
    assert_eq!(
        [swallower, troll].map(|x| targets_of(&g, "Shock").contains(&x)),
        [false; 2]
    );
    lighthouse(&mut g);
    assert_eq!(
        [swallower, troll].map(|x| targets_of(&g, "Shock").contains(&x)),
        [true; 2]
    );
    assert!(has(&g, mine, Keywords::HEXPROOF), "yours keep it");
    assert!(has(&g, swallower, Keywords::FLYING));
    // Given again afterwards, they still can't have it.
    for (gear, to) in [("Swiftfoot Boots", bears), ("Lightning Greaves", troll)] {
        let e = put(&mut g, 2, gear);
        attach(&mut g, e, to);
    }
    assert!(has(&g, bears, Keywords::HASTE) && !has(&g, bears, Keywords::HEXPROOF));
    assert!(!has(&g, troll, Keywords::SHROUD));
    // One that comes later isn't affected (CR 611.2c), and one that changes sides still is.
    let late = put(&mut g, 2, "Troll Ascetic");
    assert!(has(&g, late, Keywords::HEXPROOF));
    g.objects[troll.0 as usize].controller = 0;
    assert!(!has(&g, troll, Keywords::HEXPROOF));
    turn_of(&mut g, 4, 1);
    assert!(has(&g, swallower, Keywords::SHROUD) && has(&g, bears, Keywords::HEXPROOF));
}

#[test]
fn arcane_lighthouse_takes_hexproof_from_a_quality_too() {
    let mut g = multi(4);
    let drake = put(&mut g, 1, "Volatile Stormdrake"); // from abilities
    let elenda = put(&mut g, 2, "Elenda, Saint of Dusk"); // from instants
    let bears = put(&mut g, 3, "Grizzly Bears"); // from monocolored, by the Blade
    let blade = put(&mut g, 3, "Dragonfire Blade");
    attach(&mut g, blade, bears);
    put(&mut g, 2, "Tam, Mindful First-Year");
    let elves = put(&mut g, 2, "Llanowar Elves"); // from green, by Tam
    let t = put(&mut g, 0, "Triskelion");
    counters(&mut g, t, 3);
    let offered = |g: &Game| {
        let mut h = g.clone();
        act(&mut h, Action::Activate(t, 0));
        [
            object_targets(&h).contains(&drake),
            targets_of(g, "Shock").contains(&elenda),
            targets_of(g, "Shock").contains(&bears),
            targets_of(g, "Giant Growth").contains(&elves),
        ]
    };
    assert_eq!(offered(&g), [false; 4]);
    lighthouse(&mut g);
    assert_eq!(offered(&g), [true; 4]);
}
