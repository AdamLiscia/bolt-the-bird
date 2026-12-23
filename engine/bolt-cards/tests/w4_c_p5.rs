//! Cards push 4, engine lane P5. Scripts in src/scripts/w4_c_p5.rs. Helpers copied from tests/w3_s18.rs.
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

#[test]
fn every_lane_w4_c_p5_card_is_supported() {
    // Parked, one line per card:
    // Blight Mound: [needs:token=pest_1_1_bg_dies_gain_life] a 1/1 black and green Pest with "When this token dies, you gain 1 life." (t.pest is colorless). The static is ready: Scope::W4cP5 on [You, Attacking, Subtype("Pest")]
    // Feral Appetite: [needs:token=pest_1_1_bg_dies_gain_life][needs:branch] the same Pest token, made only if the card exiled from the graveyard was a creature card. The static is ready, as Blight Mound's
    // On Wings of Gold: [needs:token=zombie_1_1_white] a 1/1 white Zombie token. The static is ready: Scope::W4cP5 on [You, Creature, Any([Subtype("Zombie"), Token])]
    // Age of Ultron: [needs:token=robot_villain_2_2_artifact] a 2/2 colorless Robot Villain artifact creature token. Chapter III is ready: W4cP5Effect::GroupEot, then CountersOnGroup, on [You, Artifact, Creature]
    // Yuna, Hope of Spira: [needs:counters] return a target enchantment card to the battlefield with a finality counter, and exile a noncreature permanent with one instead of putting it into a graveyard (move_to checks creatures only). The static is ready: ward 2, your_turn_only, on [You, Any([Not(Other), All([Enchantment, Creature])])]
    // Crossway Troublemakers: [needs:keyword-trigger] "Whenever a Vampire you control dies" must also see Vampires dying at the same time as the source (ThisOrAnotherYouControlDiesWithSubtype misses them). The static is ready: deathtouch and lifelink for [You, Attacking, Subtype("Vampire")]
    // Poppet Stitcher // Poppet Factory: [needs:other][needs:count] a static that takes all abilities from a group and sets its base P/T to 3/3, in timestamp order with other effects that do either (Mirror Entity, keywords granted before and after), and that is_decayed reads (it checks only the printed flag); also "if you control three or more creature tokens"
    for &name in bolt_cards::scripts::W4_C_P5_SCRIPTED {
        supported(name);
    }
}

// ---- commanders ----

#[test]
fn bastion_protector_strengthens_the_commanders_you_control_stolen_ones_too() {
    let mut g = multi(4);
    let b = put(&mut g, 0, "Bastion Protector");
    let y = yargle(&mut g);
    let card = put(&mut g, 0, "Tuktuk the Explorer"); // a legendary creature, but no commander
    let (one, two) = (tuktuk(&mut g, 1), tuktuk(&mut g, 2));
    assert_eq!(
        [b, y, card, one, two].map(|x| pt(&g, x)),
        [(3, 3), (11, 5), (1, 1), (1, 1), (1, 1)]
    );
    assert!(has(&g, y, Keywords::INDESTRUCTIBLE) && !has(&g, card, Keywords::INDESTRUCTIBLE));
    // Seat 2's commander, stolen, is a commander you control.
    let mut h = multi(4);
    put(&mut h, 0, "Bastion Protector");
    let theirs = tuktuk(&mut h, 2);
    cast_at(&mut h, "Control Magic", theirs);
    assert_eq!((h.obj(theirs).controller, pt(&h, theirs)), (0, (3, 3)));
    assert!(has(&h, theirs, Keywords::INDESTRUCTIBLE));
    // Yours, once an opponent has it, isn't.
    g.objects[y.0 as usize].controller = 2;
    assert_eq!(pt(&g, y), (9, 3));
}

#[test]
fn bastion_protectors_commander_survives_the_wrath_that_kills_the_protector() {
    for protector_first in [true, false] {
        let mut g = multi(2);
        let early = protector_first.then(|| put(&mut g, 0, "Bastion Protector"));
        let y = yargle(&mut g);
        let b = early.unwrap_or_else(|| put(&mut g, 0, "Bastion Protector"));
        let theirs = tuktuk(&mut g, 1);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let murder = hand(&mut g, 1, "Murder");
        let wrath = hand(&mut g, 0, "Wrath of God");
        for _ in 0..4 {
            put(&mut g, 0, "Plains"); // Yargle may have been paid for with the others
        }
        cast_with(&mut g, wrath, no_or_first);
        assert_eq!(
            [y, b, bears].map(|x| zone(&g, x) == Zone::Battlefield),
            [true, false, false]
        );
        assert_ne!(zone(&g, theirs), Zone::Battlefield);
        assert_eq!(pt(&g, y), (9, 3), "the Protector is gone");
        // And it isn't spared by anything later.
        act(&mut g, Action::PassPriority);
        act(&mut g, Action::Cast(murder));
        run(&mut g, |g| {
            if object_targets(g).contains(&y) {
                Action::Target(obj(y))
            } else {
                no_or_first(g)
            }
        });
        assert_ne!(zone(&g, y), Zone::Battlefield);
    }
}

/// Seat 0 casts `name`, its targets in this order.
fn cast_in_order(g: &mut Game, name: &str, targets: &[ObjId]) {
    for land in ["Swamp", "Swamp", "Mountain", "Forest"] {
        put(g, 0, land); // the others may have paid for something else
    }
    let card = hand(g, 0, name);
    act(g, Action::Cast(card));
    for &x in targets {
        act(g, Action::Target(obj(x)));
    }
    run(g, no_or_first);
}

