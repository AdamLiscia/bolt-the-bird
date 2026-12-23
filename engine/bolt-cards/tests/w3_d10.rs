//! Cards push 3, desktop lane D10. Scripts in src/scripts/w3_d10.rs. Helpers copied from
//! tests/w2_l8.rs.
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
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn on(x: ObjId) -> Target {
    Target::Object(x)
}

/// Declares `attackers` against seat `q` (no blocks unless `blocks` says so), with the attack
/// triggers still to resolve.
fn declare(g: &mut Game, attackers: &[ObjId], q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        if g.multi_combat {
            act(g, Action::AttackPlayer(a, q));
        } else {
            act(g, Action::Attack(a));
        }
    }
    act(g, Action::FinishAttacks);
}

/// The names of the creatures `p` controls, sorted.
fn creatures(g: &Game, p: usize) -> Vec<String> {
    let mut v: Vec<String> = g
        .permanents(p)
        .filter(|&x| g.types_of(x).creature)
        .map(|x| g.def_of(x).name.clone())
        .collect();
    v.sort();
    v
}

/// Plays on (no attacks or blocks) through cleanup to the next turn's first main phase.
fn next_turn(g: &mut Game) {
    let turn = g.turn;
    advance(g, |g| {
        g.turn > turn
            && g.step == Step::Main1
            && g.items.is_empty()
            && matches!(g.pending, Pending::Priority(_))
    });
}

#[test]
fn every_lane_w3_d10_card_is_supported() {
    // Parked (each needs a bolt-core piece or an ungrown token):
    // Sam, Loyal Attendant: needs target-player choice for Partner with (no hard-wired "you"); also no cost reduction for Foods' activated abilities
    // Banish to Another Universe: no affinity for historic permanents (Reduction has only their total mana value)
    // Battle Mammoth: no "a permanent you control becomes the target" trigger (creatures only)
    // The Curse of Fenric: no per-player up-to-one destroy with a token for each; no become-a-named-Horror effect
    // The Twelfth Doctor: no demonstrate, no "whenever you copy a spell" trigger
    // Brotherhood Outcast: no plain shield counter effect (only Shield Broker's, with control)
    // Squad Commander: no token per creature in your party; no full-party trigger condition; token "1/1 white Kor Warrior"
    // James, Wandering Dad // Follow Him: no colorless mana that only pays for abilities; no investigate X times
    // Glorious Protector: no exile of any number of non-Angel creatures until it leaves (Abdel Adrian's takes any nonland permanent and makes tokens)
    // Scion of Opulence: no this-or-another-nontoken-Vampire dies trigger; no player-chosen "sacrifice two artifacts" cost
    // Sawhorn Nemesis: no damage doubling for a chosen player
    // Narci, Fable Singer: no "you sacrifice an enchantment" trigger; no final-chapter-resolves trigger
    // Unbreathing Horde: no "prevent that damage and remove one +1/+1 counter" (only one per damage); no Zombies-plus-graveyard entry count
    for name in bolt_cards::scripts::W3_D10_SCRIPTED {
        supported(name);
    }
}

#[test]
fn fallowsage_may_draw_whenever_it_becomes_tapped() {
    for (yes, drawn) in [(true, 1), (false, 0)] {
        let mut g = game2();
        let f = put(&mut g, 0, "Fallowsage");
        let bear = put(&mut g, 0, "Grizzly Bears");
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        let before = hand_len(&g, 0);
        declare(&mut g, &[f, bear], 1);
        run(&mut g, if yes { yes_or_first } else { no_or_first });
        assert!(g.obj(f).tapped && g.obj(bear).tapped);
        assert_eq!(hand_len(&g, 0), before + drawn, "its own tapping only");
    }
}

#[test]
fn dominate_takes_a_creature_with_mana_value_x_or_less() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears"); // 2
    let angel = put(&mut g, 1, "Serra Angel"); // 5
    let c = hand(&mut g, 0, "Dominate");
    act(&mut g, Action::CastX(c, 2));
    let offered = object_targets(&g);
    assert!(
        offered.contains(&bear) && !offered.contains(&angel),
        "mana value 2 or less"
    );
    run(&mut g, pick(vec![on(bear)]));
    assert_eq!(g.obj(bear).controller, 0);
    next_turn(&mut g);
    assert_eq!(g.obj(bear).controller, 0, "for good");
}

