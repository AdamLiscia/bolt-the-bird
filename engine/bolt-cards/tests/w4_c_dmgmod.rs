//! Push 4 core piece dmgmod. Scripts in src/scripts/w4_c_dmgmod.rs. Helpers copied from tests/w3_s18.rs (a83faff7).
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

/// Seat 0's next attack: `attackers` at seat `q`, each blocked as in `blocks` (blocker, attacker), then
/// on to the second main phase. Triggers and decisions are answered with `f`.
fn fight(
    g: &mut Game,
    q: usize,
    attackers: &[ObjId],
    blocks: &[(ObjId, ObjId)],
    mut f: impl FnMut(&Game) -> Action,
) {
    declare(g, q, attackers);
    let mut left = blocks.to_vec();
    let mut guard = 0;
    while g.step != Step::Main2 || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => match left.pop() {
                Some((blocker, attacker)) => Action::Block { blocker, attacker },
                None => Action::FinishBlocks,
            },
            _ => f(g),
        };
        act(g, a);
    }
    assert!(left.is_empty(), "every block was made");
}

fn declare(g: &mut Game, q: usize, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        let at = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, at);
    }
    act(g, Action::FinishAttacks);
}

/// `p` casts Lightning Bolt at `t`: the active player, with an empty stack.
fn bolt(g: &mut Game, p: usize, t: Target) {
    let card = hand(g, p, "Lightning Bolt");
    cast_with(g, card, pick(vec![t]));
}

/// The life seat `p` loses to `f`.
fn lost(g: &mut Game, p: usize, f: impl FnOnce(&mut Game)) -> i32 {
    let before = g.players[p].life;
    f(g);
    before - g.players[p].life
}

fn equip_to(g: &mut Game, gear: ObjId, on: ObjId) {
    act(g, Action::Activate(gear, 0));
    run(g, pick(vec![obj(on)]));
    let zcc = g.obj(on).zcc;
    assert_eq!(g.obj(gear).attached_to, Some((on, zcc)));
}

fn alive(g: &Game, id: ObjId) -> bool {
    g.obj(id).zone == Zone::Battlefield
}

#[test]
fn every_lane_w4_c_dmgmod_card_is_supported() {
    // Parked:
    // Bonecrusher Giant // Stomp: [needs:keyword-trigger] trigger "Whenever this creature becomes the target of a spell, it deals 2 damage to that spell's controller": a When fired once per spell (any player's, not abilities) with that spell's controller in the item's `about`, from lane F's w3cf_targeted hook (branch core-w3-f, called in ward_check; today it fires only valiant, for the creature's own controller), and damage to `about`. When::BecomesTargetOfSpell passes neither the spell nor its controller. Ready: Stomp's "Damage can't be prevented this turn" is Effect::LaneW4cDmgmod(W4cDmgmodEffect::DamageCantBePreventedThisTurn), and the Adventure half works as `omen` with `adventure`.
    for name in bolt_cards::scripts::W4_C_DMGMOD_SCRIPTED {
        supported(name);
    }
}

#[test]
fn mechanized_warfare_adds_one_for_red_or_artifact_sources() {
    for n in [2, 4] {
        let q = n / 2; // four seats: not next to seat 0
        let mut g = multi(n);
        put(&mut g, 0, "Mechanized Warfare");
        let before = life(&g);
        bolt(&mut g, 0, Target::Player(q));
        let mut want = before.clone();
        want[q] -= 4;
        assert_eq!(life(&g), want, "a red instant, that opponent only");
        assert_eq!(lost(&mut g, 0, |g| bolt(g, 0, Target::Player(0))), 3, "not you");
        let angel = put(&mut g, q, "Serra Angel");
        bolt(&mut g, 0, obj(angel));
        assert!(!alive(&g, angel), "3 + 1 on a 4/4 an opponent controls");
        let (memnite, bear) = (put(&mut g, 0, "Memnite"), put(&mut g, 0, "Grizzly Bears"));
        let dealt = lost(&mut g, q, |g| fight(g, q, &[memnite, bear], &[], first));
        assert_eq!(dealt, 2 + 2, "the artifact creature's 1 + 1, the green one's 2");
    }
}

