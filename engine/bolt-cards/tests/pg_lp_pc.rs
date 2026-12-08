//! Mac lane PC: the missing cards of DonSpider's Hoo'se Turn is it? (NL 487). Engine pieces in
//! game/lp_pc.rs. Cards that mention opponents or players are also played at a 4-seat table.
//!
//! Parked (not scripted, so not in `PG_LP_PC_SCRIPTED`): Airbender Ascension, Avatar's Wrath
//! (airbend: casting another player's exiled card for {2}).
#![allow(dead_code)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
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

#[test]
fn every_lane_lp_pc_card_is_supported() {
    // Parked: Airbender Ascension, Avatar's Wrath (airbend).
    for &name in bolt_cards::scripts::PG_LP_PC_SCRIPTED {
        assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
    }
}

// ---- blinks ----

#[test]
fn blinks_return_a_new_object_and_draw_where_they_say() {
    for (card, draws) in [("Acrobatic Maneuver", 1), ("Cloudshift", 0), ("Personify", 0)] {
        let mut g = table();
        let b = put(&mut g, 0, "Grizzly Bears");
        let zcc = g.obj(b).zcc;
        let h = g.players[0].hand.len();
        let c = hand(&mut g, 0, card);
        cast_with(&mut g, Action::Cast(c), &mut first);
        assert_eq!(g.obj(b).zone, Zone::Battlefield, "{card}");
        assert!(g.obj(b).zcc > zcc, "{card}: a new object");
        assert_eq!(g.players[0].hand.len(), h + draws, "{card}");
        if card == "Personify" {
            let t = tokens(&g, 0, "Shapeshifter");
            assert_eq!(t.len(), 1);
            assert_eq!((g.power(t[0]), g.toughness(t[0])), (1, 1));
        }
    }
    // Scrollshift: an artifact you control, or no target at all (still draws).
    let mut g = table();
    let m = put(&mut g, 0, "Mind Stone");
    let zcc = g.obj(m).zcc;
    let h = g.players[0].hand.len();
    let c = hand(&mut g, 0, "Scrollshift");
    cast_with(&mut g, Action::Cast(c), &mut |g: &Game| {
        let want = Action::Target(Target::Object(m));
        assert!(g.legal_actions().contains(&want));
        want
    });
    assert!(g.obj(m).zcc > zcc && g.obj(m).zone == Zone::Battlefield);
    assert_eq!(g.players[0].hand.len(), h + 1);
    // Flicker of Fate: an opponent's enchantment comes back under its owner's control.
    let mut g = table();
    let e = put(&mut g, 1, "Rhystic Study");
    let c = hand(&mut g, 0, "Flicker of Fate");
    let zcc = g.obj(e).zcc;
    cast_with(&mut g, Action::Cast(c), &mut |g: &Game| {
        let want = Action::Target(Target::Object(e));
        if g.legal_actions().contains(&want) {
            want
        } else {
            first(g)
        }
    });
    assert!(g.obj(e).zcc > zcc);
    assert_eq!((g.obj(e).zone, g.obj(e).controller), (Zone::Battlefield, 1));
}

