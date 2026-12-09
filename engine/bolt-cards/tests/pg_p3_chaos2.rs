//! Lane PC: Adam's Chaos deck (NL 44, Yidris), the cards lane PB parked (scripts/pg_p3_chaos2.rs;
//! engine pieces in game/lp_pc.rs).
#![allow(dead_code)]

mod common;

use bolt_cards::set;
use bolt_core::game::{Chosen, LpPbWhy};
use bolt_core::{Action, CommanderOptions, Decision, Game, ObjId, Pending, Step, Target, Zone};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each) at seat 0's first main phase on
/// turn 3, 5 of each basic land per seat; nothing is auto-passed. Libraries are Plains.
fn table_seeded(n: usize, multi_combat: bool, seed: u64) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = vec![&plains; n];
    let cmds = [
        cid("Bello, Bard of the Brambles"),
        cid("Ms. Bumbleflower"),
        cid("Glarb, Calamity's Augur"),
        cid("Kaalia of the Vast"),
    ];
    let cm: Vec<&[usize]> = cmds[..n].iter().map(std::slice::from_ref).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; bolt_core::game::MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cm, options, seed, 0);
    g.auto_pass = false;
    g.multi_combat = multi_combat;
    for p in 0..n {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..5 {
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

fn table_n(n: usize, multi_combat: bool) -> Game {
    table_seeded(n, multi_combat, 7)
}

fn table() -> Game {
    table_n(2, false)
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[c.0 as usize].since_turn = 0; // no summoning sickness
    c
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn grave(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

/// Plays on until the stack is empty and nothing is being asked, answering with `f`.
fn settle(g: &mut Game, f: &mut dyn FnMut(&Game) -> Action) {
    for _ in 0..500 {
        let asking = matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_));
        if g.items.is_empty() && g.triggered.is_empty() && !asking {
            return;
        }
        let a = if asking { f(g) } else { Action::PassPriority };
        act(g, a);
    }
    panic!("didn't settle: {:?} {:?}", g.pending, g.decision);
}

/// Casts `c` (with `a`), then settles answering with `f`.
fn cast_with(g: &mut Game, a: Action, f: &mut dyn FnMut(&Game) -> Action) {
    act(g, a);
    settle(g, f);
}

/// Passes (no attacks or blocks, first answer to anything else) until `done`.
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..3000 {
        if done(g) {
            return;
        }
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    panic!("never got there: {:?} {:?}", g.pending, g.decision);
}

fn tap_all_creatures(g: &mut Game) {
    for c in g.battlefield.clone() {
        if g.types_of(c).creature {
            g.objects[c.0 as usize].tapped = true;
        }
    }
}

/// To seat 0's declare-attackers (combat-lite at more seats: attacking `target`).
fn to_attacks(g: &mut Game, target: usize) {
    for _ in 0..50 {
        match (&g.pending, &g.decision) {
            (Pending::DeclareAttackers(_), _) => return,
            (Pending::Decide(_), Some(Decision::ChooseOpponent { .. })) => {
                act(g, Action::ChoosePlayer(target));
            }
            (Pending::Priority(_), _) => {
                act(g, Action::PassPriority);
            }
            _ => panic!("before attacks: {:?} {:?}", g.pending, g.decision),
        }
    }
    panic!("no attack step");
}

fn can_attack(g: &Game, c: ObjId) -> bool {
    g.legal_actions()
        .iter()
        .any(|a| matches!(a, Action::Attack(x) | Action::AttackPlayer(x, _) if *x == c))
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&c| g.is_token(c) && g.def_of(c).name == name)
        .collect()
}

/// Taps every land `p` controls except the first `keep` of each named basic.
fn leave_untapped(g: &mut Game, p: usize, keep: &[(&str, usize)]) {
    let mut left: Vec<(String, usize)> = keep.iter().map(|&(n, k)| (n.to_string(), k)).collect();
    for c in g.battlefield.clone() {
        if g.obj(c).controller != p || !g.types_of(c).land {
            continue;
        }
        let name = g.def_of(c).name.clone();
        let tap = match left.iter_mut().find(|e| e.0 == name && e.1 > 0) {
            Some(e) => {
                e.1 -= 1;
                false
            }
            None => true,
        };
        g.objects[c.0 as usize].tapped = tap;
    }
}

/// `p`'s turn `turn`, at its first main phase (answering anything with the first option).
fn turn_of(g: &mut Game, turn: u32, p: usize) {
    g.start_turn(turn, p);
    advance(g, |g| {
        g.step == Step::Main1 && g.active == p && g.items.is_empty()
    });
}

#[test]
fn every_pg_p3_chaos2_card_is_supported() {
    for &name in bolt_cards::scripts::PG_P3_CHAOS2_SCRIPTED {
        assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
    }
}

// ---- random ----

/// Player 0 Bolts player 1 with Grip of Chaos out, in a game seeded `k`: the Bolt's
/// target once Grip's trigger has resolved.
fn grip_bolt(k: usize) -> Chosen {
    let mut g = table_seeded(2, false, k as u64);
    put(&mut g, 0, "Grip of Chaos");
    put(&mut g, 1, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    // The Bolt, with Grip's trigger waiting to go on the stack above it.
    advance(&mut g, |g| g.items.len() == 2);
    assert_eq!(
        g.items[1].source,
        g.battlefield
            .iter()
            .copied()
            .find(|&x| g.def_of(x).name == "Grip of Chaos")
            .unwrap()
    );
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert_eq!(
        g.items.len(),
        1,
        "the trigger resolved; its own entry has no target, so no loop"
    );
    g.items[0].targets[0]
}

#[test]
fn grip_of_chaos_reselects_a_single_target_at_random() {
    let picks: Vec<Chosen> = (0..24).map(grip_bolt).collect();
    for want in [Chosen::Player(0), Chosen::Player(1)] {
        assert!(picks.contains(&want), "{want:?} never came up: {picks:?}");
    }
    assert!(
        picks.iter().any(|c| matches!(c, Chosen::Object(..))),
        "the Bears too"
    );
    // A spell with no target doesn't trigger it.
    let mut g = table();
    put(&mut g, 0, "Grip of Chaos");
    let c = hand(&mut g, 0, "Night's Whisper");
    act(&mut g, Action::Cast(c));
    assert!(g.triggered.is_empty());
}

/// Risky Move under player 0's control as player 1's turn begins.
fn risky(k: usize) -> (Game, ObjId, ObjId) {
    let mut g = table_seeded(2, false, k as u64);
    let rm = put(&mut g, 0, "Risky Move");
    let bear = put(&mut g, 1, "Grizzly Bears");
    g.start_turn(4, 1);
    advance(&mut g, |g| g.step == Step::Main1);
    (g, rm, bear)
}

#[test]
fn risky_move_changes_hands_each_upkeep_and_flips_for_a_creature() {
    let mut kept = 0;
    let mut lost = 0;
    for k in 0..16 {
        let (g, rm, bear) = risky(k);
        assert_eq!(g.obj(rm).controller, 1, "the upkeep player gains control");
        match g.obj(bear).controller {
            1 => kept += 1,
            0 => lost += 1,
            q => panic!("{q}"),
        }
    }
    assert!(kept > 0 && lost > 0, "a coin: {kept} kept, {lost} lost");
}

#[test]
fn risky_move_asks_its_new_controller_to_choose_one_of_their_creatures() {
    let mut g = table();
    let rm = put(&mut g, 0, "Risky Move");
    let bear = put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 0, "Savannah Lions");
    g.start_turn(4, 1);
    advance(&mut g, |g| matches!(g.decision, Some(Decision::PickOneOf { .. })));
    assert_eq!(g.pending, Pending::Decide(1));
    assert_eq!(g.legal_actions(), vec![Action::Pick(bear)]);
    assert_eq!(g.obj(rm).controller, 1);
}

#[test]
fn risky_move_triggers_on_any_gain_of_control_from_another_player() {
    // Any control setter (here a bare one, as a steal effect would be): the new controller's
    // "When you gain control of this enchantment from another player" (CR 603.2).
    let mut g = table();
    let rm = put(&mut g, 0, "Risky Move");
    put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 0, "Savannah Lions");
    act(&mut g, Action::PassPriority); // seen under seat 0
    g.objects[rm.0 as usize].controller = 1;
    assert_eq!(risky_asks(&mut g), vec![1], "seat 1 picks one of its creatures");
    // Back to seat 0 (another player): it triggers again, for seat 0.
    g.objects[rm.0 as usize].controller = 0;
    assert_eq!(risky_asks(&mut g), vec![0]);
    // Its own upkeep hand-off fires it once, not twice (hook and sweep agree).
    let mut g = table();
    put(&mut g, 0, "Risky Move");
    put(&mut g, 1, "Grizzly Bears");
    g.start_turn(4, 1);
    assert_eq!(risky_asks(&mut g), vec![1]);
}