#[test]
fn conduit_pylons_surveils_and_makes_colorless_or_any_color() {
    for (yes, zone) in [(true, Zone::Graveyard), (false, Zone::Library)] {
        let mut g = game_with(2, 0);
        let top = *g.players[0].library.last().unwrap();
        let land = hand(&mut g, 0, "Conduit Pylons");
        act(&mut g, Action::PlayLand(land));
        run(&mut g, if yes { yes_or_first } else { no_or_first });
        assert_eq!(g.obj(top).zone, zone);
        assert!(!g.obj(land).tapped);
        // Alone it makes only {C}: no green spell, but a Sol Ring.
        let elves = hand(&mut g, 0, "Llanowar Elves");
        let ring = hand(&mut g, 0, "Sol Ring");
        assert!(g.legal_actions().contains(&Action::Cast(ring)));
        assert!(!g.legal_actions().contains(&Action::Cast(elves)));
        // With {1} from a Plains, one mana of any color.
        let plains = put(&mut g, 0, "Plains");
        act(&mut g, Action::Cast(elves));
        settle(&mut g);
        assert_eq!(g.obj(elves).zone, Zone::Battlefield);
        assert!(g.obj(land).tapped && g.obj(plains).tapped);
    }
}

#[test]
fn epic_proportions_is_cast_at_instant_speed_for_five_and_trample() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Epic Proportions");
    declare(&mut g, &[bear], 1);
    cast_with(&mut g, c, pick(vec![on(bear)])); // flash: in the declare attackers step
    assert_eq!((g.power(bear), g.toughness(bear)), (7, 7));
    assert!(g.keywords(bear).has(Keywords::TRAMPLE));
    assert_eq!((g.power(other), g.toughness(other)), (2, 2));
    assert!(!g.keywords(other).has(Keywords::TRAMPLE));
}

#[test]
fn goblin_medics_deals_one_to_any_target_when_tapped() {
    let mut g = game2();
    let m = put(&mut g, 0, "Goblin Medics");
    let elves = put(&mut g, 1, "Llanowar Elves");
    let bear = put(&mut g, 1, "Grizzly Bears");
    declare(&mut g, &[m], 1);
    let l = g.legal_actions();
    assert!(l.contains(&Action::Target(Target::Player(1))) && l.contains(&Action::Target(on(bear))));
    run(&mut g, pick(vec![on(elves)]));
    assert_eq!(g.obj(elves).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40]);
}

#[test]
fn lessons_from_life_draws_three_then_may_put_a_land_tapped() {
    for yes in [true, false] {
        let mut g = game2(); // libraries of Plains
        let c = hand(&mut g, 0, "Lessons from Life");
        let before = hand_len(&g, 0);
        let lands = named(&g, 0, "Plains").len();
        run_lesson(&mut g, c, yes);
        let put_in = usize::from(yes);
        assert_eq!(hand_len(&g, 0), before - 1 + 3 - put_in);
        assert_eq!(named(&g, 0, "Plains").len(), lands + put_in);
    }
}

/// Casts Lessons from Life; the land drawn goes onto the battlefield (tapped) if `yes`.
fn run_lesson(g: &mut Game, c: ObjId, yes: bool) {
    act(g, Action::Cast(c));
    let mut land = None;
    run(g, |g| {
        let l = g.legal_actions();
        if !yes {
            return Action::No;
        }
        let a = *l.iter().find(|a| matches!(a, Action::Pick(_))).unwrap();
        if let Action::Pick(x) = a {
            land = Some(x);
        }
        a
    });
    if let Some(x) = land {
        assert_eq!(g.obj(x).zone, Zone::Battlefield);
        assert!(g.obj(x).tapped);
    }
}

#[test]
fn fight_for_the_throne_makes_you_the_monarch_if_your_commander_is_out() {
    for commander in [true, false] {
        let mut g = game2();
        if commander {
            let bello = g.commanders[0].unwrap();
            cast_with(&mut g, bello, first);
            assert_eq!(g.obj(bello).zone, Zone::Battlefield);
            turn_of(&mut g, 5, 0);
        }
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        let c = hand(&mut g, 0, "Fight for the Throne");
        act(&mut g, Action::Cast(c));
        let offered = object_targets(&g);
        assert!(offered.contains(&mine) && !offered.contains(&theirs));
        act(&mut g, Action::Target(on(mine)));
        run(&mut g, pick(vec![on(theirs)]));
        assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
        assert_eq!(
            (g.obj(mine).zone, g.obj(mine).counters),
            (Zone::Battlefield, 1),
            "3/3 by then"
        );
        assert_eq!(g.monarch.map(|m| m.0), commander.then_some(0));
    }
}