#[test]
fn ghostway_exiles_your_creatures_until_the_next_end_step() {
    let mut g = table();
    let mine = [put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Savannah Lions")];
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Ghostway");
    cast_with(&mut g, Action::Cast(c), &mut first);
    assert!(mine.iter().all(|&x| g.obj(x).zone == Zone::Exile));
    assert_eq!(g.obj(theirs).zone, Zone::Battlefield);
    advance(&mut g, |g| {
        g.step == Step::End && g.items.is_empty() && g.triggered.is_empty()
    });
    advance(&mut g, |g| g.step == Step::Cleanup || g.turn > 3);
    assert!(mine
        .iter()
        .all(|&x| g.obj(x).zone == Zone::Battlefield && g.obj(x).controller == 0));
}

#[test]
fn far_traveler_gives_your_commander_an_end_step_blink() {
    let mut g = table();
    put(&mut g, 0, "Far Traveler");
    let bello = put(&mut g, 0, "Bello, Bard of the Brambles");
    g.commanders[0] = Some(bello);
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    let zcc = g.obj(b).zcc;
    let mut offered = Vec::new();
    advance(&mut g, |g| g.step == Step::End);
    settle(&mut g, &mut |g: &Game| {
        offered = g.legal_actions();
        if offered.contains(&Action::Target(Target::Object(b))) {
            Action::Target(Target::Object(b))
        } else {
            first(g)
        }
    });
    assert!(g.obj(b).zcc > zcc, "the tapped Bears was blinked");
    assert!(!g.obj(b).tapped);
}

#[test]
fn parting_gust_returns_the_creature_unless_the_gift_was_promised() {
    // No gift: back at the next end step with a +1/+1 counter.
    let mut g = table();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Parting Gust");
    cast_with(&mut g, Action::Cast(c), &mut first);
    assert_eq!(g.obj(b).zone, Zone::Exile);
    advance(&mut g, |g| g.turn > 3);
    assert_eq!((g.obj(b).zone, g.obj(b).controller), (Zone::Battlefield, 1));
    assert_eq!(g.power(b), 3);
    // Gift promised: the opponent gets a tapped Fish and the creature stays exiled. 4 seats: the
    // caster picks which opponent gets the gift.
    let mut g = table_n(4, false);
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Parting Gust");
    cast_with(
        &mut g,
        Action::CastKicked(c),
        &mut |g: &Game| match (&g.pending, &g.decision) {
            (Pending::Decide(0), Some(Decision::ChooseOpponent { .. })) => Action::ChoosePlayer(3),
            _ => {
                let want = Action::Target(Target::Object(b));
                if g.legal_actions().contains(&want) {
                    want
                } else {
                    first(g)
                }
            }
        },
    );
    let fish = tokens(&g, 3, "Fish");
    assert_eq!(fish.len(), 1);
    assert!(g.obj(fish[0]).tapped);
    assert!(tokens(&g, 1, "Fish").is_empty() && tokens(&g, 2, "Fish").is_empty());
    advance(&mut g, |g| g.turn > 3);
    assert_eq!(g.obj(b).zone, Zone::Exile);
}

// ---- graveyard ----

#[test]
fn helping_hand_returns_a_small_creature_tapped() {
    let mut g = table();
    let small = grave(&mut g, 0, "Grizzly Bears");
    let big = grave(&mut g, 0, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Helping Hand");
    act(&mut g, Action::Cast(c));
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Target(Target::Object(small))));
    assert!(!legal.contains(&Action::Target(Target::Object(big))));
    act(&mut g, Action::Target(Target::Object(small)));
    settle(&mut g, &mut first);
    assert_eq!(g.obj(small).zone, Zone::Battlefield);
    assert!(g.obj(small).tapped);
}

#[test]
fn egon_exiles_two_or_is_sacrificed_and_throne_mills_and_draws() {
    // Two cards in the graveyard: both exiled, Egon stays.
    let mut g = table();
    let egon = put(&mut g, 0, "Egon, God of Death // Throne of Death");
    let a = grave(&mut g, 0, "Opt");
    let b = grave(&mut g, 0, "Shock");
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Draw);
    assert_eq!((g.obj(a).zone, g.obj(b).zone), (Zone::Exile, Zone::Exile));
    assert_eq!(g.obj(egon).zone, Zone::Battlefield);
    // One card: Egon is sacrificed and you draw (plus the draw step's).
    let mut g = table();
    let egon = put(&mut g, 0, "Egon, God of Death // Throne of Death");
    grave(&mut g, 0, "Opt");
    let h = g.players[0].hand.len();
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(g.obj(egon).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), h + 2);
    // Throne of Death: cast for {B}; mills at upkeep; {2}{B}, {T}, exile a creature card: draw.
    let mut g = table();
    let t = hand(&mut g, 0, "Egon, God of Death // Throne of Death");
    cast_with(&mut g, Action::CastModal(t, 1), &mut first);
    assert!(g.types_of(t).artifact && !g.types_of(t).creature);
    let bears = grave(&mut g, 0, "Grizzly Bears");
    let h = g.players[0].hand.len();
    assert!(!g.legal_actions().contains(&Action::Activate(t, 0)));
    cast_with(&mut g, Action::ActivateWith(t, 0, bears), &mut first);
    assert_eq!(g.players[0].hand.len(), h + 1);
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    let gy = g.players[0].graveyard.len();
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Draw);
    assert_eq!(g.players[0].graveyard.len(), gy + 1);
}

// ---- creatures ----