#[test]
fn tor_wauki_adds_one_to_other_sources_noncombat_damage() {
    let mut g = game2();
    let tor = put(&mut g, 0, "Tor Wauki the Younger");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let before = life(&g);
    bolt(&mut g, 0, Target::Player(1));
    // The trigger is Tor Wauki's own damage (2, with lifelink); the Bolt is another source.
    assert_eq!(life(&g), [before[0] + 2, before[1] - 2 - 4]);
    let dealt = lost(&mut g, 1, |g| fight(g, 1, &[tor, bear], &[], first));
    assert_eq!(dealt, 5, "combat damage isn't changed");
}

#[test]
fn angraths_marauders_double_combat_and_commander_damage() {
    let mut g = game2();
    let marauders = put(&mut g, 0, "Angrath's Marauders");
    let angel = put(&mut g, 0, "Serra Angel");
    g.commanders[0] = Some(angel);
    assert_eq!(lost(&mut g, 1, |g| bolt(g, 0, Target::Player(1))), 6);
    assert_eq!(lost(&mut g, 0, |g| bolt(g, 0, Target::Player(0))), 6, "anyone");
    let dealt = lost(&mut g, 1, |g| fight(g, 1, &[marauders, angel], &[], first));
    assert_eq!(dealt, 16);
    assert_eq!(g.commander_damage[1], 8, "the commander's doubled damage");
}

#[test]
fn a_raised_hit_triggers_for_the_damage_dealt() {
    // Necropolis Regent: "Whenever a creature you control deals combat damage to a player, put that
    // many +1/+1 counters on it."
    let mut g = game2();
    put(&mut g, 0, "Angrath's Marauders");
    put(&mut g, 0, "Necropolis Regent");
    let bear = put(&mut g, 0, "Grizzly Bears");
    fight(&mut g, 1, &[bear], &[], first);
    assert_eq!(g.obj(bear).counters, 4);
}

#[test]
fn fog_bank_takes_and_deals_no_combat_damage() {
    let mut g = game2();
    let dreadmaw = put(&mut g, 0, "Colossal Dreadmaw"); // 6/6 trample
    let bank = put(&mut g, 1, "Fog Bank");
    let dealt = lost(&mut g, 1, |g| {
        fight(g, 1, &[dreadmaw], &[(bank, dreadmaw)], first)
    });
    assert_eq!(dealt, 4, "lethal damage was still assigned to the Wall");
    assert!(alive(&g, bank));
    assert_eq!(g.obj(bank).damage, 0);
    bolt(&mut g, 0, obj(bank));
    assert!(!alive(&g, bank), "noncombat damage");
}

#[test]
fn lightning_staggers_the_player_it_hit_until_your_next_turn() {
    for n in [2, 4] {
        let q = n / 2;
        let mut g = multi(n);
        let lightning = put(&mut g, 0, "Lightning, Army of One");
        let bear = put(&mut g, 0, "Grizzly Bears");
        // First strike: the trigger resolves before the Bears' damage.
        let dealt = lost(&mut g, q, |g| fight(g, q, &[lightning, bear], &[], first));
        assert_eq!(dealt, 3 + 4);
        assert_eq!(lost(&mut g, q, |g| bolt(g, 0, Target::Player(q))), 6);
        let angel = put(&mut g, q, "Serra Angel");
        bolt(&mut g, 0, obj(angel));
        assert!(!alive(&g, angel), "a permanent that player controls");
        assert_eq!(lost(&mut g, 0, |g| bolt(g, 0, Target::Player(0))), 3);
        if n > 2 {
            assert_eq!(
                lost(&mut g, 1, |g| bolt(g, 0, Target::Player(1))),
                3,
                "not seat 1"
            );
            assert_eq!(
                lost(&mut g, 3, |g| bolt(g, 0, Target::Player(3))),
                3,
                "not seat 3"
            );
        }
        // Still so on that player's turn, from a source of theirs too; not on your next turn.
        let turn = g.turn;
        turn_of(&mut g, turn + q as u32, q);
        assert_eq!(lost(&mut g, q, |g| bolt(g, q, Target::Player(q))), 6);
        turn_of(&mut g, turn + n as u32, 0);
        assert_eq!(lost(&mut g, q, |g| bolt(g, 0, Target::Player(q))), 3);
    }
}