/// Plays until the stack is empty with priority open (a few passes at most), picking the first
/// creature whenever Risky Move asks; who it asked.
fn risky_asks(g: &mut Game) -> Vec<usize> {
    let mut asked = Vec::new();
    for _ in 0..200 {
        let a = match (&g.pending, &g.decision) {
            (Pending::Decide(q), Some(Decision::PickOneOf { cards, .. })) => {
                asked.push(*q);
                Action::Pick(cards[0])
            }
            (Pending::Priority(_), _)
                if g.items.is_empty() && g.triggered.is_empty() && !asked.is_empty() =>
            {
                return asked;
            }
            (Pending::Priority(_), _) => Action::PassPriority,
            (Pending::DeclareAttackers(_), _) => return asked,
            _ => first(g),
        };
        act(g, a);
    }
    asked
}

#[test]
fn wild_evocation_plays_a_random_card_from_the_upkeep_players_hand() {
    // A land goes onto the battlefield.
    let mut g = table();
    put(&mut g, 0, "Wild Evocation");
    g.players[1].hand.clear();
    let forest = hand(&mut g, 1, "Forest");
    g.start_turn(4, 1);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(g.obj(forest).zone, Zone::Battlefield);
    // A spell must be cast (no pass) and costs nothing.
    let mut g = table();
    put(&mut g, 0, "Wild Evocation");
    g.players[1].hand.clear();
    let bears = hand(&mut g, 1, "Grizzly Bears");
    g.start_turn(4, 1);
    advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(_)));
    assert_eq!(g.pending, Pending::FreeCast(1));
    assert_eq!(g.legal_actions(), vec![Action::Cast(bears)]);
    act(&mut g, Action::Cast(bears));
    settle(&mut g, &mut first);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    // Its own controller's upkeep too.
    let mut g = table();
    put(&mut g, 0, "Wild Evocation");
    g.players[0].hand.clear();
    let mine = hand(&mut g, 0, "Mountain");
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
}