#[test]
fn claim_jumper_fetches_plains_while_an_opponent_has_more_lands() {
    let mut g = table();
    // Seat 0: 25 lands, seat 1: 27 -> two searches (25 -> 26 -> 27 stops after the second).
    put(&mut g, 1, "Plains");
    put(&mut g, 1, "Plains");
    let before = g.permanents(0).filter(|&x| g.types_of(x).land).count();
    let c = hand(&mut g, 0, "Claim Jumper");
    cast_with(&mut g, Action::Cast(c), &mut first);
    let after = g.permanents(0).filter(|&x| g.types_of(x).land).count();
    assert_eq!(after, before + 2);
    // Only one more land: one search.
    let mut g = table();
    put(&mut g, 1, "Plains");
    let before = g.permanents(0).filter(|&x| g.types_of(x).land).count();
    let c = hand(&mut g, 0, "Claim Jumper");
    cast_with(&mut g, Action::Cast(c), &mut first);
    assert_eq!(
        g.permanents(0).filter(|&x| g.types_of(x).land).count(),
        before + 1
    );
    // Equal lands: no search.
    let mut g = table();
    let before = g.permanents(0).filter(|&x| g.types_of(x).land).count();
    let c = hand(&mut g, 0, "Claim Jumper");
    cast_with(&mut g, Action::Cast(c), &mut first);
    assert_eq!(g.permanents(0).filter(|&x| g.types_of(x).land).count(), before);
}