#[test]
fn lightnings_trigger_remembers_the_player_after_lightning_dies() {
    let mut g = multi(4);
    let lightning = put(&mut g, 0, "Lightning, Army of One");
    let kill = hand(&mut g, 0, "Lightning Bolt");
    declare(&mut g, 2, &[lightning]);
    advance(&mut g, |g| !g.items.is_empty());
    act(&mut g, Action::Cast(kill));
    run(&mut g, pick(vec![obj(lightning)]));
    assert!(!alive(&g, lightning));
    assert_eq!(lost(&mut g, 2, |g| bolt(g, 0, Target::Player(2))), 6);
    assert_eq!(lost(&mut g, 1, |g| bolt(g, 0, Target::Player(1))), 3);
}

#[test]
fn inquisitors_flail_doubles_both_ways_in_combat() {
    let mut g = game2();
    let flail = put(&mut g, 0, "Inquisitor's Flail");
    let angel = put(&mut g, 0, "Serra Angel");
    let bear = put(&mut g, 0, "Grizzly Bears");
    equip_to(&mut g, flail, angel);
    let dealt = lost(&mut g, 1, |g| fight(g, 1, &[angel, bear], &[], first));
    assert_eq!(dealt, 8 + 2);
    bolt(&mut g, 0, obj(angel));
    assert!(alive(&g, angel), "noncombat damage isn't doubled");

    let mut g = game2();
    let flail = put(&mut g, 0, "Inquisitor's Flail");
    let dreadmaw = put(&mut g, 0, "Colossal Dreadmaw");
    let blocker = put(&mut g, 1, "Serra Angel"); // 4 damage, doubled: more than 6
    equip_to(&mut g, flail, dreadmaw);
    let dealt = lost(&mut g, 1, |g| {
        fight(g, 1, &[dreadmaw], &[(blocker, dreadmaw)], first)
    });
    assert_eq!(dealt, 4, "4 of the 6 assigned to the Angel; the other 2 doubled");
    assert!(!alive(&g, dreadmaw) && !alive(&g, blocker));
}

#[test]
fn old_fat_spider_cant_see_me_lasts_while_the_saga_does() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let saga = hand(&mut g, 0, "Old Fat Spider Can't See Me");
    cast_with(&mut g, saga, |g| {
        assert_eq!(object_targets(g), [mine], "a creature you control");
        Action::Target(obj(mine))
    });
    assert!(g.keywords(mine).has(Keywords::HEXPROOF));
    let picks_angel = |g: &mut Game, turn: u32| {
        advance(g, |g| {
            g.turn == turn && matches!(g.pending, Pending::ChooseTarget(_))
        });
        act(g, Action::Target(obj(angel)));
        turn_of(g, turn, 0);
    };
    picks_angel(&mut g, 5);
    let hits_me = |g: &mut Game, turn: u32| {
        turn_of(g, turn, 1);
        lost(g, 0, |g| fight(g, 0, &[angel], &[], first))
    };
    assert_eq!(hits_me(&mut g, 6), 0);
    let cards = g.players[0].hand.len();
    turn_of(&mut g, 7, 0);
    assert_eq!(
        g.players[0].hand.len(),
        cards + 2,
        "the draw step and chapter III"
    );
    assert!(alive(&g, saga) && g.keywords(mine).has(Keywords::HEXPROOF));
    assert_eq!(hits_me(&mut g, 8), 0);
    turn_of(&mut g, 9, 0);
    assert!(!alive(&g, saga), "sacrificed after chapter IV");
    assert!(!g.keywords(mine).has(Keywords::HEXPROOF));
    assert_eq!(hits_me(&mut g, 10), 4);
}

#[test]
fn the_wanderer_prevents_noncombat_damage_to_you_and_your_others() {
    for n in [2, 4] {
        let mut g = multi(n);
        let wanderer = put(&mut g, 0, "The Wanderer");
        g.objects[wanderer.0 as usize].loyalty = 5;
        let bear = put(&mut g, 0, "Grizzly Bears");
        assert_eq!(lost(&mut g, 0, |g| bolt(g, 0, Target::Player(0))), 0);
        bolt(&mut g, 0, obj(bear));
        assert!(alive(&g, bear));
        assert_eq!(lost(&mut g, n / 2, |g| bolt(g, 0, Target::Player(n / 2))), 3);
        let (angel, small) = (put(&mut g, 1, "Serra Angel"), put(&mut g, 1, "Grizzly Bears"));
        act(&mut g, Action::Loyalty(wanderer, 0));
        run(&mut g, |g| {
            assert_eq!(object_targets(g), [angel], "power 4 or greater, not {small:?}");
            Action::Target(obj(angel))
        });
        assert_eq!(g.obj(angel).zone, Zone::Exile);
        assert_eq!(g.obj(wanderer).loyalty, 3);
        bolt(&mut g, 0, obj(wanderer));
        assert!(!alive(&g, wanderer), "it doesn't protect itself");
        // Gone: no more prevention.
        assert_eq!(lost(&mut g, 0, |g| bolt(g, 0, Target::Player(0))), 3);
    }
}

