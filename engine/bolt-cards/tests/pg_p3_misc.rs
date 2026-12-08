//! Part 3, lane PC: other mana rocks, charms and airbend (scripts/pg_p3_misc.rs; engine pieces in
//! game/lp_pc.rs). Cards that mention opponents or players are also played at a 4-seat table.
#![allow(dead_code)]

mod common;

use bolt_cards::set;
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
fn table_n(n: usize, multi_combat: bool) -> Game {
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
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cm, options, 7, 0);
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
fn every_pg_p3_misc_card_is_supported() {
    for &name in bolt_cards::scripts::PG_P3_MISC_SCRIPTED {
        assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
    }
}

// ---- other mana rocks ----

#[test]
fn relic_of_legends_taps_a_legendary_creature_for_mana() {
    for legend in [true, false] {
        let mut g = table();
        leave_untapped(&mut g, 0, &[]);
        let relic = put(&mut g, 0, "Relic of Legends");
        g.objects[relic.0 as usize].tapped = true; // only the second ability is left
        let who = put(
            &mut g,
            0,
            if legend {
                "Kogla, the Titan Ape"
            } else {
                "Grizzly Bears"
            },
        );
        let uses: Vec<Action> = g
            .legal_actions()
            .into_iter()
            .filter(|a| matches!(a, Action::Activate(x, _) | Action::ActivateWith(x, _, _) if *x == relic))
            .collect();
        assert_eq!(!uses.is_empty(), legend, "{uses:?}");
        if legend {
            act(&mut g, uses[0]);
            settle(&mut g, &mut first);
            assert!(g.obj(who).tapped);
            assert_eq!(g.players[0].pool.len(), 1);
        }
    }
}

#[test]
fn the_celestus_makes_day_turns_it_to_night_and_loots() {
    let mut g = table();
    assert_eq!(g.lppc.night, None);
    let c = hand(&mut g, 0, "The Celestus");
    cast_with(&mut g, Action::Cast(c), &mut first);
    assert_eq!(g.lppc.night, Some(false), "it becomes day");
    g.objects[c.0 as usize].since_turn = 0;
    let (life, h) = (g.players[0].life, g.players[0].hand.len());
    let mut asked = false;
    cast_with(&mut g, Action::Activate(c, 0), &mut |g: &Game| {
        if matches!(g.decision, Some(Decision::May)) {
            asked = true;
            return Action::Yes;
        }
        first(g)
    });
    assert!(asked);
    assert_eq!(g.lppc.night, Some(true));
    assert_eq!(g.players[0].life, life + 1);
    assert_eq!(g.players[0].hand.len(), h, "drew one, discarded one");
    assert_eq!(g.players[0].graveyard.len(), 1);
    // CR 726.3a: night, and the turn's active player casts two spells -> day next turn (another
    // gain); then a turn with no spells -> night again.
    for _ in 0..2 {
        let o = hand(&mut g, 0, "Opt");
        cast_with(&mut g, Action::Cast(o), &mut first);
    }
    let life = g.players[0].life;
    turn_of(&mut g, 4, 1);
    assert_eq!(g.lppc.night, Some(false));
    assert_eq!(g.players[0].life, life + 1);
    turn_of(&mut g, 5, 0);
    assert_eq!(g.lppc.night, Some(true), "seat 1 cast nothing");
}

// ---- charms ----

#[test]
fn naya_charm_modes() {
    let mut g = table_n(4, false);
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Naya Charm");
    cast_with(&mut g, Action::CastModal(c, 0), &mut |_| {
        Action::Target(Target::Object(b))
    });
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    // A card from an opponent's graveyard to its owner's hand.
    let c = hand(&mut g, 0, "Naya Charm");
    cast_with(&mut g, Action::CastModal(c, 1), &mut |_| {
        Action::Target(Target::Object(b))
    });
    assert_eq!((g.obj(b).zone, g.obj(b).owner), (Zone::Hand, 1));
    // Only the target player's creatures are tapped.
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let c = hand(&mut g, 0, "Naya Charm");
    cast_with(&mut g, Action::CastModal(c, 2), &mut |_| {
        Action::Target(Target::Player(2))
    });
    let tapped: Vec<bool> = bears.iter().map(|&x| g.obj(x).tapped).collect();
    assert_eq!(tapped, vec![false, false, true, false]);
}