// ---- a choice for a player who isn't the controller; join forces ----

#[test]
fn collective_voyage_each_player_pays_then_each_searches_for_the_total() {
    let mut g = table();
    leave_untapped(&mut g, 0, &[("Forest", 3)]);
    let lands = |g: &Game, p: usize| g.permanents(p).filter(|&c| g.types_of(c).land).count();
    let before = [lands(&g, 0), lands(&g, 1)];
    let old: Vec<ObjId> = g.battlefield.clone();
    let c = hand(&mut g, 0, "Collective Voyage");
    act(&mut g, Action::Cast(c));
    let mut asked = Vec::new();
    settle(&mut g, &mut |g: &Game| match g.decision {
        Some(Decision::PayAnyAmountForTokens { player, max, .. }) => {
            asked.push((player, max));
            Action::Amount(if player == 0 { max } else { 1 })
        }
        _ => first(g),
    });
    // Starting with the caster; the Forest that cast it is spent.
    assert_eq!(asked[0], (0, 2));
    assert_eq!(asked[1].0, 1);
    for (p, &n) in before.iter().enumerate() {
        assert_eq!(lands(&g, p), n + 3, "seat {p}: X = 2 + 1");
    }
    let new: Vec<ObjId> = g
        .battlefield
        .iter()
        .copied()
        .filter(|c| !old.contains(c) && g.types_of(*c).land)
        .collect();
    assert_eq!(new.len(), 6);
    assert!(
        new.iter().all(|&c| g.obj(c).tapped),
        "onto the battlefield tapped"
    );
}

/// Plays from the current point until `done`, answering Ludevic's may-draw with Yes; the players
/// it asked.
fn may_draws_until(g: &mut Game, done: impl Fn(&Game) -> bool) -> Vec<usize> {
    let mut asked = Vec::new();
    for _ in 0..3000 {
        if done(g) {
            return asked;
        }
        let a = match (&g.pending, &g.decision) {
            (Pending::Decide(q), Some(Decision::MayDrawCard { .. })) => {
                asked.push(*q);
                Action::Yes
            }
            (Pending::DeclareAttackers(_), _) => Action::FinishAttacks,
            (Pending::DeclareBlockers(_), _) => Action::FinishBlocks,
            (Pending::Priority(_), _) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    panic!("never got there");
}

#[test]
fn ludevic_lets_each_end_step_player_draw_if_another_player_lost_life() {
    // Only Ludevic's controller lost life: no trigger.
    let mut g = table();
    put(&mut g, 0, "Ludevic, Necro-Alchemist");
    g.life_lost_this_turn[0] = true;
    assert!(may_draws_until(&mut g, |g| g.active == 1).is_empty());
    // The opponent lost life on its own turn: that player (the active one) may draw.
    g.life_lost_this_turn[1] = true;
    assert_eq!(may_draws_until(&mut g, |g| g.active == 0), vec![1]);
    // And on the controller's own turn, the controller.
    g.life_lost_this_turn[1] = true;
    assert_eq!(may_draws_until(&mut g, |g| g.active == 1), vec![0]);
}

/// Seat 0 Bolts seat 1 with Hive Mind out at an `n`-seat table: each copy goes at seat 0.
fn hive_bolt(n: usize) -> Game {
    let mut g = table_n(n, false);
    put(&mut g, 0, "Hive Mind");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    settle(&mut g, &mut |g: &Game| {
        let at_caster = Action::Target(Target::Player(0));
        if g.legal_actions().contains(&at_caster) {
            at_caster
        } else {
            first(g)
        }
    });
    g
}

#[test]
fn hive_mind_has_each_other_player_copy_the_spell_with_new_targets() {
    let g = hive_bolt(2);
    assert_eq!((g.players[0].life, g.players[1].life), (37, 37));
    let g = hive_bolt(4);
    assert_eq!(g.players[0].life, 40 - 3 * 3, "three copies, each at the caster");
    assert_eq!(g.players[1].life, 37);
    // A creature spell doesn't trigger it.
    let mut g = table();
    put(&mut g, 0, "Hive Mind");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bears));
    assert!(g.triggered.is_empty());
}