#[test]
fn temple_altisaur_lets_one_damage_through() {
    let mut g = game2();
    let altisaur = put(&mut g, 0, "Temple Altisaur");
    let dreadmaw = put(&mut g, 0, "Colossal Dreadmaw");
    bolt(&mut g, 0, obj(dreadmaw));
    assert_eq!(g.obj(dreadmaw).damage, 1);
    let blocker = put(&mut g, 1, "Serra Angel");
    fight(&mut g, 1, &[dreadmaw], &[(blocker, dreadmaw)], first);
    assert_eq!(g.obj(dreadmaw).damage, 2, "combat damage, too");
    bolt(&mut g, 0, obj(altisaur));
    assert_eq!(g.obj(altisaur).damage, 3, "\"another Dinosaur\"");
}

#[test]
fn everlasting_torment_withers_and_stops_prevention_and_life_gain() {
    let mut g = game2();
    put(&mut g, 1, "Everlasting Torment");
    put(&mut g, 1, "The Wanderer");
    let angel = put(&mut g, 1, "Serra Angel");
    bolt(&mut g, 0, obj(angel));
    let o = g.obj(angel);
    assert_eq!(
        (o.damage, o.counters),
        (0, -3),
        "not prevented, and as -1/-1 counters"
    );
    assert_eq!((g.power(angel), g.toughness(angel)), (1, 1));
    let lightning = put(&mut g, 0, "Lightning, Army of One"); // lifelink
    let gained = -lost(&mut g, 0, |g| fight(g, 1, &[lightning], &[], first));
    assert_eq!(gained, 0);
}

#[test]
fn uncivil_unrest_gives_riot_and_doubles_counted_creatures() {
    let mut g = game2();
    put(&mut g, 0, "Uncivil Unrest");
    let plain = put(&mut g, 0, "Savannah Lions"); // no counter: it was already there
    let bear = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bear));
    advance(&mut g, |g| matches!(g.decision, Some(Decision::Riot { .. })));
    act(&mut g, Action::Mode(0));
    assert_eq!(g.obj(bear).counters, 1);
    g.objects[bear.0 as usize].since_turn = 0;
    let own = g.power(plain);
    let dealt = lost(&mut g, 1, |g| fight(g, 1, &[plain, bear], &[], first));
    assert_eq!(dealt, own + 6, "3 doubled");
}

#[test]
fn thor_adds_one_to_your_other_sources() {
    for n in [2, 4] {
        let q = n / 2;
        let mut g = multi(n);
        let thor = put(&mut g, 0, "Thor, Asgard's Avenger");
        let bear = put(&mut g, 0, "Grizzly Bears");
        assert_eq!(lost(&mut g, q, |g| bolt(g, 0, Target::Player(q))), 4);
        assert_eq!(lost(&mut g, 0, |g| bolt(g, 0, Target::Player(0))), 3);
        let before = life(&g);
        fight(&mut g, q, &[thor, bear], &[], first);
        let mut want = before;
        want[q] -= 4 + 3;
        assert_eq!(life(&g), want, "not Thor's own damage");
    }
}

#[test]
fn felothar_attacks_with_walls_and_trades_creatures_for_cards() {
    let mut g = game2();
    let felothar = put(&mut g, 0, "Felothar the Steadfast");
    let wall = put(&mut g, 0, "Wall of Omens"); // 0/4 defender
    let dealt = lost(&mut g, 1, |g| fight(g, 1, &[wall], &[], first));
    assert_eq!(dealt, 4);
    let (dreadmaw, cards) = (put(&mut g, 0, "Savannah Lions"), g.players[0].hand.len());
    let (power, toughness) = (g.power(dreadmaw) as usize, g.toughness(dreadmaw) as usize);
    let keep = hand(&mut g, 0, "Forest");
    hand(&mut g, 0, "Island");
    let legal = g.legal_actions();
    assert!(
        !legal.contains(&Action::ActivateWith(felothar, 0, felothar)),
        "another creature"
    );
    act(&mut g, Action::ActivateWith(felothar, 0, dreadmaw));
    let mut discarded = 0;
    run(&mut g, |g| {
        let a = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::Discard(c) if *c != keep))
            .expect("the player picks the card");
        discarded += 1;
        a
    });
    assert_eq!(discarded, power);
    assert_eq!(g.players[0].hand.len(), cards + 2 + toughness - power);
    assert_eq!(g.obj(keep).zone, Zone::Hand);
}