#[test]
fn collective_defiance_escalates_for_each_extra_mode() {
    // Four mana: one mode or two ({1} more), not all three ({2} more).
    for (extra_plains, all_three) in [(1, false), (2, true)] {
        let mut g = table();
        leave_untapped(&mut g, 0, &[("Mountain", 3), ("Plains", extra_plains)]);
        put(&mut g, 1, "Grizzly Bears");
        let c = hand(&mut g, 0, "Collective Defiance");
        let legal = g.legal_actions();
        assert!(legal.contains(&Action::CastModal(c, 3)));
        assert_eq!(legal.contains(&Action::CastModal(c, 6)), all_three);
    }
    // All three, at 4 seats: seat 2 wheels, a creature takes 4, seat 3 takes 3.
    let mut g = table_n(4, false);
    let b = put(&mut g, 1, "Colossal Dreadmaw");
    put(&mut g, 1, "Grizzly Bears");
    for _ in 0..3 {
        hand(&mut g, 2, "Opt");
    }
    let h2 = g.players[2].hand.len();
    let gy2 = g.players[2].graveyard.len();
    let life = g.players[3].life;
    let c = hand(&mut g, 0, "Collective Defiance");
    let mut picks = vec![Target::Player(2), Target::Object(b), Target::Player(3)].into_iter();
    cast_with(&mut g, Action::CastModal(c, 6), &mut |g: &Game| {
        let t = picks.next().expect("three targets");
        let a = Action::Target(t);
        assert!(g.legal_actions().contains(&a), "{t:?}");
        a
    });
    assert_eq!(g.players[2].hand.len(), h2);
    assert_eq!(g.players[2].graveyard.len(), gy2 + h2);
    assert_eq!(g.obj(b).damage, 4);
    assert_eq!(g.players[3].life, life - 3);
}

// ---- airbend ----

#[test]
fn airbender_ascension_airbends_and_the_owner_recasts_for_two() {
    let mut g = table();
    let dreadmaw = put(&mut g, 1, "Colossal Dreadmaw");
    let a = hand(&mut g, 0, "Airbender Ascension");
    cast_with(&mut g, Action::Cast(a), &mut |g: &Game| {
        let want = Action::Target(Target::Object(dreadmaw));
        if g.legal_actions().contains(&want) {
            want
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(dreadmaw).zone, Zone::Exile);
    // Its controller can't cast it; its owner can, for {2} (two Plains are enough for a {4}{G}{G}).
    assert!(!g.legal_actions().contains(&Action::Cast(dreadmaw)));
    turn_of(&mut g, 4, 1);
    leave_untapped(&mut g, 1, &[("Plains", 2)]);
    assert!(g.legal_actions().contains(&Action::Cast(dreadmaw)));
    cast_with(&mut g, Action::Cast(dreadmaw), &mut first);
    assert_eq!(
        (g.obj(dreadmaw).zone, g.obj(dreadmaw).controller),
        (Zone::Battlefield, 1)
    );
    // Seat 1 paid {2}: the two Plains.
    let plains_untapped = g
        .permanents(1)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count();
    assert_eq!(plains_untapped, 0);
}

#[test]
fn airbender_ascension_counts_quests_and_blinks_at_four() {
    let mut g = table();
    let a = put(&mut g, 0, "Airbender Ascension");
    for _ in 0..4 {
        let b = hand(&mut g, 0, "Savannah Lions");
        cast_with(&mut g, Action::Cast(b), &mut first);
    }
    assert_eq!(g.obj(a).quest, 4);
    let lions = g
        .creatures(0)
        .find(|&c| g.def_of(c).name == "Savannah Lions")
        .unwrap();
    let zcc = g.obj(lions).zcc;
    advance(&mut g, |g| g.step == Step::End);
    settle(&mut g, &mut |g: &Game| {
        let want = Action::Target(Target::Object(lions));
        if g.legal_actions().contains(&want) {
            want
        } else {
            first(g)
        }
    });
    assert!(g.obj(lions).zcc > zcc);
}

#[test]
fn avatars_wrath_airbends_the_rest_and_locks_opponents_to_their_hands() {
    let mut g = table_n(4, false);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let spared = put(&mut g, 0, "Savannah Lions");
    let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let w = hand(&mut g, 0, "Avatar's Wrath");
    cast_with(&mut g, Action::Cast(w), &mut |_| {
        Action::Target(Target::Object(spared))
    });
    assert_eq!(g.obj(spared).zone, Zone::Battlefield);
    assert_eq!(g.obj(mine).zone, Zone::Exile);
    assert!(theirs.iter().all(|&x| g.obj(x).zone == Zone::Exile));
    assert_eq!(g.obj(w).zone, Zone::Exile, "Exile Avatar's Wrath");
    // Seat 1, on its turn before seat 0's next: only from hand, so not its airbent Bears.
    turn_of(&mut g, 4, 1);
    assert!(!g.legal_actions().contains(&Action::Cast(theirs[0])));
    let opt = hand(&mut g, 1, "Grizzly Bears");
    assert!(
        g.legal_actions().contains(&Action::Cast(opt)),
        "from hand is fine"
    );
    // Seat 0's next turn ends the lock: seat 0 recasts its own for {2}; then seat 1 may too.
    turn_of(&mut g, 7, 0);
    assert!(g.legal_actions().contains(&Action::Cast(mine)));
    turn_of(&mut g, 8, 1);
    assert!(g.legal_actions().contains(&Action::Cast(theirs[0])));
}

// ---- copy a triggered or activated ability ----

/// Player 0 plays a Forest with Courser of Kruphix and Iridescent Vinelasher out: both landfall
/// triggers wait on the stack with player 0 holding priority.
/// Answers with player 1 as the target when it's offered, else the first legal action.
fn at_them(g: &Game) -> Action {
    let them = Action::Target(Target::Player(1));
    if g.legal_actions().contains(&them) {
        them
    } else {
        first(g)
    }
}

fn landfall_on_stack(g: &mut Game) -> (ObjId, ObjId) {
    let courser = put(g, 0, "Courser of Kruphix");
    let lasher = put(g, 0, "Iridescent Vinelasher");
    let forest = hand(g, 0, "Forest");
    act(g, Action::PlayLand(forest));
    while g.pending != Pending::Priority(0) {
        let at_them = Action::Target(Target::Player(1));
        let a = if g.legal_actions().contains(&at_them) {
            at_them
        } else {
            first(g)
        };
        act(g, a);
    }
    assert_eq!(g.items.len(), 2);
    (courser, lasher)
}

#[test]
fn strionic_resonator_copies_only_a_triggered_ability_you_control() {
    let mut g = table();
    let res = put(&mut g, 0, "Strionic Resonator");
    let stone = put(&mut g, 0, "Mind Stone");
    // An activated ability isn't a target.
    act(&mut g, Action::Activate(stone, 0));
    while g.pending != Pending::Priority(0) {
        let a = first(&g);
        act(&mut g, a);
    }
    assert!(!g.legal_actions().contains(&Action::Activate(res, 0)));
    settle(&mut g, &mut first);
    let (courser, lasher) = landfall_on_stack(&mut g);
    act(&mut g, Action::Activate(res, 0));
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Target(Target::Object(courser))));
    assert!(legal.contains(&Action::Target(Target::Object(lasher))));
    act(&mut g, Action::Target(Target::Object(lasher)));
    settle(&mut g, &mut at_them);
    assert_eq!(g.players[1].life, 38, "the trigger and its copy");
}