#[test]
fn a_row_of_destroyed_targets_is_one_moment() {
    // Hex: "Destroy six target creatures", the Protector before or after the commander.
    for protector_first in [true, false] {
        let mut g = multi(4);
        let b = put(&mut g, 0, "Bastion Protector");
        let y = yargle(&mut g);
        let others = [1, 1, 2, 3].map(|q| put(&mut g, q, "Grizzly Bears"));
        let mut targets = if protector_first { vec![b, y] } else { vec![y, b] };
        targets.extend(others);
        cast_in_order(&mut g, "Hex", &targets);
        assert_eq!(
            zone(&g, y),
            Zone::Battlefield,
            "indestructible as they're destroyed"
        );
        for x in [b].into_iter().chain(others) {
            assert_eq!(zone(&g, x), Zone::Graveyard);
        }
        // The next spell is another moment.
        cast_in_order(&mut g, "Murder", &[y]);
        assert_ne!(zone(&g, y), Zone::Battlefield);
    }
    // Decimate: an artifact, a creature, an enchantment and a land.
    let mut g = multi(4);
    let b = put(&mut g, 0, "Bastion Protector");
    let courser = put(&mut g, 0, "Courser of Kruphix");
    g.commanders[0] = Some(courser);
    let ring = put(&mut g, 2, "Sol Ring");
    let land = put(&mut g, 3, "Island");
    cast_in_order(&mut g, "Decimate", &[ring, b, courser, land]);
    assert_eq!(
        [ring, b, courser, land].map(|x| zone(&g, x) == Zone::Battlefield),
        [false, false, true, false]
    );
}

#[test]
fn bloodsworn_steward_hastes_a_commander_and_two_stack() {
    let mut g = multi(2);
    let s = put(&mut g, 0, "Bloodsworn Steward");
    let y = yargle(&mut g);
    let theirs = tuktuk(&mut g, 1);
    assert_eq!([s, y, theirs].map(|x| pt(&g, x)), [(4, 4), (11, 5), (1, 1)]);
    assert!(has(&g, y, Keywords::HASTE) && !has(&g, s, Keywords::HASTE));
    let second = put(&mut g, 0, "Bloodsworn Steward");
    assert_eq!(pt(&g, y), (13, 7));
    g.objects[second.0 as usize].controller = 1;
    assert_eq!((pt(&g, y), pt(&g, theirs)), ((11, 5), (3, 3)));
    let before = g.players[1].life;
    attack(&mut g, &[y], 1);
    to_main2(&mut g);
    assert_eq!(g.players[1].life, before - 11, "it attacks the turn it came");
}

#[test]
fn guardian_augmenter_hides_commanders_from_opponents() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Guardian Augmenter");
    let y = yargle(&mut g);
    assert_eq!((pt(&g, y), pt(&g, a)), ((11, 5), (2, 2)));
    assert!(has(&g, a, Keywords::FLASH));
    let shock = hand(&mut g, 2, "Shock");
    let mine = hand(&mut g, 0, "Shock");
    let mut h = g.clone();
    act(&mut h, Action::Cast(mine));
    assert!(object_targets(&h).contains(&y), "hexproof, not shroud");
    while g.pending != Pending::Priority(2) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Cast(shock));
    let l = object_targets(&g);
    assert!(l.contains(&a) && !l.contains(&y));
}

#[test]
fn dancers_chakrams_makes_the_wielder_help_other_commanders() {
    let mut g = multi(4);
    let y = yargle(&mut g);
    let two = tuktuk(&mut g, 2);
    let c = hand(&mut g, 0, "Dancer's Chakrams");
    cast_with(&mut g, c, first);
    let hero = tokens(&g, 0, "Hero")[0];
    assert_eq!([hero, y, two].map(|x| pt(&g, x)), [(3, 3), (11, 5), (1, 1)]);
    assert!(has(&g, hero, Keywords::LIFELINK) && has(&g, y, Keywords::LIFELINK));
    assert!(
        g.has_subtype(hero, "Performer") && g.has_subtype(hero, "Hero") && !g.has_subtype(y, "Performer")
    );
    // On a commander it's that creature's own ability: not for itself, and the Hero is no commander.
    let mut h = g.clone();
    act(&mut h, Action::Activate(c, 0));
    run(&mut h, pick(vec![obj(y)]));
    assert_eq!((pt(&h, y), pt(&h, hero)), ((11, 5), (1, 1)));
    // The ability is the creature's: whoever controls it is "you".
    let mut h = g.clone();
    h.objects[hero.0 as usize].controller = 2;
    assert_eq!((pt(&h, y), pt(&h, two)), ((9, 3), (3, 3)));
    // A creature without abilities doesn't have it.
    let mut h = g.clone();
    cast_at(&mut h, "Kenrith's Transformation", hero);
    assert_eq!((pt(&h, y), has(&h, y, Keywords::LIFELINK)), ((9, 3), false));
    // And it ends with the creature.
    cast_at(&mut g, "Murder", hero);
    assert_eq!((zone(&g, c), pt(&g, y)), (Zone::Battlefield, (9, 3)));
}

// ---- legendary ----