#[test]
fn felothar_with_a_powerless_creature_discards_nothing() {
    let mut g = game2();
    let felothar = put(&mut g, 0, "Felothar the Steadfast");
    let wall = put(&mut g, 0, "Wall of Omens");
    let cards = g.players[0].hand.len();
    act(&mut g, Action::ActivateWith(felothar, 0, wall));
    run(&mut g, |g| panic!("asked {:?}", g.decision));
    assert_eq!(g.players[0].hand.len(), cards + 4);
}

#[test]
fn panther_habit_turns_damage_into_counters() {
    let mut g = game2();
    let habit = put(&mut g, 0, "Panther Habit");
    let bear = put(&mut g, 0, "Grizzly Bears");
    equip_to(&mut g, habit, bear);
    bolt(&mut g, 0, obj(bear));
    assert_eq!((g.obj(bear).counters, g.obj(bear).damage), (3, 0));
    let angel = put(&mut g, 1, "Serra Angel");
    fight(&mut g, 1, &[bear], &[(angel, bear)], first);
    assert_eq!((g.obj(bear).counters, g.obj(bear).damage), (7, 0));
    assert!(!alive(&g, angel), "5 damage");
}

#[test]
fn obosh_doubles_sources_with_an_odd_mana_value() {
    let mut g = game2();
    let obosh = put(&mut g, 0, "Obosh, the Preypiercer"); // 5
    let bear = put(&mut g, 0, "Grizzly Bears"); // 2
    let memnite = put(&mut g, 0, "Memnite"); // 0
    assert_eq!(
        lost(&mut g, 1, |g| bolt(g, 0, Target::Player(1))),
        6,
        "mana value 1"
    );
    let dealt = lost(&mut g, 1, |g| fight(g, 1, &[obosh, bear, memnite], &[], first));
    assert_eq!(dealt, 6 + 2 + 1);
}

#[test]
fn indomitable_might_lets_the_creatures_controller_choose() {
    for (n, yes) in [(2, true), (2, false), (4, true)] {
        let q = n / 2;
        let mut g = multi(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let wall = put(&mut g, q, "Wall of Omens");
        let might = hand(&mut g, 0, "Indomitable Might");
        cast_with(&mut g, might, pick(vec![obj(bear)]));
        assert_eq!((g.power(bear), g.toughness(bear)), (5, 5));
        if n > 2 {
            g.objects[might.0 as usize].controller = 3; // the choice isn't the Aura's controller's
        }
        let mut asked = 0;
        let dealt = lost(&mut g, q, |g| {
            fight(g, q, &[bear], &[(wall, bear)], |g| {
                assert_eq!(g.pending, Pending::Decide(0));
                assert_eq!(g.legal_actions(), [Action::Yes, Action::No]);
                asked += 1;
                if yes {
                    Action::Yes
                } else {
                    Action::No
                }
            })
        });
        assert_eq!(asked, 1);
        assert_eq!(dealt, if yes { 5 } else { 0 });
        assert_eq!(alive(&g, wall), yes);
    }
}

#[test]
fn indomitable_might_has_flash_and_asks_nothing_unblocked() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let might = hand(&mut g, 0, "Indomitable Might");
    declare(&mut g, 1, &[bear]);
    advance(&mut g, |g| matches!(g.pending, Pending::Priority(0)));
    cast_with(&mut g, might, pick(vec![obj(bear)]));
    let dealt = lost(&mut g, 1, |g| {
        advance(g, |g| {
            assert!(!matches!(
                g.decision,
                Some(Decision::AssignAsThoughUnblocked { .. })
            ));
            g.step == Step::Main2
        })
    });
    assert_eq!(dealt, 5);
}

// ---------------------------------------------------------------- after the review