/// To seat 0's beginning of combat with the trigger answered by `f`.
fn to_combat(g: &mut Game, f: &mut dyn FnMut(&Game) -> Action) {
    for _ in 0..200 {
        if g.step == Step::BeginCombat
            && g.items.is_empty()
            && g.triggered.is_empty()
            && !matches!(g.pending, Pending::Decide(_) | Pending::ChooseTarget(_))
        {
            return;
        }
        let a = match g.pending {
            Pending::Decide(_) | Pending::ChooseTarget(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
    panic!("no combat");
}

#[test]
fn desecration_demon_asks_each_opponent_in_turn_until_one_sacrifices() {
    for (answers, sacrificer) in [(vec![false, true], Some(2)), (vec![false, false, false], None)] {
        let mut g = table_n(4, true);
        let demon = put(&mut g, 0, "Desecration Demon");
        let bears: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
        let mut asked = Vec::new();
        let mut ans = answers.clone().into_iter();
        to_combat(&mut g, &mut |g: &Game| match (&g.pending, &g.decision) {
            (Pending::Decide(q), Some(Decision::May)) => {
                asked.push(*q);
                if ans.next().unwrap() {
                    Action::Yes
                } else {
                    Action::No
                }
            }
            _ => first(g),
        });
        let n = answers.len();
        assert_eq!(asked, vec![1, 2, 3][..n].to_vec());
        for (i, &b) in bears.iter().enumerate() {
            let gone = g.obj(b).zone == Zone::Graveyard;
            assert_eq!(gone, sacrificer == Some(i + 1), "seat {}", i + 1);
        }
        assert_eq!(g.obj(demon).tapped, sacrificer.is_some());
        assert_eq!(g.power(demon), if sacrificer.is_some() { 7 } else { 6 });
    }
    // Two players: the opponent is asked; an opponent with no creature isn't.
    let mut g = table();
    let demon = put(&mut g, 0, "Desecration Demon");
    to_combat(&mut g, &mut |g: &Game| panic!("asked {:?}", g.decision));
    assert!(!g.obj(demon).tapped);
}

#[test]
fn haliya_gains_on_entries_and_draws_after_three_life() {
    let mut g = table();
    let c = hand(&mut g, 0, "Haliya, Guided by Light");
    let life = g.players[0].life;
    cast_with(&mut g, Action::Cast(c), &mut first);
    assert_eq!(g.players[0].life, life + 1);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, Action::Cast(bears), &mut first);
    let stone = hand(&mut g, 0, "Mind Stone");
    cast_with(&mut g, Action::Cast(stone), &mut first);
    assert_eq!(g.players[0].life, life + 3);
    let h = g.players[0].hand.len();
    advance(&mut g, |g| g.step == Step::Cleanup || g.turn > 3);
    assert_eq!(g.players[0].hand.len(), h + 1);
    // Two life only: no draw.
    let mut g = table();
    let c = hand(&mut g, 0, "Haliya, Guided by Light");
    cast_with(&mut g, Action::Cast(c), &mut first);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, Action::Cast(bears), &mut first);
    let h = g.players[0].hand.len();
    advance(&mut g, |g| g.step == Step::Cleanup || g.turn > 3);
    assert_eq!(g.players[0].hand.len(), h);
    // Warp {W}.
    let mut g = table();
    let c = hand(&mut g, 0, "Haliya, Guided by Light");
    assert!(g.legal_actions().contains(&Action::CastAlternative(c)));
}

#[test]
fn hunted_bonebrute_gives_dogs_to_the_target_and_drains_every_opponent() {
    let mut g = table_n(4, false);
    let c = hand(&mut g, 0, "Hunted Bonebrute");
    cast_with(&mut g, Action::Cast(c), &mut |g: &Game| {
        let legal = g.legal_actions();
        assert!(!legal.contains(&Action::Target(Target::Player(0))), "an opponent");
        Action::Target(Target::Player(2))
    });
    let dogs: Vec<usize> = (0..4).map(|p| tokens(&g, p, "Dog").len()).collect();
    assert_eq!(dogs, vec![0, 0, 2, 0]);
    let d = tokens(&g, 2, "Dog")[0];
    assert_eq!((g.power(d), g.toughness(d)), (1, 1));
    assert!(g.colors_of(d)[0]);
    let life: Vec<i32> = (0..4).map(|p| g.players[p].life).collect();
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, Action::Cast(bolt), &mut |g: &Game| {
        let want = Action::Target(Target::Object(c));
        if g.legal_actions().contains(&want) {
            want
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    let lost: Vec<i32> = (0..4).map(|p| life[p] - g.players[p].life).collect();
    assert_eq!(lost, vec![0, 3, 3, 3]);
    // Disguise: cast face down for {3}; it has ward {2} while face down.
    let mut g = table();
    let c = hand(&mut g, 0, "Hunted Bonebrute");
    cast_with(&mut g, Action::CastAlternative(c), &mut first);
    assert!(g.obj(c).face_down && g.obj(c).zone == Zone::Battlefield);
    let shock = hand(&mut g, 1, "Lightning Bolt");
    let mine = hand(&mut g, 0, "Mind Stone");
    act(&mut g, Action::Cast(mine));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(shock));
    act(&mut g, Action::Target(Target::Object(c)));
    let mut ward = false;
    settle(&mut g, &mut |g: &Game| {
        if matches!(g.decision, Some(Decision::PayWard { .. })) {
            ward = true;
            return Action::No;
        }
        first(g)
    });
    assert!(ward, "ward {{2}} was asked");
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
}

#[test]
fn lupine_prototype_and_relic_golem_fight_only_when_allowed() {
    // Lupine Prototype: every hand has cards -> can't attack; an empty hand anywhere -> can.
    for empty in [false, true] {
        let mut g = table();
        tap_all_creatures(&mut g);
        let l = put(&mut g, 0, "Lupine Prototype");
        put(&mut g, 0, "Savannah Lions"); // so there's a declare-attackers step
        hand(&mut g, 0, "Opt");
        if empty {
            g.players[1].hand.clear();
        } else {
            hand(&mut g, 1, "Opt");
        }
        to_attacks(&mut g, 1);
        assert_eq!(can_attack(&g, l), empty);
    }
    // Relic Golem: an opponent with eight cards in their graveyard.
    for n in [7, 8] {
        let mut g = table();
        tap_all_creatures(&mut g);
        let r = put(&mut g, 0, "Relic Golem");
        put(&mut g, 0, "Savannah Lions");
        for _ in 0..n {
            grave(&mut g, 1, "Opt");
        }
        to_attacks(&mut g, 1);
        assert_eq!(can_attack(&g, r), n == 8);
    }
    // Relic Golem's mill: only the target (4 seats).
    let mut g = table_n(4, false);
    let r = put(&mut g, 0, "Relic Golem");
    let before: Vec<usize> = (0..4).map(|p| g.players[p].graveyard.len()).collect();
    cast_with(&mut g, Action::Activate(r, 0), &mut |_| {
        Action::Target(Target::Player(3))
    });
    let after: Vec<usize> = (0..4).map(|p| g.players[p].graveyard.len() - before[p]).collect();
    assert_eq!(after, vec![0, 0, 0, 2]);
}

#[test]
fn nyxathid_shrinks_with_the_chosen_opponents_hand() {
    // Two players: the opponent, no question.
    let mut g = table();
    g.players[1].hand.clear();
    for _ in 0..3 {
        hand(&mut g, 1, "Opt");
    }
    let c = hand(&mut g, 0, "Nyxathid");
    cast_with(&mut g, Action::Cast(c), &mut |g: &Game| {
        panic!("asked {:?}", g.decision)
    });
    let h = g.players[1].hand.len() as i32;
    assert_eq!((g.power(c), g.toughness(c)), (7 - h, 7 - h));
    // Four players: the controller chooses an opponent (seat 2 here).
    let mut g = table_n(4, false);
    g.players[2].hand.clear();
    for _ in 0..4 {
        hand(&mut g, 2, "Opt");
    }
    g.players[1].hand.clear();
    let c = hand(&mut g, 0, "Nyxathid");
    let mut chooser = None;
    act(&mut g, Action::Cast(c));
    settle(&mut g, &mut |g: &Game| match (&g.pending, &g.decision) {
        (Pending::Decide(p), Some(Decision::ChooseOpponent { .. })) => {
            chooser = Some(*p);
            assert!(!g.legal_actions().contains(&Action::ChoosePlayer(0)));
            Action::ChoosePlayer(2)
        }
        _ => first(g),
    });
    // The choice is asked at the next priority.
    if chooser.is_none() {
        for _ in 0..5 {
            if let (Pending::Decide(p), Some(Decision::ChooseOpponent { .. })) = (&g.pending, &g.decision) {
                chooser = Some(*p);
                act(&mut g, Action::ChoosePlayer(2));
                break;
            }
            act(&mut g, Action::PassPriority);
        }
    }
    assert_eq!(chooser, Some(0));
    let h = g.players[2].hand.len() as i32;
    assert_eq!(h, 4);
    assert_eq!((g.power(c), g.toughness(c)), (3, 3));
    // Its toughness drops to 0 when the chosen player's hand reaches seven.
    for _ in 0..3 {
        hand(&mut g, 2, "Opt");
    }
    settle(&mut g, &mut first);
    act(&mut g, Action::PassPriority);
    assert_ne!(g.obj(c).zone, Zone::Battlefield);
}

#[test]
fn phyrexian_soulgorger_eats_a_creature_or_itself() {
    for pay in [true, false] {
        let mut g = table();
        let s = put(&mut g, 0, "Phyrexian Soulgorger");
        let b = put(&mut g, 0, "Grizzly Bears");
        g.start_turn(5, 0);
        advance(&mut g, |g| matches!(g.decision, Some(Decision::May)));
        act(&mut g, if pay { Action::Yes } else { Action::No });
        settle(&mut g, &mut |g: &Game| {
            let want = Action::Pick(b);
            if g.legal_actions().contains(&want) {
                want
            } else {
                first(g)
            }
        });
        assert_eq!(g.obj(s).zone == Zone::Battlefield, pay);
        assert_eq!(g.obj(b).zone == Zone::Battlefield, !pay);
        assert_eq!(
            g.obj(s).kind_counters,
            if pay { 1 } else { g.obj(s).kind_counters }
        );
    }
    // Too few creatures for the age: sacrificed with no question.
    let mut g = table();
    tap_all_creatures(&mut g);
    for c in g.battlefield.clone() {
        if g.types_of(c).creature {
            g.objects[c.0 as usize].zone = Zone::Exile;
        }
    }
    g.battlefield
        .retain(|&c| g.objects[c.0 as usize].zone == Zone::Battlefield);
    let s = put(&mut g, 0, "Phyrexian Soulgorger");
    g.objects[s.0 as usize].kind_counters = 1; // the second age counter makes two
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Draw);
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
}

#[test]
fn shakedown_heavy_asks_the_defending_player() {
    for (multi, yes) in [(false, true), (false, false), (true, true)] {
        let n = if multi { 4 } else { 2 };
        let mut g = table_n(n, multi);
        tap_all_creatures(&mut g);
        let s = put(&mut g, 0, "Shakedown Heavy");
        let target = n - 1;
        to_attacks(&mut g, target);
        act(
            &mut g,
            if multi {
                Action::AttackPlayer(s, target)
            } else {
                Action::Attack(s)
            },
        );
        act(&mut g, Action::FinishAttacks);
        let h = g.players[0].hand.len();
        let life = g.players[target].life;
        let mut asked = Vec::new();
        for _ in 0..300 {
            if g.step == Step::Main2 {
                break;
            }
            let a = match (&g.pending, &g.decision) {
                (Pending::Decide(q), Some(Decision::May)) => {
                    asked.push(*q);
                    if yes {
                        Action::Yes
                    } else {
                        Action::No
                    }
                }
                (Pending::DeclareBlockers(_), _) => Action::FinishBlocks,
                (Pending::Decide(_) | Pending::ChooseTarget(_), _) => first(&g),
                _ => Action::PassPriority,
            };
            act(&mut g, a);
        }
        assert_eq!(asked, vec![target], "multi {multi}");
        if yes {
            assert_eq!(g.players[0].hand.len(), h + 1);
            assert!(!g.obj(s).tapped);
            assert_eq!(g.players[target].life, life);
        } else {
            assert_eq!(g.players[0].hand.len(), h);
            assert_eq!(g.players[target].life, life - 6);
        }
    }
}

#[test]
fn traxos_untaps_only_on_historic_spells() {
    let mut g = table();
    let t = hand(&mut g, 0, "Traxos, Scourge of Kroog");
    cast_with(&mut g, Action::Cast(t), &mut first);
    assert!(g.obj(t).tapped, "enters tapped");
    let opt = hand(&mut g, 0, "Opt");
    cast_with(&mut g, Action::Cast(opt), &mut first);
    assert!(g.obj(t).tapped, "Opt isn't historic");
    let stone = hand(&mut g, 0, "Mind Stone");
    cast_with(&mut g, Action::Cast(stone), &mut first);
    assert!(!g.obj(t).tapped, "an artifact spell untaps it");
    g.objects[t.0 as usize].tapped = true;
    let legend = hand(&mut g, 0, "Kogla, the Titan Ape");
    cast_with(&mut g, Action::Cast(legend), &mut first);
    assert!(!g.obj(t).tapped, "a legendary spell untaps it");
    // Doesn't untap in its controller's untap step.
    g.objects[t.0 as usize].tapped = true;
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    assert!(g.obj(t).tapped);
}

#[test]
fn waning_wurm_vanishes_after_two_upkeeps() {
    let mut g = table();
    let w = hand(&mut g, 0, "Waning Wurm");
    cast_with(&mut g, Action::Cast(w), &mut first);
    assert_eq!(g.power(w), 7);
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(g.obj(w).zone, Zone::Battlefield);
    g.start_turn(7, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(g.obj(w).zone, Zone::Graveyard);
}

#[test]
fn woolly_razorback_thaws_one_block_at_a_time() {
    let mut g = table();
    let w = hand(&mut g, 0, "Woolly Razorback");
    cast_with(&mut g, Action::Cast(w), &mut first);
    assert_eq!(g.obj(w).kind_counters, 3);
    assert!(g.keywords(w).has(Keywords::DEFENDER));
    g.objects[w.0 as usize].since_turn = 0;
    tap_all_creatures(&mut g);
    g.objects[w.0 as usize].tapped = false;
    put(&mut g, 0, "Savannah Lions");
    to_attacks(&mut g, 1);
    assert!(!can_attack(&g, w), "defender");
    // It blocks: an ice counter comes off (two to one) and it deals no combat damage.
    g.objects[w.0 as usize].kind_counters = 2;
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.turn > 3);
    g.start_turn(4, 1);
    let bears = put(&mut g, 1, "Grizzly Bears");
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(1));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    for _ in 0..50 {
        if g.pending == Pending::DeclareBlockers(0) {
            break;
        }
        act(&mut g, Action::PassPriority);
    }
    act(
        &mut g,
        Action::Block {
            blocker: w,
            attacker: bears,
        },
    );
    act(&mut g, Action::FinishBlocks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.obj(w).kind_counters, 1);
    assert_eq!(
        g.obj(bears).zone,
        Zone::Battlefield,
        "still iced: no combat damage"
    );
    assert!(g.keywords(w).has(Keywords::DEFENDER));
    // The last counter off: a 7/7 without defender.
    g.objects[w.0 as usize].kind_counters = 0;
    assert!(!g.keywords(w).has(Keywords::DEFENDER));
}