#[test]
fn flowering_of_the_white_tree_splits_legends_from_the_rest() {
    let mut g = multi(4);
    put(&mut g, 0, "Flowering of the White Tree");
    let y = yargle(&mut g);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = tuktuk(&mut g, 2);
    assert_eq!([y, bears, theirs].map(|x| pt(&g, x)), [(11, 4), (3, 3), (1, 1)]);
    let mut h = g.clone();
    assert_eq!(respond(&mut h, 2, "Shock", y, Action::Yes), 1);
    assert_eq!(h.obj(y).damage, 2, "paid");
    let mut h = g.clone();
    assert_eq!(respond(&mut h, 2, "Shock", y, Action::No), 1);
    assert_eq!(h.obj(y).damage, 0, "countered");
    assert_eq!(
        respond(&mut g.clone(), 2, "Shock", bears, Action::No),
        0,
        "no ward on the others"
    );
    assert_eq!(
        respond(&mut g.clone(), 0, "Shock", y, Action::No),
        0,
        "your own spell"
    );
    assert_eq!(
        respond(&mut g, 0, "Shock", theirs, Action::No),
        0,
        "an opponent's legend"
    );
}

#[test]
fn day_of_destiny_reads_the_supertype_the_creature_has_now() {
    let mut g = multi(2);
    let y = yargle(&mut g);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = tuktuk(&mut g, 1);
    let day = put(&mut g, 0, "Day of Destiny");
    assert_eq!([y, bears, theirs].map(|x| pt(&g, x)), [(11, 5), (2, 2), (1, 1)]);
    // Still legendary as an Elk; a copy that isn't legendary doesn't count.
    let mut h = g.clone();
    cast_at(&mut h, "Kenrith's Transformation", y);
    assert_eq!(pt(&h, y), (5, 5));
    let mut h = g.clone();
    h.objects[y.0 as usize].not_legendary = true;
    assert_eq!(pt(&h, y), (9, 3));
    put(&mut g, 0, "Flowering of the White Tree");
    assert_eq!((pt(&g, y), pt(&g, bears)), ((13, 6), (3, 3)));
    g.objects[day.0 as usize].controller = 1;
    assert_eq!((pt(&g, y), pt(&g, theirs)), ((11, 4), (3, 3)));
}

#[test]
fn dora_milaje_elite_checks_every_opponents_lands_and_shields_legendary_permanents() {
    for behind in [false, true] {
        let mut g = multi(4);
        if behind {
            put(&mut g, 2, "Plains");
        }
        let d = hand(&mut g, 0, "Dora Milaje Elite");
        cast_with(&mut g, d, first);
        let v = tokens(&g, 0, "Vibranium");
        assert_eq!(v.len(), usize::from(behind), "seat 2 has more lands: {behind}");
        assert!(v
            .iter()
            .all(|&x| g.obj(x).tapped && has(&g, x, Keywords::INDESTRUCTIBLE)));
        assert!(has(&g, d, Keywords::FIRST_STRIKE));
    }
    let mut g = multi(2);
    let d = put(&mut g, 0, "Dora Milaje Elite");
    let y = yargle(&mut g);
    let [amber, bears, ring] = ["Mox Amber", "Grizzly Bears", "Sol Ring"].map(|n| put(&mut g, 0, n));
    let theirs = tuktuk(&mut g, 1);
    act(&mut g, Action::Activate(d, 0));
    assert_eq!(zone(&g, d), Zone::Graveyard, "a cost");
    settle(&mut g);
    let late = put(&mut g, 0, "Thalia, Guardian of Thraben");
    assert_eq!(
        [y, amber, bears, ring, theirs, late].map(|x| has(&g, x, Keywords::INDESTRUCTIBLE)),
        [true, true, false, false, false, false]
    );
    turn_of(&mut g, 4, 1);
    assert!(!has(&g, y, Keywords::INDESTRUCTIBLE) && !has(&g, amber, Keywords::INDESTRUCTIBLE));
}

// ---- nontoken ----

#[test]
fn always_watching_skips_token_copies_and_an_old_anthem_does_not() {
    let mut g = multi(2);
    put(&mut g, 0, "Always Watching");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    cast_at(&mut g, "Cackling Counterpart", bears);
    let copy = tokens(&g, 0, "Grizzly Bears")[0];
    assert_eq!([bears, copy, theirs].map(|x| pt(&g, x)), [(3, 3), (2, 2), (2, 2)]);
    assert!(has(&g, bears, Keywords::VIGILANCE) && !has(&g, copy, Keywords::VIGILANCE));
    // Glorious Anthem's own scope is as it was.
    put(&mut g, 0, "Glorious Anthem");
    assert_eq!([bears, copy, theirs].map(|x| pt(&g, x)), [(4, 4), (3, 3), (2, 2)]);
    // A card that becomes a copy of a token is still a card.
    let m = put(&mut g, 0, "Mirage Mirror");
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, pick(vec![obj(copy)]));
    assert_eq!(pt(&g, m), (4, 4));
}

#[test]
fn existing_group_statics_are_unchanged_beside_the_new_ones() {
    let mut g = multi(2);
    let hawk = put(&mut g, 0, "Suntail Hawk");
    let theirs = put(&mut g, 1, "Suntail Hawk");
    put(&mut g, 0, "Glorious Anthem");
    assert_eq!((pt(&g, hawk), pt(&g, theirs)), ((2, 2), (1, 1)));
    assert_eq!(respond(&mut g.clone(), 1, "Shock", hawk, Action::Yes), 0);
    let p5 = &g.w4c_p5;
    assert!(!(p5.on || p5.shields || p5.walks || p5.guards || p5.hits));
}