#[test]
fn weaver_of_harmony_pumps_enchantment_creatures_and_copies_their_abilities() {
    let mut g = table();
    let weaver = put(&mut g, 0, "Weaver of Harmony");
    assert_eq!((g.power(weaver), g.toughness(weaver)), (2, 2), "\"other\"");
    let (courser, lasher) = landfall_on_stack(&mut g);
    assert_eq!((g.power(courser), g.toughness(courser)), (3, 5));
    assert_eq!(g.power(lasher), 1, "not an enchantment");
    let life = g.players[0].life;
    act(&mut g, Action::Activate(weaver, 0));
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Target(Target::Object(courser))));
    assert!(
        !legal.contains(&Action::Target(Target::Object(lasher))),
        "not an enchantment source"
    );
    act(&mut g, Action::Target(Target::Object(courser)));
    settle(&mut g, &mut first);
    assert_eq!(g.players[0].life, life + 2, "Courser's trigger and its copy");
}

// ---- mana-ability triggers ----

#[test]
fn regal_behemoth_adds_a_mana_per_land_while_youre_the_monarch() {
    let mut g = table();
    leave_untapped(&mut g, 0, &[("Forest", 1)]);
    let forest = g
        .battlefield
        .iter()
        .copied()
        .find(|&x| g.obj(x).controller == 0 && !g.obj(x).tapped && g.def_of(x).name == "Forest")
        .unwrap();
    g.manual_mana[0] = true;
    let behemoth = hand(&mut g, 1, "Regal Behemoth");
    // Not the monarch: one mana.
    put(&mut g, 0, "Regal Behemoth");
    assert!(g.monarch.is_none());
    let mut h = g.clone();
    act(&mut h, Action::TapForMana(forest, 4));
    assert_eq!(h.players[0].pool.len(), 1);
    // The monarch: two.
    g.monarch = Some((0, behemoth));
    act(&mut g, Action::TapForMana(forest, 4));
    assert_eq!(g.players[0].pool.len(), 2);
}

#[test]
fn regal_behemoth_makes_you_the_monarch() {
    let mut g = table();
    let b = hand(&mut g, 0, "Regal Behemoth");
    cast_with(&mut g, Action::Cast(b), &mut first);
    assert_eq!(g.monarch.map(|m| m.0), Some(0));
}