/// Seat `a`'s declare-attackers step on turn `turn` (the table's seat 0 is on turn 3).
fn to_declare(g: &mut Game, turn: u32, a: usize) {
    if g.active != a {
        g.start_turn(turn, a);
    }
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
}

#[test]
fn curse_of_verbosity_draws_for_you_and_the_attacking_opponent() {
    // Two players: you attack the cursed player; you draw once.
    let mut g = table();
    let curse = hand(&mut g, 0, "Curse of Verbosity");
    act(&mut g, Action::Cast(curse));
    act(&mut g, Action::Target(Target::Player(1)));
    settle(&mut g, &mut first);
    let bear = put(&mut g, 0, "Grizzly Bears");
    to_declare(&mut g, 3, 0);
    let n = g.players[0].hand.len();
    act(&mut g, Action::Attack(bear));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g, &mut first);
    assert_eq!(g.players[0].hand.len(), n + 1);
    // Four players: seat 1 attacks the cursed seat 2; seats 0 and 1 draw.
    let mut g = table_n(4, true);
    let curse = hand(&mut g, 0, "Curse of Verbosity");
    act(&mut g, Action::Cast(curse));
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g, &mut first);
    let bear = put(&mut g, 1, "Grizzly Bears");
    to_declare(&mut g, 4, 1);
    let n = [g.players[0].hand.len(), g.players[1].hand.len()];
    act(&mut g, Action::AttackPlayer(bear, 2));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g, &mut first);
    assert_eq!(
        [g.players[0].hand.len(), g.players[1].hand.len()],
        [n[0] + 1, n[1] + 1]
    );
}

#[test]
fn karazikar_taps_and_goads_and_taxes_attacks_on_other_opponents() {
    // Two players: attacking taps and goads a creature of the defending player.
    let mut g = table();
    let kara = put(&mut g, 0, "Karazikar, the Eye Tyrant");
    let bear = put(&mut g, 1, "Grizzly Bears");
    to_declare(&mut g, 3, 0);
    act(&mut g, Action::Attack(kara));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g, &mut first);
    assert!(g.obj(bear).tapped);
    assert!(g.is_goaded(bear));
    // Four players: seat 1 attacks seat 2; Karazikar's controller and seat 1 draw and lose 1.
    let mut g = table_n(4, true);
    put(&mut g, 0, "Karazikar, the Eye Tyrant");
    let bear = put(&mut g, 1, "Grizzly Bears");
    to_declare(&mut g, 4, 1);
    let n = [g.players[0].hand.len(), g.players[1].hand.len()];
    act(&mut g, Action::AttackPlayer(bear, 2));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g, &mut first);
    assert_eq!(
        [g.players[0].life, g.players[1].life, g.players[2].life],
        [39, 39, 40]
    );
    assert_eq!(
        [g.players[0].hand.len(), g.players[1].hand.len()],
        [n[0] + 1, n[1] + 1]
    );
    // Seat 1 attacks seats 2 and 3 at once: still one trigger. "Whenever an opponent attacks
    // another one of your opponents" is about the attacking player's one attack declaration
    // (CR 508.1, 603.2), not each player attacked, so one draw and 1 life each.
    let mut g = table_n(4, true);
    put(&mut g, 0, "Karazikar, the Eye Tyrant");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let lions = put(&mut g, 1, "Savannah Lions");
    to_declare(&mut g, 4, 1);
    act(&mut g, Action::AttackPlayer(bear, 2));
    act(&mut g, Action::AttackPlayer(lions, 3));
    act(&mut g, Action::FinishAttacks);
    assert_eq!(g.triggered.len() + g.items.len(), 1);
    settle(&mut g, &mut first);
    assert_eq!([g.players[0].life, g.players[1].life], [39, 39]);
    // Attacking Karazikar's controller isn't "another one of your opponents".
    let mut g = table_n(4, true);
    put(&mut g, 0, "Karazikar, the Eye Tyrant");
    let bear = put(&mut g, 1, "Grizzly Bears");
    to_declare(&mut g, 4, 1);
    act(&mut g, Action::AttackPlayer(bear, 0));
    act(&mut g, Action::FinishAttacks);
    assert!(g.triggered.is_empty() && g.items.is_empty());
}

// ---- cast free / reveal until; play from exile; turn order ----

/// Puts `names` on top of `p`'s library, the last one on top.
fn stack_library(g: &mut Game, p: usize, names: &[&str]) -> Vec<ObjId> {
    names
        .iter()
        .map(|n| g.add_card(p, cid(n), Zone::Library))
        .collect()
}

/// Casts whatever free cast is offered first (targets: the first legal), then settles.
fn take_free_cast(g: &mut Game, card: ObjId) {
    advance(g, |g| matches!(g.pending, Pending::FreeCast(_)));
    act(g, Action::Cast(card));
    settle(g, &mut first);
}