#[test]
fn fight_for_the_throne_waits_for_the_creature_to_die_later_this_turn() {
    let mut g = game2();
    let bello = g.commanders[0].unwrap();
    cast_with(&mut g, bello, first);
    turn_of(&mut g, 5, 0);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Fight for the Throne");
    cast_with(&mut g, c, pick(vec![on(mine), on(angel)]));
    assert_eq!(g.obj(mine).zone, Zone::Graveyard, "4 damage to a 3/3");
    assert_eq!(g.obj(angel).zone, Zone::Battlefield);
    assert_eq!(g.monarch, None, "yours dying isn't enough");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![on(angel)]));
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    assert_eq!(g.monarch.map(|m| m.0), Some(0));
}

#[test]
fn honor_troll_gains_one_more_life_and_grows_at_twenty_five() {
    let mut g = game2();
    let troll = put(&mut g, 0, "Honor Troll");
    put(&mut g, 0, "Soul Warden");
    g.players[0].life = 21;
    let a = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, a, first);
    assert_eq!(g.players[0].life, 23, "1 plus 1");
    assert_eq!((g.power(troll), g.toughness(troll)), (2, 3));
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(g.players[0].life, 25);
    assert_eq!((g.power(troll), g.toughness(troll)), (4, 4));
}

#[test]
fn abzan_battle_priest_outlasts_and_gives_lifelink_to_yours_with_counters() {
    let mut g = game2();
    let p = put(&mut g, 0, "Abzan Battle Priest");
    let with = put(&mut g, 0, "Grizzly Bears");
    let without = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    g.objects[with.0 as usize].counters = 1;
    g.objects[theirs.0 as usize].counters = 1;
    let link = |g: &Game, x: ObjId| g.keywords(x).has(Keywords::LIFELINK);
    assert!(link(&g, with));
    assert!(!link(&g, p) && !link(&g, without) && !link(&g, theirs));
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    assert_eq!((g.obj(p).counters, g.obj(p).tapped), (1, true));
    assert!(link(&g, p));
    declare(&mut g, &[with], 1);
    assert!(!g.legal_actions().contains(&Action::Activate(p, 0)));
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), vec![43, 37]);
}

#[test]
fn artistic_refusal_counters_and_loots_or_does_either() {
    // (mode, whether the spell is countered, cards drawn, cards discarded)
    for (mode, countered, drawn, discarded) in [(0, true, 0, 0), (1, false, 2, 1), (2, true, 2, 1)] {
        let mut g = game2();
        let bear = hand(&mut g, 1, "Grizzly Bears");
        let c = hand(&mut g, 0, "Artistic Refusal");
        turn_of(&mut g, 4, 1);
        let (cards, bin) = (hand_len(&g, 0), g.players[0].graveyard.len());
        act(&mut g, Action::Cast(bear));
        act(&mut g, Action::PassPriority);
        act(&mut g, Action::CastModal(c, mode));
        run(&mut g, pick(vec![on(bear)]));
        let zone = if countered {
            Zone::Graveyard
        } else {
            Zone::Battlefield
        };
        assert_eq!(g.obj(bear).zone, zone);
        assert_eq!(hand_len(&g, 0), cards - 1 + drawn - discarded);
        assert_eq!(
            g.players[0].graveyard.len(),
            bin + 1 + discarded,
            "itself and the discard"
        );
    }
}