/// Puts `gear` onto `on` without paying.
fn wear(g: &mut Game, gear: ObjId, on: ObjId) {
    let zcc = g.obj(on).zcc;
    g.objects[gear.0 as usize].attached_to = Some((on, zcc));
}

#[test]
#[ignore = "deathtouch without marked damage comes with core-w4-bugs3 (CR 704.5h); not ignored once it's merged"]
fn deathtouch_still_kills_under_everlasting_torment() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, n - 1, "Everlasting Torment");
        let rats = put(&mut g, 0, "Typhoid Rats");
        let angel = put(&mut g, 1, "Serra Angel");
        fight(&mut g, 1, &[rats], &[(angel, rats)], first);
        assert!(!alive(&g, angel), "{n} seats");
    }
}

#[test]
fn a_dragon_dealt_damage_under_everlasting_torment_triggers_once() {
    let mut g = game2();
    put(&mut g, 1, "Everlasting Torment");
    let dragon = put(&mut g, 0, "Wrathful Red Dragon");
    let dealt = lost(&mut g, 1, |g| {
        let card = hand(g, 0, "Lightning Bolt");
        cast_with(g, card, |g| {
            // The Bolt can target the Dragon; its own trigger can't.
            let l = g.legal_actions();
            let to = Action::Target(obj(dragon));
            if l.contains(&to) {
                to
            } else {
                pick(vec![Target::Player(1)])(g)
            }
        });
    });
    assert_eq!(dealt, 3, "one trigger for the 3 damage");
    assert_eq!(g.obj(dragon).counters, -3);
}

#[test]
fn was_dealt_damage_this_turn_under_everlasting_torment() {
    let mut g = game2();
    put(&mut g, 1, "Everlasting Torment");
    let (angel, other) = (put(&mut g, 1, "Serra Angel"), put(&mut g, 1, "Colossal Dreadmaw"));
    bolt(&mut g, 0, obj(angel));
    assert_eq!((g.obj(angel).damage, g.obj(angel).counters), (0, -3));
    let avenged = hand(&mut g, 0, "Mirrodin Avenged");
    cast_with(&mut g, avenged, |g| {
        assert_eq!(object_targets(g), [angel], "not {other:?}");
        Action::Target(obj(angel))
    });
    assert!(!alive(&g, angel));
}

#[test]
fn excess_damage_under_everlasting_torment() {
    for with in [false, true] {
        // Rhino's Rampage: 3 power against 2 toughness, then against 4.
        for (theirs, excess) in [("Grizzly Bears", true), ("Serra Angel", false)] {
            let mut g = game2();
            if with {
                put(&mut g, 1, "Everlasting Torment");
            }
            let bear = put(&mut g, 0, "Grizzly Bears");
            let (foe, ring) = (put(&mut g, 1, theirs), put(&mut g, 1, "Sol Ring"));
            let card = hand(&mut g, 0, "Rhino's Rampage");
            cast_with(&mut g, card, pick(vec![obj(bear), obj(foe), obj(ring)]));
            assert_eq!(!alive(&g, ring), excess, "{theirs}, Torment: {with}");
        }
        // Rith: 3 damage to a 2/2, then to a 4/4.
        for (theirs, excess) in [("Grizzly Bears", true), ("Serra Angel", false)] {
            let mut g = game2();
            if with {
                put(&mut g, 1, "Everlasting Torment");
            }
            put(&mut g, 0, "Rith, Liberated Primeval");
            let foe = put(&mut g, 1, theirs);
            bolt(&mut g, 0, obj(foe));
            advance(&mut g, |g| g.turn > 3);
            let dragons = tokens(&g, 0, "Dragon").len();
            assert_eq!(dragons, usize::from(excess), "{theirs}, Torment: {with}");
        }
    }
}

#[test]
fn excess_damage_counts_what_was_dealt() {
    for (help, goblins) in [
        (None, 1),
        (Some("Angrath's Marauders"), 4), // 6 damage
        (Some("Everlasting Torment"), 1),
    ] {
        let mut g = game2();
        if let Some(name) = help {
            put(&mut g, 0, name);
        }
        let bear = put(&mut g, 1, "Grizzly Bears");
        let card = hand(&mut g, 0, "Goblin Negotiation");
        act(&mut g, Action::CastX(card, 3));
        run(&mut g, pick(vec![obj(bear)]));
        assert_eq!(tokens(&g, 0, "Goblin").len(), goblins, "{help:?}");
    }
}