#[test]
fn possibility_storm_swaps_a_hand_spell_for_one_sharing_a_type() {
    let mut g = table();
    put(&mut g, 0, "Possibility Storm");
    let top = stack_library(&mut g, 0, &["Savannah Lions", "Plains"]);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bears));
    take_free_cast(&mut g, top[0]);
    assert_eq!(
        g.obj(top[0]).zone,
        Zone::Battlefield,
        "the creature it hit, cast free"
    );
    assert_eq!(
        g.obj(bears).zone,
        Zone::Library,
        "the spell itself goes to the bottom"
    );
    let bottom = &g.players[0].library[..2];
    assert!(bottom.contains(&bears) && bottom.contains(&top[1]));
}

#[test]
fn chaos_wand_casts_an_opponents_instant_free() {
    let mut g = table();
    let wand = put(&mut g, 0, "Chaos Wand");
    let top = stack_library(&mut g, 1, &["Lightning Bolt", "Plains", "Plains"]);
    act(&mut g, Action::Activate(wand, 0));
    act(&mut g, Action::Target(Target::Player(1)));
    advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(_)));
    assert_eq!(g.pending, Pending::FreeCast(0), "you cast it");
    act(&mut g, Action::Cast(top[0]));
    settle(&mut g, &mut at_them);
    assert_eq!(g.players[1].life, 37);
    assert_eq!(g.obj(top[0]).zone, Zone::Graveyard);
    assert_eq!(g.obj(top[0]).owner, 1);
    let bottom = &g.players[1].library[..2];
    assert!(bottom.contains(&top[1]) && bottom.contains(&top[2]));
}

fn at_them(g: &Game) -> Action {
    let t = Action::Target(Target::Player(1));
    if g.legal_actions().contains(&t) {
        t
    } else {
        first(g)
    }
}

#[test]
fn rashmi_casts_a_cheaper_top_card_free_or_puts_it_in_hand() {
    let mut g = table();
    put(&mut g, 0, "Rashmi, Eternities Crafter");
    let lions = stack_library(&mut g, 0, &["Savannah Lions"])[0];
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bears));
    take_free_cast(&mut g, lions);
    assert_eq!(g.obj(lions).zone, Zone::Battlefield);
    // Not cheaper: into the hand. And only the first spell each turn.
    let mut g = table();
    put(&mut g, 0, "Rashmi, Eternities Crafter");
    let angel = stack_library(&mut g, 0, &["Serra Angel"])[0];
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bears));
    settle(&mut g, &mut first);
    assert_eq!(g.obj(angel).zone, Zone::Hand);
    let lions = hand(&mut g, 0, "Savannah Lions");
    act(&mut g, Action::Cast(lions));
    assert!(g.triggered.is_empty(), "second spell");
    // Declined: into the hand.
    let mut g = table();
    put(&mut g, 0, "Rashmi, Eternities Crafter");
    let lions = stack_library(&mut g, 0, &["Savannah Lions"])[0];
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bears));
    advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(_)));
    act(&mut g, Action::PassPriority);
    assert_eq!(g.obj(lions).zone, Zone::Hand);
}

#[test]
fn ian_malcolm_exiles_on_second_draws_and_others_may_cast_them() {
    let mut g = table();
    put(&mut g, 1, "Ian Malcolm, Chaotician");
    let lib = stack_library(&mut g, 0, &["Grizzly Bears", "Plains", "Plains"]);
    let whisper = hand(&mut g, 0, "Night's Whisper");
    act(&mut g, Action::Cast(whisper));
    settle(&mut g, &mut first);
    let bears = lib[0];
    assert_eq!(
        g.obj(bears).zone,
        Zone::Exile,
        "seat 0's second draw: they exile their top card"
    );
    assert!(
        !g.legal_actions().contains(&Action::Cast(bears)),
        "its owner can't"
    );
    g.start_turn(4, 1);
    advance(&mut g, |g| g.step == Step::Main1 && g.active == 1);
    assert!(
        g.legal_actions().contains(&Action::Cast(bears)),
        "another player, on their turn"
    );
    act(&mut g, Action::Cast(bears));
    settle(&mut g, &mut first);
    assert_eq!(
        (g.obj(bears).zone, g.obj(bears).controller),
        (Zone::Battlefield, 1)
    );
}

#[test]
fn share_the_spoils_exiles_tops_and_each_player_plays_from_them() {
    let mut g = table();
    let theirs = stack_library(&mut g, 1, &["Grizzly Bears"])[0];
    let mine = stack_library(&mut g, 0, &["Savannah Lions", "Forest"]);
    let spoils = hand(&mut g, 0, "Share the Spoils");
    act(&mut g, Action::Cast(spoils));
    settle(&mut g, &mut first);
    assert_eq!(
        (g.obj(theirs).zone, g.obj(mine[1]).zone),
        (Zone::Exile, Zone::Exile)
    );
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Cast(theirs)), "an opponent's card");
    assert!(legal.contains(&Action::PlayLand(mine[1])), "a land too");
    act(&mut g, Action::Cast(theirs));
    settle(&mut g, &mut first);
    assert_eq!(g.obj(theirs).zone, Zone::Battlefield);
    assert_eq!(g.obj(mine[0]).zone, Zone::Exile, "when they do: their top card");
    assert!(g.legal_actions().contains(&Action::Cast(mine[0])));
}