// ---- colors ----

#[test]
fn creakwood_liege_counts_each_color_leaves_itself_out_and_makes_worms() {
    let mut g = multi(2);
    let l = put(&mut g, 0, "Creakwood Liege");
    let [ghoul, bears, lions] =
        ["Diregraf Ghoul", "Grizzly Bears", "Savannah Lions"].map(|n| put(&mut g, 0, n));
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert_eq!(
        [l, ghoul, bears, lions, theirs].map(|x| pt(&g, x)),
        [(2, 2), (3, 3), (3, 3), (2, 1), (2, 2)]
    );
    let mut h = g.clone();
    cast_at(&mut h, "Kenrith's Transformation", lions);
    assert_eq!(pt(&h, lions), (4, 4), "a green Elk now");
    let mut h = g.clone();
    let second = put(&mut h, 0, "Creakwood Liege");
    assert_eq!(
        (pt(&h, l), pt(&h, second), pt(&h, bears)),
        ((4, 4), (4, 4), (4, 4))
    );
    let mut h = g.clone();
    cast_at(&mut h, "Murder", l);
    assert_eq!(pt(&h, bears), (2, 2), "the Liege is gone");
    for (answer, n) in [(Action::Yes, 1), (Action::No, 0)] {
        let mut h = g.clone();
        advance(&mut h, |g| {
            g.turn == 5 && g.step == Step::Upkeep && g.legal_actions().contains(&answer)
        });
        assert!(tokens(&h, 0, "Worm").is_empty(), "not in the opponent's upkeep");
        act(&mut h, answer);
        settle(&mut h);
        let worms = tokens(&h, 0, "Worm");
        assert_eq!(worms.len(), n);
        assert!(worms.iter().all(|&w| pt(&h, w) == (3, 3)), "black and green");
    }
}

#[test]
fn tori_strengthens_the_other_attackers_by_color() {
    let mut g = multi(4);
    let t = put(&mut g, 0, "Tori D'Avenant, Fury Rider");
    let [lions, goblin, both, bears, home] = [
        "Savannah Lions",
        "Tuktuk the Explorer",
        "Boros Reckoner",
        "Grizzly Bears",
        "Boros Reckoner",
    ]
    .map(|n| put(&mut g, 0, n));
    let theirs = put(&mut g, 2, "Boros Reckoner");
    for x in [home, theirs] {
        g.objects[x.0 as usize].tapped = true;
    }
    attack(&mut g, &[t, lions, goblin, both, bears], 2);
    assert_eq!(
        [t, lions, goblin, both, bears, home, theirs].map(|x| pt(&g, x)),
        [(3, 3), (3, 2), (2, 2), (4, 4), (3, 3), (3, 3), (3, 3)]
    );
    assert_eq!(
        [lions, goblin, both, bears, home, theirs].map(|x| has(&g, x, Keywords::TRAMPLE)),
        [false, true, true, false, false, false]
    );
    assert_eq!(
        [t, lions, goblin, both, bears, home, theirs].map(|x| g.obj(x).tapped),
        [false, false, true, false, true, true, true]
    );
    to_main2(&mut g);
    assert_eq!(life(&g), vec![40, 40, 40 - 15, 40]);
    assert_eq!(pt(&g, lions), (3, 2), "until end of turn");
    turn_of(&mut g, 4, 1);
    assert_eq!(
        (pt(&g, lions), has(&g, goblin, Keywords::TRAMPLE)),
        ((2, 1), false)
    );
}

// ---- creature types ----

#[test]
fn death_baron_counts_a_zombie_skeleton_once() {
    let mut g = multi(2);
    let b = put(&mut g, 0, "Death Baron");
    let [ghoul, skeleton, every, bears] = [
        "Diregraf Ghoul",
        "Reassembling Skeleton",
        "Universal Automaton",
        "Grizzly Bears",
    ]
    .map(|n| put(&mut g, 0, n));
    let theirs = put(&mut g, 1, "Diregraf Ghoul");
    assert_eq!(
        [b, ghoul, skeleton, every, bears, theirs].map(|x| pt(&g, x)),
        [(2, 2), (3, 3), (2, 2), (2, 2), (2, 2), (2, 2)]
    );
    assert_eq!(
        [b, ghoul, skeleton, every, bears, theirs].map(|x| has(&g, x, Keywords::DEATHTOUCH)),
        [false, true, true, true, false, false]
    );
    let mut h = g.clone();
    cast_at(&mut h, "Kenrith's Transformation", ghoul);
    assert_eq!(
        (pt(&h, ghoul), has(&h, ghoul, Keywords::DEATHTOUCH)),
        ((3, 3), false),
        "an Elk"
    );
    // Mirage Mirror becomes a second Baron: each helps the other, and both help the Ghoul.
    let m = put(&mut g, 0, "Mirage Mirror");
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, pick(vec![obj(b)]));
    assert_eq!([b, m, ghoul].map(|x| pt(&g, x)), [(3, 3), (3, 3), (4, 4)]);
    turn_of(&mut g, 4, 1);
    assert_eq!(
        [b, ghoul].map(|x| pt(&g, x)),
        [(2, 2), (3, 3)],
        "the Mirror is itself again"
    );
    // Stolen, it helps its new controller's.
    g.objects[b.0 as usize].controller = 1;
    assert_eq!((pt(&g, ghoul), pt(&g, theirs)), ((2, 2), (3, 3)));
}