#[test]
fn artistic_refusal_convokes() {
    let mut g = game_with(2, 0);
    for _ in 0..2 {
        put(&mut g, 0, "Island");
    }
    let c = hand(&mut g, 0, "Artistic Refusal");
    let mut bears: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    assert!(!g.legal_actions().contains(&Action::CastModal(c, 1)), "five mana");
    bears.push(put(&mut g, 0, "Grizzly Bears"));
    act(&mut g, Action::CastModal(c, 1));
    settle(&mut g);
    assert!(bears.iter().all(|&b| g.obj(b).tapped));
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn red_death_goads_gives_a_card_and_adds_red() {
    let mut g = multi(3);
    let red = put(&mut g, 0, "Red Death, Shipwrecker");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let other = put(&mut g, 2, "Grizzly Bears");
    let before: Vec<usize> = (0..3).map(|p| hand_len(&g, p)).collect();
    act(&mut g, Action::Activate(red, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&theirs) && !offered.contains(&mine) && !offered.contains(&red));
    act(&mut g, Action::Target(on(theirs)));
    assert!(g.obj(red).tapped && !g.items.is_empty(), "it uses the stack");
    settle(&mut g);
    assert!(g.is_goaded(theirs) && !g.is_goaded(other));
    let after: Vec<usize> = (0..3).map(|p| hand_len(&g, p)).collect();
    assert_eq!(after, vec![before[0], before[1], before[2] + 1]);
    assert_eq!(g.players[0].pool.len(), 1);
    assert!(g.players[0].pool[0].colors[3]);
}

#[test]
fn act_of_aggression_borrows_a_creature_and_takes_phyrexian_mana() {
    let mut g = game_with(2, 0);
    for _ in 0..3 {
        put(&mut g, 0, "Plains");
    }
    let mine = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    g.objects[angel.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Act of Aggression");
    assert!(!g.legal_actions().contains(&Action::Cast(c)), "no red mana");
    act(&mut g, Action::CastAlternative(c)); // the Phyrexian mana in life
    let offered = object_targets(&g);
    assert!(offered.contains(&angel) && !offered.contains(&mine));
    run(&mut g, pick(vec![on(angel)]));
    assert_eq!(g.players[0].life, 36, "2 life for each {{R/P}}");
    assert_eq!((g.obj(angel).controller, g.obj(angel).tapped), (0, false));
    assert!(g.keywords(angel).has(Keywords::HASTE));
    declare(&mut g, &[angel], 1);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[1].life, 36);
    next_turn(&mut g);
    assert_eq!(g.obj(angel).controller, 1, "only until end of turn");
}

#[test]
fn clash_of_titans_makes_two_different_creatures_fight() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Clash of Titans");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(on(angel)));
    let offered = object_targets(&g);
    assert!(!offered.contains(&angel), "another target creature");
    assert!(offered.contains(&bear) && offered.contains(&mine));
    act(&mut g, Action::Target(on(bear)));
    settle(&mut g);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!((g.obj(angel).zone, g.obj(angel).damage), (Zone::Battlefield, 2));
    assert_eq!(g.obj(mine).damage, 0);
}

#[test]
fn distorting_wake_bounces_exactly_x_nonland_permanents() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Distorting Wake");
    let before = hand_len(&g, 1);
    // Only three nonland permanents: a cast for four is taken back, and not offered again.
    act(&mut g, Action::CastX(c, 4));
    for x in [ring, bear, mine] {
        act(&mut g, Action::Target(on(x)));
    }
    assert_eq!(g.obj(c).zone, Zone::Hand);
    assert!(!g.legal_actions().contains(&Action::CastX(c, 4)));
    act(&mut g, Action::CastX(c, 2));
    let land = named(&g, 1, "Plains")[0];
    assert!(!object_targets(&g).contains(&land));
    act(&mut g, Action::Target(on(ring)));
    assert!(!g.legal_actions().contains(&Action::No), "exactly two");
    assert!(!object_targets(&g).contains(&ring));
    act(&mut g, Action::Target(on(bear)));
    assert!(object_targets(&g).is_empty(), "no third target");
    settle(&mut g);
    assert_eq!((g.obj(ring).zone, g.obj(bear).zone), (Zone::Hand, Zone::Hand));
    assert_eq!(hand_len(&g, 1), before + 2);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
}

#[test]
fn hexmark_destroyer_needs_six_blockers() {
    for n in [5, 6] {
        let mut g = game2();
        let h = put(&mut g, 0, "Hexmark Destroyer");
        let bears: Vec<ObjId> = (0..n).map(|_| put(&mut g, 1, "Grizzly Bears")).collect();
        declare(&mut g, &[h], 1);
        while !matches!(g.pending, Pending::DeclareBlockers(_)) && g.step != Step::Main2 {
            act(&mut g, Action::PassPriority);
        }
        let block = |b: ObjId| Action::Block {
            blocker: b,
            attacker: h,
        };
        if n == 5 {
            assert!(!g.legal_actions().contains(&block(bears[0])));
            continue;
        }
        for &b in &bears {
            assert!(
                b == bears[0] || !g.legal_actions().contains(&Action::FinishBlocks),
                "six or none"
            );
            act(&mut g, block(b));
        }
        act(&mut g, Action::FinishBlocks);
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(g.players[1].life, 40);
        assert_eq!(g.obj(h).zone, Zone::Graveyard, "12 damage to a 6/6");
    }
}