#[test]
fn averna_puts_a_cascaded_land_onto_the_battlefield_tapped() {
    let mut g = table();
    put(&mut g, 0, "Averna, the Chaos Bloom");
    let lib = stack_library(&mut g, 0, &["Savannah Lions", "Forest", "Island"]);
    let marine = hand(&mut g, 0, "Noise Marine");
    act(&mut g, Action::Cast(marine));
    advance(&mut g, |g| {
        matches!(g.decision, Some(Decision::ExiledToBattlefield { .. }))
    });
    assert_eq!(
        g.legal_actions(),
        vec![Action::Pick(lib[2]), Action::Pick(lib[1]), Action::No]
    );
    act(&mut g, Action::Pick(lib[1]));
    assert_eq!(g.obj(lib[1]).zone, Zone::Battlefield);
    assert!(g.obj(lib[1]).tapped);
    take_free_cast(&mut g, lib[0]);
    assert_eq!(g.obj(lib[0]).zone, Zone::Battlefield);
    assert_eq!(g.obj(lib[2]).zone, Zone::Library);
}

#[test]
fn aeon_engine_reverses_turn_order() {
    let mut g = table_n(4, false);
    let engine = put(&mut g, 0, "Aeon Engine");
    assert_eq!(g.opponents(0).into_iter().collect::<Vec<_>>(), vec![1, 2, 3]);
    act(&mut g, Action::Activate(engine, 0));
    settle(&mut g, &mut first);
    assert_eq!(g.obj(engine).zone, Zone::Exile);
    assert_eq!(g.opponents(0).into_iter().collect::<Vec<_>>(), vec![3, 2, 1]);
    assert_eq!(g.next_seat(0), 3, "the next turn is seat 3's");
    // Two players: nothing changes.
    let mut g = table();
    let engine = put(&mut g, 0, "Aeon Engine");
    act(&mut g, Action::Activate(engine, 0));
    settle(&mut g, &mut first);
    assert_eq!(g.next_seat(0), 1);
}

/// Seat 0 casts Struggle for Project Purity choosing mode `m`.
fn struggle(m: u8) -> Game {
    let mut g = table();
    let c = hand(&mut g, 0, "Struggle for Project Purity");
    act(&mut g, Action::Cast(c));
    settle(&mut g, &mut |g: &Game| {
        if g.legal_actions().contains(&Action::Mode(m)) {
            Action::Mode(m)
        } else {
            first(g)
        }
    });
    g
}

#[test]
fn struggle_for_project_purity_brotherhood_and_enclave() {
    // Brotherhood: in your upkeep the opponent draws one, then you draw one.
    let mut g = struggle(0);
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Upkeep && g.items.len() == 1);
    let n = [g.players[0].hand.len(), g.players[1].hand.len()];
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert_eq!(
        [g.players[0].hand.len(), g.players[1].hand.len()],
        [n[0] + 1, n[1] + 1]
    );
    // Enclave: attacked by two creatures, the attacker gets four rad counters.
    let mut g = struggle(1);
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Savannah Lions");
    to_declare(&mut g, 4, 1);
    act(&mut g, Action::Attack(a));
    act(&mut g, Action::Attack(b));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g, &mut first);
    assert_eq!(g.t8.rad[1].0, 4);
    assert_eq!(g.t8.rad[0].0, 0);
}

// ---- the larger ones ----

#[test]
fn warp_world_reshuffles_every_players_permanents() {
    let mut hit = false;
    for seed in 0..400 {
        let mut g = table_seeded(2, false, seed);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let armor = put(&mut g, 0, "Ethereal Armor");
        g.objects[armor.0 as usize].attached_to = Some((bears, g.obj(bears).zcc));
        let owned = |g: &Game, p: usize| g.battlefield.iter().filter(|&&x| g.obj(x).owner == p).count();
        let n = [owned(&g, 0), owned(&g, 1)];
        let lib = [g.players[0].library.len(), g.players[1].library.len()];
        let warp = hand(&mut g, 0, "Warp World");
        act(&mut g, Action::Cast(warp));
        settle(&mut g, &mut first);
        // Every card revealed here is a permanent card, and the Armor has a creature to enchant
        // whenever one entered: each player has as many permanents as before, unless the Armor was
        // revealed with no creature entering (then it goes to the bottom).
        let armor_in_play = g.obj(armor).zone == Zone::Battlefield;
        let creature_entered = g.battlefield.iter().any(|&x| g.types_of(x).creature);
        assert_eq!(owned(&g, 1), n[1], "seed {seed}: all lands");
        let o = owned(&g, 0);
        assert!(o == n[0] || (o + 1 == n[0] && !armor_in_play), "seed {seed}");
        for p in 0..2 {
            assert_eq!(
                g.players[p].library.len() + owned(&g, p),
                lib[p] + n[p],
                "nothing lost"
            );
        }
        if armor_in_play {
            assert!(creature_entered);
            let host = g.obj(armor).attached_to.expect("attached").0;
            assert!(
                g.types_of(host).creature,
                "it entered after the creatures (CR 303.4f)"
            );
            hit = true;
        }
        if hit && seed > 20 {
            break;
        }
    }
    assert!(hit, "no seed revealed the Armor with a creature");
}