#[test]
fn spider_ham_helps_each_animal_once() {
    let mut g = multi(2);
    let h = hand(&mut g, 0, "Spider-Ham, Peter Porker");
    cast_with(&mut g, h, first);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
    let owlbear = put(&mut g, 0, "Owlbear"); // a Bird Bear
    let animals = [
        "Grizzly Bears",
        "Suntail Hawk",
        "Savannah Lions",
        "Typhoid Rats",
        "Universal Automaton",
    ];
    let theirs = put(&mut g, 1, "Owlbear");
    let (p, t) = pt(&g, theirs);
    assert_eq!(pt(&g, owlbear), (p + 1, t + 1));
    for n in animals {
        let (mine, other) = (put(&mut g, 0, n), put(&mut g, 1, n));
        let (p, t) = pt(&g, other);
        assert_eq!(pt(&g, mine), (p + 1, t + 1), "{n}");
    }
    let ghoul = put(&mut g, 0, "Diregraf Ghoul");
    assert_eq!((pt(&g, ghoul), pt(&g, h)), ((2, 2), (2, 2)));
}

#[test]
fn lord_of_the_accursed_gives_every_zombie_menace_until_end_of_turn() {
    let mut g = multi(4);
    let l = put(&mut g, 0, "Lord of the Accursed");
    let [ghoul, bears] = ["Diregraf Ghoul", "Grizzly Bears"].map(|n| put(&mut g, 0, n));
    let theirs = put(&mut g, 2, "Diregraf Ghoul");
    assert_eq!(
        [l, ghoul, bears, theirs].map(|x| pt(&g, x)),
        [(2, 3), (3, 3), (2, 2), (2, 2)]
    );
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert!(g.obj(l).tapped);
    let late = put(&mut g, 0, "Diregraf Ghoul");
    assert_eq!(
        [l, ghoul, theirs, bears, late].map(|x| has(&g, x, Keywords::MENACE)),
        [true, true, true, false, false]
    );
    assert_eq!(pt(&g, theirs), (2, 2));
    turn_of(&mut g, 4, 1);
    assert_eq!(
        [l, ghoul, theirs].map(|x| has(&g, x, Keywords::MENACE)),
        [false; 3]
    );
}

// ---- attackers ----

#[test]
fn steel_plume_marshal_lifts_other_attacking_fliers() {
    let mut g = multi(2);
    let m = put(&mut g, 0, "Steel-Plume Marshal");
    let [hawk, bears, home, lifted] =
        ["Suntail Hawk", "Grizzly Bears", "Suntail Hawk", "Savannah Lions"].map(|n| put(&mut g, 0, n));
    g.objects[lifted.0 as usize].granted = Keywords::FLYING;
    attack(&mut g, &[m, hawk, bears, lifted], 1);
    assert_eq!(
        [m, hawk, bears, home, lifted].map(|x| pt(&g, x)),
        [(3, 3), (3, 3), (2, 2), (1, 1), (4, 3)]
    );
    to_main2(&mut g);
    assert_eq!(
        pt(&g, hawk),
        (3, 3),
        "until end of turn, not only while attacking"
    );
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, hawk), (1, 1));
}

#[test]
fn iron_man_puts_counters_and_lifts_modified_attackers() {
    let mut g = multi(2);
    let i = put(&mut g, 0, "Iron Man, Armored Avenger");
    let [bears, lions, elf, ghoul, home] = [
        "Grizzly Bears",
        "Savannah Lions",
        "Llanowar Elves",
        "Diregraf Ghoul",
        "Grizzly Bears",
    ]
    .map(|n| put(&mut g, 0, n));
    let axe = put(&mut g, 0, "Bonesplitter");
    attach(&mut g, axe, lions);
    let their_aura = put(&mut g, 1, "Rancor"); // an Aura its controller doesn't control modifies nothing
    attach(&mut g, their_aura, elf);
    g.objects[home.0 as usize].counters = 1;
    let opt = hand(&mut g, 0, "Opt");
    cast_with(&mut g, opt, pick(vec![obj(bears)]));
    assert_eq!(g.obj(bears).counters, 1);
    attack(&mut g, &[i, bears, lions, elf, ghoul], 1);
    assert_eq!(
        [i, bears, lions, elf, ghoul, home].map(|x| has(&g, x, Keywords::FLYING)),
        [true, true, true, false, false, false]
    );
    turn_of(&mut g, 4, 1);
    assert!(!has(&g, bears, Keywords::FLYING) && has(&g, i, Keywords::FLYING));
}