#[test]
fn zhur_taa_druid_pings_each_opponent_when_tapped_for_mana() {
    let mut g = table();
    g.manual_mana[0] = true;
    let druid = put(&mut g, 0, "Zhur-Taa Druid");
    act(&mut g, Action::TapForMana(druid, 4));
    assert_eq!(g.players[0].pool.len(), 1);
    settle(&mut g, &mut first);
    assert_eq!(g.players[1].life, 39);
}

// ---- fate counters ----

#[test]
fn oblivion_stone_spares_permanents_with_fate_counters() {
    let mut g = table();
    let stone = put(&mut g, 0, "Oblivion Stone");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let rock = put(&mut g, 1, "Mind Stone");
    act(&mut g, Action::Activate(stone, 0));
    act(&mut g, Action::Target(Target::Object(mine)));
    settle(&mut g, &mut first);
    assert!(g.lppc_has_fate(mine));
    g.objects[stone.0 as usize].tapped = false;
    act(&mut g, Action::Activate(stone, 1));
    settle(&mut g, &mut first);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield, "a fate counter");
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.obj(rock).zone, Zone::Graveyard);
    assert_eq!(g.obj(stone).zone, Zone::Graveyard);
    assert!(g.permanents(0).any(|x| g.types_of(x).land), "lands stay");
    assert!(!g.lppc_has_fate(mine), "all fate counters removed");
}

// ---- exert as a mana-ability cost ----

#[test]
fn arena_of_glory_exerts_for_two_red_and_hastes_a_creature_spent_on() {
    use bolt_core::Keywords;
    let mut g = table();
    leave_untapped(&mut g, 0, &[("Mountain", 1)]);
    let arena = put(&mut g, 0, "Arena of Glory");
    // A mana ability: it resolves at once, the Mountain paying its {R}.
    act(&mut g, Action::Activate(arena, 0));
    assert!(g.items.is_empty());
    assert_eq!(g.players[0].pool.len(), 2);
    assert!(g.obj(arena).tapped && g.obj(arena).skip_untap, "exerted");
    let goblin = hand(&mut g, 0, "Courageous Goblin");
    cast_with(&mut g, Action::Cast(goblin), &mut first);
    assert_eq!(g.obj(goblin).zone, Zone::Battlefield);
    assert!(g.keywords(goblin).has(Keywords::HASTE));
    // Another creature cast without Arena mana doesn't.
    leave_untapped(&mut g, 0, &[("Mountain", 2)]);
    let other = hand(&mut g, 0, "Firebrand Archer");
    cast_with(&mut g, Action::Cast(other), &mut first);
    assert!(!g.keywords(other).has(Keywords::HASTE));
    // It doesn't untap in its controller's next untap step.
    g.start_turn(5, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    assert!(g.obj(arena).tapped);
}

// ---- fuse ----

#[test]
fn wear_tear_casts_either_half_or_both_fused_from_hand() {
    let mut g = table();
    let rock = put(&mut g, 1, "Mind Stone");
    let aura = put(&mut g, 1, "Anthem of Champions");
    let wt = hand(&mut g, 0, "Wear // Tear");
    // {1}{R} only: Wear, not fused.
    leave_untapped(&mut g, 0, &[("Mountain", 2)]);
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Cast(wt)));
    assert!(
        !legal.contains(&Action::CastKicked(wt)),
        "fused costs {{1}}{{R}}{{W}}"
    );
    // {1}{R}{W}: both halves.
    leave_untapped(&mut g, 0, &[("Mountain", 2), ("Plains", 1)]);
    act(&mut g, Action::CastKicked(wt));
    act(&mut g, Action::Target(Target::Object(rock)));
    act(&mut g, Action::Target(Target::Object(aura)));
    assert_eq!(
        g.stack_mana_cost(wt).mana_value(),
        3,
        "a fused split spell: both halves"
    );
    assert_eq!(g.colors_of(wt), [true, false, false, true, false]);
    settle(&mut g, &mut first);
    assert_eq!(g.obj(rock).zone, Zone::Graveyard);
    assert_eq!(g.obj(aura).zone, Zone::Graveyard);
    assert_eq!(g.obj(wt).zone, Zone::Graveyard);
    // Not from the graveyard (CR 702.102a), even where it could be cast from there.
    assert!(!g.legal_actions().contains(&Action::CastKicked(wt)));
}

#[test]
fn tear_alone_is_the_right_half() {
    let mut g = table();
    let aura = put(&mut g, 1, "Anthem of Champions");
    let wt = hand(&mut g, 0, "Wear // Tear");
    leave_untapped(&mut g, 0, &[("Plains", 1)]);
    act(&mut g, Action::CastOmen(wt));
    act(&mut g, Action::Target(Target::Object(aura)));
    assert_eq!(g.stack_mana_cost(wt).mana_value(), 1);
    settle(&mut g, &mut first);
    assert_eq!(g.obj(aura).zone, Zone::Graveyard);
}