#[test]
fn collision_of_realms_trades_each_creature_for_the_next_one_revealed() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 1, "Savannah Lions");
    let lib = [g.players[0].library.len(), g.players[1].library.len()];
    let c = hand(&mut g, 0, "Collision of Realms");
    act(&mut g, Action::Cast(c));
    settle(&mut g, &mut first);
    // Libraries are Plains, so the one creature card each shuffled in comes straight back.
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(lions).zone, Zone::Battlefield);
    assert_eq!((g.obj(bears).controller, g.obj(lions).controller), (0, 1));
    assert_eq!([g.players[0].library.len(), g.players[1].library.len()], lib);
    // Seat 1 shuffled in no creature: it still shuffles (CR 701.24c) but reveals nothing.
    let mut g = table();
    put(&mut g, 0, "Grizzly Bears");
    let before = (g.players[1].library.len(), g.permanents(1).count());
    let c = hand(&mut g, 0, "Collision of Realms");
    act(&mut g, Action::Cast(c));
    settle(&mut g, &mut first);
    assert_eq!((g.players[1].library.len(), g.permanents(1).count()), before);
}

/// Seat 0 casts Order of Succession at an `n`-seat table where seat `i` has one creature, answering
/// the left/right question with `yes` (left); each seat's creature's controller after.
fn succession(n: usize, yes: bool) -> Vec<usize> {
    let mut g = table_n(n, false);
    let names = ["Grizzly Bears", "Savannah Lions", "Serra Angel", "Grizzly Bears"];
    let mine: Vec<ObjId> = (0..n).map(|i| put(&mut g, i, names[i])).collect();
    let c = hand(&mut g, 0, "Order of Succession");
    act(&mut g, Action::Cast(c));
    let mut asked = false;
    settle(&mut g, &mut |g: &Game| match g.decision {
        Some(Decision::LpPbAsk {
            why: LpPbWhy::LeftOrRight,
            ..
        }) => {
            asked = true;
            if yes {
                Action::Yes
            } else {
                Action::No
            }
        }
        _ => first(g),
    });
    assert_eq!(
        asked,
        n > 2,
        "two seats: left and right are the same opponent, not asked"
    );
    mine.iter().map(|&x| g.obj(x).controller).collect()
}

#[test]
fn order_of_succession_passes_creatures_the_chosen_way() {
    assert_eq!(succession(2, true), vec![1, 0]);
    // Left: each player takes the creature of the player to their left, so seat i's creature
    // goes to the seat on its right.
    assert_eq!(succession(4, true), vec![3, 0, 1, 2]);
    assert_eq!(succession(4, false), vec![1, 2, 3, 0]);
}

#[test]
fn thieves_auction_deals_out_every_nontoken_permanent_in_turn_order() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let total = g.battlefield.len();
    let c = hand(&mut g, 0, "Thieves' Auction");
    act(&mut g, Action::Cast(c));
    let mut pickers = Vec::new();
    settle(&mut g, &mut |g: &Game| match (&g.pending, &g.decision) {
        (Pending::Decide(q), Some(Decision::PickOneOf { cards, .. })) => {
            pickers.push(*q);
            // Seat 0 goes for the Angel first; then whatever is first.
            if cards.contains(&angel) && *q == 0 {
                Action::Pick(angel)
            } else {
                Action::Pick(cards[0])
            }
        }
        _ => first(g),
    });
    assert_eq!(pickers.len(), total, "every card chosen");
    assert!(
        pickers.iter().enumerate().all(|(i, &q)| q == i % 2),
        "starting with you, alternating"
    );
    assert_eq!(g.battlefield.len(), total);
    assert_eq!(g.obj(angel).controller, 0);
    assert!(g.obj(angel).tapped && g.obj(bears).tapped);
    assert!(g.battlefield.iter().all(|&x| g.obj(x).tapped));
}