#[test]
fn goblin_king_leads_everyones_other_goblins_past_players_with_mountains() {
    let mut g = game_with(4, 0);
    g.multi_combat = true;
    let k = put(&mut g, 0, "Goblin King");
    let [mine, every, bears] =
        ["Frenzied Goblin", "Universal Automaton", "Grizzly Bears"].map(|n| put(&mut g, 0, n));
    let theirs = put(&mut g, 2, "Frenzied Goblin");
    let (p, t) = pt(&g, k);
    assert_eq!((p, t), (2, 2), "other Goblins");
    let plain = g.def_of(mine).power;
    assert_eq!(
        [mine, theirs].map(|x| g.power(x)),
        [plain + 1; 2],
        "an opponent's too"
    );
    assert_eq!((pt(&g, every), pt(&g, bears)), ((2, 2), (2, 2)));
    let wall = put(&mut g, 2, "Axebane Guardian");
    attack(&mut g, &[k, mine, every, bears], 2);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    let blocks = |g: &Game| {
        [k, mine, every, bears].map(|attacker| {
            g.legal_actions().contains(&Action::Block {
                blocker: wall,
                attacker,
            })
        })
    };
    assert_eq!(blocks(&g), [true; 4], "seat 2 has no Mountain");
    let mut h = g.clone();
    put(&mut h, 1, "Mountain");
    assert_eq!(blocks(&h), [true; 4], "another player's Mountain");
    put(&mut h, 2, "Mountain");
    assert_eq!(
        blocks(&h),
        [true, false, false, true],
        "the King itself has no mountainwalk"
    );
    h.objects[k.0 as usize].controller = 2;
    assert_eq!(blocks(&h)[1..], [false, false, true], "whoever has the King");
    let second = put(&mut h, 1, "Goblin King");
    assert_eq!(
        (pt(&h, k), pt(&h, second), pt(&h, every)),
        ((3, 3), (3, 3), (3, 3))
    );
}

#[test]
fn deathbringer_liege_counts_both_colors() {
    let mut g = multi(2);
    let l = put(&mut g, 0, "Deathbringer Liege");
    let both = put(&mut g, 0, "Cartel Aristocrat");
    let theirs = put(&mut g, 1, "Cartel Aristocrat");
    let [lions, ghoul, bears] =
        ["Savannah Lions", "Diregraf Ghoul", "Grizzly Bears"].map(|n| put(&mut g, 0, n));
    let (p, t) = pt(&g, theirs);
    assert_eq!(pt(&g, both), (p + 2, t + 2));
    assert_eq!(
        [l, lions, ghoul, bears].map(|x| pt(&g, x)),
        [(3, 4), (3, 2), (3, 3), (2, 2)]
    );
}

#[test]
fn deathbringer_liege_taps_and_destroys_what_is_tapped_as_it_resolves() {
    let mut g = multi(4);
    put(&mut g, 0, "Deathbringer Liege");
    let x = put(&mut g, 2, "Grizzly Bears");
    let trigger = |g: &mut Game, spell: &str, answer: Action| {
        let c = hand(g, 0, spell);
        act(g, Action::Cast(c));
        run(g, |g| {
            let l = g.legal_actions();
            [Action::Target(obj(x)), answer]
                .into_iter()
                .find(|a| l.contains(a))
                .unwrap_or(l[0])
        });
    };
    let mut h = g.clone();
    trigger(&mut h, "Savannah Lions", Action::No);
    assert!(!h.obj(x).tapped, "you may");
    trigger(&mut h, "Diregraf Ghoul", Action::Yes);
    assert_eq!(zone(&h, x), Zone::Battlefield, "untapped");
    trigger(&mut h, "Grizzly Bears", Action::Yes);
    assert!(!h.obj(x).tapped, "neither color");
    trigger(&mut h, "Savannah Lions", Action::Yes);
    assert!(h.obj(x).tapped);
    let mut kept = h.clone();
    trigger(&mut kept, "Diregraf Ghoul", Action::No);
    assert_eq!(zone(&kept, x), Zone::Battlefield);
    trigger(&mut h, "Diregraf Ghoul", Action::Yes);
    assert_eq!(zone(&h, x), Zone::Graveyard);
    // Untapped when targeted, tapped before the trigger resolves; and the other way round.
    for tapped_later in [true, false] {
        let mut h = g.clone();
        h.objects[x.0 as usize].tapped = !tapped_later;
        let c = hand(&mut h, 0, "Diregraf Ghoul");
        act(&mut h, Action::Cast(c));
        while matches!(h.pending, Pending::ChooseTarget(_) | Pending::Decide(_)) {
            let l = h.legal_actions();
            let a = [Action::Target(obj(x)), Action::Yes]
                .into_iter()
                .find(|a| l.contains(a));
            act(&mut h, a.unwrap_or(l[0]));
        }
        assert_eq!(h.items.len(), 2, "the trigger waits above the Ghoul");
        h.objects[x.0 as usize].tapped = tapped_later;
        run(&mut h, yes_or_first);
        assert_eq!(zone(&h, x) == Zone::Graveyard, tapped_later);
    }
}

/// Whether `blocker` may block each of `attackers` now.
fn can_block(g: &Game, blocker: ObjId, attackers: &[ObjId]) -> Vec<bool> {
    let l = g.legal_actions();
    attackers
        .iter()
        .map(|&attacker| l.contains(&Action::Block { blocker, attacker }))
        .collect()
}