#[test]
fn an_emblems_damage_has_no_color_and_no_mana_value() {
    for (thor, each) in [(false, (7, 1)), (true, (8, 2))] {
        let mut g = game2();
        let chandra = put(&mut g, 0, "Chandra, Dressed to Kill"); // red, mana value 3
        g.objects[chandra.0 as usize].loyalty = 8;
        act(&mut g, Action::Loyalty(chandra, 2));
        settle(&mut g);
        assert_eq!(g.emblems.len(), 1);
        put(&mut g, 0, "Mechanized Warfare");
        put(&mut g, 0, "Obosh, the Preypiercer");
        if thor {
            put(&mut g, 0, "Thor, Asgard's Avenger"); // any source of yours
        }
        let dealt = lost(&mut g, 1, |g| bolt(g, 0, Target::Player(1)));
        assert_eq!(
            dealt,
            each.0 + each.1,
            "the Bolt's {}, the emblem's {}",
            each.0,
            each.1
        );
    }
}

#[test]
fn panther_habit_gives_the_most_counters() {
    let mut g = game2();
    put(&mut g, 0, "Angrath's Marauders");
    put(&mut g, 0, "Thor, Asgard's Avenger");
    let (habit, bear) = (put(&mut g, 1, "Panther Habit"), put(&mut g, 1, "Grizzly Bears"));
    wear(&mut g, habit, bear);
    bolt(&mut g, 0, obj(bear));
    assert_eq!((g.obj(bear).counters, g.obj(bear).damage), (8, 0), "(3 + 1) * 2");
}

#[test]
fn panther_habit_beside_an_older_prevention_effect() {
    let mut g = game2();
    let (habit, bear) = (put(&mut g, 0, "Panther Habit"), put(&mut g, 0, "Grizzly Bears"));
    wear(&mut g, habit, bear);
    let frog = put(&mut g, 0, "Spore Frog");
    act(&mut g, Action::Activate(frog, 0));
    settle(&mut g);
    let angel = put(&mut g, 1, "Serra Angel");
    fight(&mut g, 1, &[bear], &[(angel, bear)], first);
    assert_eq!((g.obj(bear).counters, g.obj(bear).damage), (4, 0));
    assert_eq!(g.obj(angel).damage, 0, "the Frog still stops the rest");
}

#[test]
fn old_fat_spider_cant_see_me_ends_as_the_saga_phases_out() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let saga = hand(&mut g, 0, "Old Fat Spider Can't See Me");
    cast_with(&mut g, saga, pick(vec![obj(mine)]));
    assert!(g.keywords(mine).has(Keywords::HEXPROOF));
    let away = hand(&mut g, 0, "Teferi's Protection");
    cast_with(&mut g, away, first);
    assert!(g.phased_out_now(saga) && g.phased_out_now(mine));
    turn_of(&mut g, 5, 0);
    assert!(!g.phased_out_now(saga) && alive(&g, saga));
    assert!(
        !g.keywords(mine).has(Keywords::HEXPROOF),
        "it ended as the Saga phased out"
    );
}

#[test]
fn a_blinked_creatures_ability_deals_damage_as_the_creature_it_was() {
    // Uncivil Unrest: only the one with a +1/+1 counter deals double. The new object gets the other
    // choice for riot.
    for (had, dealt) in [(true, 2), (false, 1)] {
        let mut g = game2();
        put(&mut g, 0, "Uncivil Unrest");
        let shooter = put(&mut g, 0, "Goblin Sharpshooter");
        g.objects[shooter.0 as usize].counters = i32::from(had);
        let before = g.players[1].life;
        act(&mut g, Action::Activate(shooter, 0));
        while g.pending != Pending::Priority(0) {
            let a = pick(vec![Target::Player(1)])(&g);
            act(&mut g, a);
        }
        assert_eq!(g.items.len(), 1, "on the stack");
        let card = hand(&mut g, 0, "Cloudshift");
        cast_with(&mut g, card, |g| match g.decision {
            Some(Decision::Riot { .. }) => Action::Mode(if had { 1 } else { 0 }),
            _ => pick(vec![obj(shooter)])(g),
        });
        assert_eq!(g.obj(shooter).counters, i32::from(!had), "a new object");
        assert_eq!(before - g.players[1].life, dealt);
    }
}