#[test]
fn hexmark_destroyer_unearths_and_is_exiled_at_the_end_step() {
    let mut g = game2();
    let h = graveyard(&mut g, 0, "Hexmark Destroyer");
    act(&mut g, Action::Activate(h, 0));
    settle(&mut g);
    assert_eq!(g.obj(h).zone, Zone::Battlefield);
    declare(&mut g, &[h], 1);
    assert!(!g.legal_actions().contains(&Action::Activate(h, 0)));
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[1].life, 34, "haste");
    next_turn(&mut g);
    assert_eq!(g.obj(h).zone, Zone::Exile);
}

#[test]
fn chittering_dispatcher_is_colorless_and_leaves_a_spawn_behind() {
    let mut g = game2();
    let a = hand(&mut g, 0, "Chittering Dispatcher");
    cast_with(&mut g, a, first);
    assert_eq!(g.def_of(a).colors, [false; 5], "devoid");
    assert!(tokens(&g, 0, "Eldrazi Spawn").is_empty());
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, pick(vec![on(a)]));
    let spawn = tokens(&g, 0, "Eldrazi Spawn");
    assert_eq!(spawn.len(), 1);
    assert_eq!((g.power(spawn[0]), g.toughness(spawn[0])), (0, 1));
    // Leaving any other way counts too.
    let mut g = game2();
    let b = put(&mut g, 0, "Chittering Dispatcher");
    let repulse = hand(&mut g, 0, "Repulse");
    cast_with(&mut g, repulse, pick(vec![on(b)]));
    assert_eq!(g.obj(b).zone, Zone::Hand);
    assert_eq!(tokens(&g, 0, "Eldrazi Spawn").len(), 1);
}

#[test]
fn chittering_dispatcher_has_myriad() {
    let mut g = multi(3);
    let c = put(&mut g, 0, "Chittering Dispatcher");
    declare(&mut g, &[c], 1);
    run(&mut g, yes_or_first);
    assert_eq!(tokens(&g, 0, "Chittering Dispatcher").len(), 1);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), vec![40, 38, 38]);
    assert!(
        tokens(&g, 0, "Chittering Dispatcher").is_empty(),
        "exiled at end of combat"
    );
    assert_eq!(
        tokens(&g, 0, "Eldrazi Spawn").len(),
        1,
        "the copy left the battlefield"
    );
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
}

#[test]
fn cloudgoat_ranger_brings_three_kithkin_that_let_it_fly() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Cloudgoat Ranger");
    let bear = put(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, c, first);
    let k = tokens(&g, 0, "Kithkin Soldier");
    assert_eq!(k.len(), 3);
    assert_eq!((g.power(k[0]), g.toughness(k[0])), (1, 1));
    assert_eq!(g.def_of(k[0]).colors, [true, false, false, false, false]);
    let l = g.legal_actions();
    assert!(!l.contains(&Action::ActivateWith(c, 0, bear)) && !l.contains(&Action::ActivateWith(c, 0, c)));
    act(&mut g, Action::ActivateWith(c, 0, k[0]));
    settle(&mut g);
    assert!(k.iter().all(|&x| g.obj(x).tapped) && !g.obj(bear).tapped);
    assert_eq!((g.power(c), g.toughness(c)), (5, 3));
    assert!(g.keywords(c).has(Keywords::FLYING));
    assert!(!g
        .legal_actions()
        .iter()
        .any(|a| matches!(a, Action::ActivateWith(x, 0, _) if *x == c)));
    next_turn(&mut g);
    assert_eq!(g.power(c), 3);
    assert!(!g.keywords(c).has(Keywords::FLYING));
}

#[test]
fn aquastrand_spider_grafts_and_gives_reach_to_creatures_with_counters() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Aquastrand Spider");
    cast_with(&mut g, s, first);
    assert_eq!((g.obj(s).counters, g.power(s)), (2, 2));
    let bear = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bear, yes_or_first);
    assert_eq!(
        (g.obj(bear).counters, g.obj(s).counters),
        (1, 1),
        "graft moved one"
    );
    let elves = hand(&mut g, 0, "Llanowar Elves");
    cast_with(&mut g, elves, no_or_first);
    assert_eq!((g.obj(elves).counters, g.obj(s).counters), (0, 1), "you may");
    act(&mut g, Action::Activate(s, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&bear) && offered.contains(&s) && !offered.contains(&elves));
    run(&mut g, pick(vec![on(bear)]));
    assert!(g.keywords(bear).has(Keywords::REACH) && !g.keywords(s).has(Keywords::REACH));
}