#[test]
fn lord_of_atlantis_leads_everyones_other_merfolk_past_islands() {
    let mut g = game_with(4, 0);
    g.multi_combat = true;
    let l = put(&mut g, 0, "Lord of Atlantis");
    let [mine, bears] = ["Maritime Guard", "Grizzly Bears"].map(|n| put(&mut g, 0, n));
    let theirs = put(&mut g, 2, "Maritime Guard");
    assert_eq!(
        [l, mine, theirs, bears].map(|x| pt(&g, x)),
        [(2, 2), (2, 4), (2, 4), (2, 2)]
    );
    assert_eq!(
        [l, mine, theirs, bears].map(|x| has(&g, x, Keywords::ISLANDWALK)),
        [false, true, true, false]
    );
    put(&mut g, 2, "Island"); // only seat 2 has one
    let walls = [1, 2].map(|q| put(&mut g, q, "Axebane Guardian"));
    for (q, walks) in [(1, true), (2, false)] {
        let mut h = g.clone();
        attack(&mut h, &[l, mine, bears], q);
        advance(&mut h, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
        assert_eq!(
            can_block(&h, walls[q - 1], &[l, mine, bears]),
            [true, walks, true],
            "seat {q}"
        );
    }
    let second = put(&mut g, 1, "Lord of Atlantis");
    assert_eq!([l, second, mine].map(|x| pt(&g, x)), [(3, 3), (3, 3), (3, 5)]);
    // Without it the bonus is gone.
    let mut g = multi(2);
    let [l, mine] = ["Lord of Atlantis", "Maritime Guard"].map(|n| put(&mut g, 0, n));
    cast_at(&mut g, "Murder", l);
    assert_eq!(
        (pt(&g, mine), has(&g, mine, Keywords::ISLANDWALK)),
        ((1, 3), false)
    );
}

#[test]
fn feline_sovereign_triggers_once_for_each_player_its_cats_hit() {
    let mut g = multi(4);
    let f = put(&mut g, 0, "Feline Sovereign");
    let [a, b, bears] = ["Savannah Lions", "Savannah Lions", "Grizzly Bears"].map(|n| put(&mut g, 0, n));
    let theirs = put(&mut g, 2, "Savannah Lions");
    g.objects[theirs.0 as usize].tapped = true;
    assert_eq!(
        [f, a, theirs, bears].map(|x| pt(&g, x)),
        [(2, 3), (3, 2), (2, 1), (2, 2)]
    );
    let rings = [0, 1, 2, 3].map(|q| put(&mut g, q, "Sol Ring"));
    let anthem = put(&mut g, 2, "Glorious Anthem");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    // Seat 1 is hit by one Cat, seat 2 by two; seat 3 by the Bears alone.
    for (x, q) in [(a, 1), (b, 2), (f, 2), (bears, 3)] {
        act(&mut g, Action::AttackPlayer(x, q));
    }
    act(&mut g, Action::FinishAttacks);
    let mut offered: Vec<Vec<ObjId>> = Vec::new();
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::ChooseTarget(_) => {
                let mut l = object_targets(&g);
                l.sort_unstable_by_key(|x| x.0);
                offered.push(l.clone());
                assert!(g.legal_actions().contains(&Action::No), "up to one");
                if l.contains(&anthem) {
                    Action::Target(obj(anthem))
                } else {
                    Action::No
                }
            }
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(&g),
        };
        act(&mut g, a);
    }
    offered.sort();
    assert_eq!(
        offered,
        vec![vec![rings[1]], vec![rings[2], anthem]],
        "once per player, theirs only"
    );
    assert_eq!(zone(&g, anthem), Zone::Graveyard);
    assert!(rings.iter().all(|&r| zone(&g, r) == Zone::Battlefield));
    assert_eq!(life(&g), vec![40, 37, 35, 38]);
}