#[test]
fn eon_frolicker_gives_an_extra_turn_and_protection_from_that_player() {
    let mut g = table();
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    let c = hand(&mut g, 0, "Eon Frolicker");
    act(&mut g, Action::Cast(c));
    settle(&mut g, &mut at_them);
    assert_eq!(g.extra_turns, vec![1]);
    // Seat 1's extra turn, then its normal one: seat 0 can't be targeted by seat 1's Bolt.
    let turn = g.turn;
    advance(&mut g, |g| g.active == 1 && g.step == Step::Main1);
    assert_eq!(g.turn, turn + 1);
    act(&mut g, Action::Cast(bolt));
    assert!(!g.legal_actions().contains(&Action::Target(Target::Player(0))));
    assert!(g.legal_actions().contains(&Action::Target(Target::Player(1))));
    act(&mut g, Action::Target(Target::Player(1)));
    settle(&mut g, &mut first);
    advance(&mut g, |g| g.turn == turn + 2 && g.step == Step::Main1);
    assert_eq!(g.active, 1, "then seat 1's normal turn");
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    assert!(
        !g.legal_actions().contains(&Action::Target(Target::Player(0))),
        "still until your next turn"
    );
    // Not cast (put onto the battlefield): no trigger.
    let mut g = table();
    put(&mut g, 0, "Eon Frolicker");
    act(&mut g, Action::PassPriority);
    assert!(g.extra_turns.is_empty());
}

#[test]
fn eon_frolicker_protection_knocks_that_players_aura_off_you() {
    // Seat 1's Curse of Verbosity on seat 0; seat 0's Frolicker gives seat 0 protection from seat
    // 1, so it falls off as a state-based action (CR 702.16d, 704.5m).
    let mut g = table();
    let curse = put(&mut g, 1, "Curse of Verbosity");
    g.objects[curse.0 as usize].enchanted_player = Some(0);
    let c = hand(&mut g, 0, "Eon Frolicker");
    act(&mut g, Action::Cast(c));
    settle(&mut g, &mut at_them);
    assert_eq!(g.obj(curse).zone, Zone::Graveyard);
}

/// Casts Cruel Entertainment from seat 0's hand at `first_p` and then `second`, checking "another
/// target player" (the second slot can't be the first player).
fn cruel(g: &mut Game, first_p: usize, second: usize) {
    let c = hand(g, 0, "Cruel Entertainment");
    act(g, Action::Cast(c));
    act(g, Action::Target(Target::Player(first_p)));
    assert!(!g
        .legal_actions()
        .contains(&Action::Target(Target::Player(first_p))));
    act(g, Action::Target(Target::Player(second)));
    settle(g, &mut first);
}

/// Passes through the rest of the turn under way, checking at every choice who answers (CR 722.2):
/// `controller` for the active player's choices if it's set, else the player the choice belongs
/// to. Returns that turn's active player.
fn turn_checking(g: &mut Game, controller: Option<usize>) -> usize {
    let t = g.turn;
    let active = g.active;
    for _ in 0..3000 {
        if g.turn != t {
            return active;
        }
        let p = g.pending.player().unwrap();
        let want = if p == active { controller.unwrap_or(p) } else { p };
        assert_eq!(
            g.chooser(),
            Some(want),
            "turn {} {:?} step {:?}",
            g.turn,
            g.pending,
            g.step
        );
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    panic!("turn didn't end");
}

#[test]
fn cruel_entertainment_two_seats_each_controls_the_others_next_turn() {
    // CR 722.2: the controller makes every choice the controlled player would make during that
    // turn. At two seats each target is the other's only opponent.
    let mut g = table();
    let bear = put(&mut g, 1, "Grizzly Bears");
    cruel(&mut g, 0, 1);
    assert_eq!(turn_checking(&mut g, None), 0); // the rest of this turn is seat 0's own
    assert_eq!(turn_checking(&mut g, Some(0)), 1); // seat 1's turn: seat 0 chooses
    assert_eq!(g.obj(bear).controller, 1); // it's still seat 1's permanent (CR 722)
    assert_eq!(turn_checking(&mut g, Some(1)), 0); // seat 0's turn: seat 1 chooses
    assert_eq!(turn_checking(&mut g, None), 1); // used up
    assert_eq!(turn_checking(&mut g, None), 0);
}

#[test]
fn cruel_entertainment_four_seats_only_the_two_targets() {
    let mut g = table_n(4, true);
    cruel(&mut g, 2, 3);
    assert_eq!(turn_checking(&mut g, None), 0);
    assert_eq!(turn_checking(&mut g, None), 1);
    assert_eq!(turn_checking(&mut g, Some(3)), 2); // seat 3 controls seat 2's turn
                                                   // Seat 2 controls seat 3's turn; seat 2's own choices in it (priority) stay its own.
    assert_eq!(turn_checking(&mut g, Some(2)), 3);
    assert_eq!(turn_checking(&mut g, None), 0);
    assert_eq!(turn_checking(&mut g, None), 1);
    assert_eq!(turn_checking(&mut g, None), 2);
}

#[test]
fn cruel_entertainment_the_rules_player_plays_a_controlled_turn_for_the_controller() {
    // The baseline, answering for a player whose turn it controls, passes instead of playing the
    // land in that player's hand.
    let mut g = table();
    cruel(&mut g, 0, 1);
    advance(&mut g, |g| {
        g.active == 1 && g.step == Step::Main1 && matches!(g.pending, Pending::Priority(1))
    });
    let land = hand(&mut g, 1, "Forest");
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::PlayLand(land)));
    assert_eq!(g.chooser(), Some(0));
    assert_eq!(bolt_core::baseline::choose(&g, &legal), Action::PassPriority);
}