#[test]
fn feline_sovereigns_other_cats_have_protection_from_dogs() {
    let mut g = multi(2);
    let f = put(&mut g, 0, "Feline Sovereign");
    let lions = put(&mut g, 0, "Savannah Lions");
    let [dog, bears] = ["Loyal Warhound", "Grizzly Bears"].map(|n| put(&mut g, 1, n));
    let mut h = g.clone();
    attack(&mut h, &[f, lions], 1);
    advance(&mut h, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    assert_eq!(
        can_block(&h, dog, &[f, lions]),
        [true, false],
        "the Sovereign itself isn't protected"
    );
    assert_eq!(can_block(&h, bears, &[f, lions]), [true, true]);
    // The Dog deals no damage to a Cat that blocks it.
    turn_of(&mut g, 4, 1);
    attack(&mut g, &[dog], 0);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    act(
        &mut g,
        Action::Block {
            blocker: lions,
            attacker: dog,
        },
    );
    act(&mut g, Action::FinishBlocks);
    to_main2(&mut g);
    assert_eq!(
        (zone(&g, lions), zone(&g, dog)),
        (Zone::Battlefield, Zone::Graveyard)
    );
}

#[test]
fn silkguard_protects_what_is_modified_as_it_resolves() {
    let mut g = multi(2);
    let [a, b, plain, armed] = [
        "Grizzly Bears",
        "Savannah Lions",
        "Diregraf Ghoul",
        "Llanowar Elves",
    ]
    .map(|n| put(&mut g, 0, n));
    let axe = put(&mut g, 0, "Bonesplitter");
    attach(&mut g, axe, armed);
    let loose = put(&mut g, 0, "Bonesplitter");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    g.objects[theirs.0 as usize].counters = 1;
    let rancor = put(&mut g, 0, "Rancor"); // yours, on a creature of theirs
    attach(&mut g, rancor, theirs);
    let ring = put(&mut g, 0, "Sol Ring");
    let all = [a, b, plain, armed, axe, loose, rancor, theirs, ring];
    let safe = |g: &Game| all.map(|x| has(g, x, Keywords::HEXPROOF));
    let s = hand(&mut g, 0, "Silkguard");
    let mut h = g.clone();
    act(&mut g, Action::CastX(s, 2));
    assert!(!object_targets(&g).contains(&theirs), "creatures you control");
    act(&mut g, Action::Target(obj(a)));
    act(&mut g, Action::Target(obj(b)));
    assert!(!object_targets(&g).contains(&plain), "at most X");
    run(&mut g, no_or_first);
    assert_eq!([a, b, plain].map(|x| g.obj(x).counters), [1, 1, 0]);
    assert_eq!(
        safe(&g),
        [true, true, false, true, true, true, true, false, false]
    );
    // Joining later gives nothing; leaving the group takes nothing away.
    g.objects[plain.0 as usize].counters = 1;
    g.objects[a.0 as usize].counters = 0;
    let late = put(&mut g, 0, "Bonesplitter");
    assert_eq!(
        [a, plain, late].map(|x| has(&g, x, Keywords::HEXPROOF)),
        [true, false, false]
    );
    turn_of(&mut g, 4, 1);
    assert_eq!(safe(&g), [false; 9]);
    // X = 0: the modified ones still gain hexproof.
    act(&mut h, Action::CastX(s, 0));
    run(&mut h, no_or_first);
    assert_eq!(
        safe(&h),
        [false, false, false, true, true, true, true, false, false]
    );
}

#[test]
fn cavalry_pegasus_lifts_the_humans_attacking_as_it_resolves() {
    let mut g = multi(2);
    let p = put(&mut g, 0, "Cavalry Pegasus");
    let [human, bears, home] =
        ["Cartel Aristocrat", "Grizzly Bears", "Cartel Aristocrat"].map(|n| put(&mut g, 0, n));
    let mut h = g.clone();
    attack(&mut g, &[p, human, bears], 1);
    let late = put(&mut g, 0, "Cartel Aristocrat");
    g.combat.as_mut().expect("combat").attackers.push(late); // joins the attack afterwards
    let flies = |g: &Game| [human, bears, home].map(|x| has(g, x, Keywords::FLYING));
    assert_eq!(
        (flies(&g), has(&g, late, Keywords::FLYING)),
        ([true, false, false], false)
    );
    attack(&mut h, &[human], 1);
    assert_eq!(flies(&h), [false; 3], "the Pegasus stayed home");
    let mut g = multi(2);
    let [p, human] = ["Cavalry Pegasus", "Cartel Aristocrat"].map(|n| put(&mut g, 0, n));
    attack(&mut g, &[p, human], 1);
    turn_of(&mut g, 4, 1);
    assert!(!has(&g, human, Keywords::FLYING));
}

#[test]
fn lord_of_the_undead_leads_all_zombies_and_returns_one() {
    let mut g = multi(4);
    let l = put(&mut g, 0, "Lord of the Undead");
    let [ghoul, bears] = ["Diregraf Ghoul", "Grizzly Bears"].map(|n| put(&mut g, 0, n));
    let theirs = put(&mut g, 2, "Diregraf Ghoul");
    assert_eq!(
        [l, ghoul, bears, theirs].map(|x| pt(&g, x)),
        [(2, 2), (3, 3), (2, 2), (3, 3)]
    );
    let card = graveyard(&mut g, 0, "Diregraf Ghoul");
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 2, "Diregraf Ghoul");
    act(&mut g, Action::Activate(l, 0));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        assert_eq!(object_targets(&g), vec![card], "a Zombie card in your graveyard");
    }
    settle(&mut g);
    assert_eq!((zone(&g, card), g.obj(l).tapped), (Zone::Hand, true));
}

#[test]
fn thraben_watcher_helps_your_other_nontoken_creatures() {
    let mut g = multi(2);
    let w = put(&mut g, 0, "Thraben Watcher");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 0, "Creakwood Liege"); // makes Worm tokens, 3/3 with it
    advance(&mut g, |g| {
        g.turn == 5 && g.legal_actions().contains(&Action::Yes)
    });
    act(&mut g, Action::Yes);
    settle(&mut g);
    let worm = tokens(&g, 0, "Worm")[0];
    assert_eq!(
        [w, bears, theirs, worm].map(|x| pt(&g, x)),
        [(2, 2), (4, 4), (2, 2), (3, 3)]
    );
    assert_eq!(
        [w, bears, theirs, worm].map(|x| has(&g, x, Keywords::VIGILANCE)),
        [true, true, false, false]
    );
    let second = put(&mut g, 0, "Thraben Watcher");
    assert_eq!([w, second, bears].map(|x| pt(&g, x)), [(3, 3), (3, 3), (5, 5)]);
}

#[test]
fn bad_moon_strengthens_every_black_creature() {
    let mut g = multi(4);
    let m = put(&mut g, 0, "Bad Moon");
    let [ghoul, bears, both] =
        ["Diregraf Ghoul", "Grizzly Bears", "Cartel Aristocrat"].map(|n| put(&mut g, 0, n));
    let theirs = put(&mut g, 2, "Diregraf Ghoul");
    let all = [ghoul, bears, both, theirs];
    assert_eq!(all.map(|x| pt(&g, x)), [(3, 3), (2, 2), (3, 3), (3, 3)]);
    let mut h = g.clone();
    cast_at(&mut h, "Kenrith's Transformation", ghoul);
    assert_eq!(pt(&h, ghoul), (3, 3), "a green Elk 3/3, no bonus");
    put(&mut g, 3, "Bad Moon");
    assert_eq!(all.map(|x| pt(&g, x)), [(4, 4), (2, 2), (4, 4), (4, 4)]);
    cast_at(&mut g, "Disenchant", m);
    assert_eq!(all.map(|x| pt(&g, x)), [(3, 3), (2, 2), (3, 3), (3, 3)]);
}
