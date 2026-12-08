//! Lane MA (multiplayer): cards that played a two-player approximation at 3+ seats on p2-r5
//! (census: ~/bolt-handoff/merger/phase2/mp_census_p2r5.md). Each test sets a 4-seat Commander
//! table and asserts who pays, who chooses and who is asked. Seat 0 is the active player unless a
//! test says otherwise; seats 1, 2 and 3 follow in turn order.
#![allow(dead_code)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, CommanderOptions, Decision, Game, ObjId, Pending, PlayerPurpose, Step, Zone};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// A 4-seat Commander game on the CMD pool (99 Plains each) at seat 0's first main phase on turn 3:
/// every seat has 5 of each basic land; nothing is auto-passed. `multi_combat`: per-attacker
/// combat (phase 1c).
fn game4(multi_combat: bool) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = vec![&plains; 4];
    let cmds = [
        cid("Bello, Bard of the Brambles"),
        cid("Ms. Bumbleflower"),
        cid("Glarb, Calamity's Augur"),
        cid("Kaalia of the Vast"),
    ];
    let cm: Vec<&[usize]> = cmds.iter().map(std::slice::from_ref).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; bolt_core::game::MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cm, options, 7, 0);
    g.auto_pass = false;
    g.multi_combat = multi_combat;
    for p in 0..4 {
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

fn life(g: &Game) -> Vec<i32> {
    (0..4).map(|p| g.players[p].life).collect()
}

/// Every creature on the battlefield tapped (so only the ones a test puts later can attack or
/// block).
fn tap_all_creatures(g: &mut Game) {
    for c in g.battlefield.clone() {
        if g.types_of(c).creature {
            g.objects[c.0 as usize].tapped = true;
        }
    }
}

/// Plays on until the stack is empty and nothing is being asked: priority is passed; every target
/// or decision is answered by `f` (which panics on anything it doesn't expect).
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

fn no_questions(g: &Game) -> Action {
    panic!(
        "unexpected question: {:?} {:?} {:?}",
        g.pending,
        g.decision,
        g.legal_actions()
    )
}

/// Passes priority until the active player declares attackers (combat-lite: answering the attack
/// target choice with `lite_target`).
fn to_attacks(g: &mut Game, lite_target: usize) {
    for _ in 0..50 {
        match (&g.pending, &g.decision) {
            (Pending::DeclareAttackers(_), _) => return,
            (
                Pending::Decide(_),
                Some(Decision::ChooseOpponent {
                    purpose: PlayerPurpose::AttackTarget,
                }),
            ) => {
                act(g, Action::ChoosePlayer(lite_target));
            }
            (Pending::Priority(_), _) => {
                act(g, Action::PassPriority);
            }
            _ => panic!("before attacks: {:?} {:?}", g.pending, g.decision),
        }
    }
    panic!("no attack step");
}

/// Declares `attacks` (multi_combat: `AttackPlayer`; combat-lite: `Attack`, at the chosen target),
/// then plays to the end of combat with no blocks, answering triggers' questions with `f`.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)], f: &mut dyn FnMut(&Game) -> Action) {
    to_attacks(g, attacks.first().map_or(1, |a| a.1));
    for &(c, q) in attacks {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    for _ in 0..500 {
        if g.step == Step::Main2 {
            return;
        }
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::ChooseTarget(_) | Pending::Decide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
    panic!("combat didn't end");
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

/// Taps every land `p` controls except `keep` of them.
fn lands_left(g: &mut Game, p: usize, keep: usize) {
    let lands: Vec<ObjId> = g
        .battlefield
        .iter()
        .copied()
        .filter(|&x| g.objects[x.0 as usize].controller == p && g.types_of(x).land)
        .collect();
    for (i, x) in lands.into_iter().enumerate() {
        g.objects[x.0 as usize].tapped = i >= keep;
    }
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.battlefield
        .iter()
        .filter(|&&x| {
            let o = &g.objects[x.0 as usize];
            o.controller == p && !o.tapped && g.types_of(x).land
        })
        .count()
}

fn blocks_offered(g: &Game) -> usize {
    g.legal_actions()
        .iter()
        .filter(|a| matches!(a, Action::Block { .. }))
        .count()
}

// ---- Archangel of Tithes (lane TAX): taxes per defending player ----

/// Block tax at 4 seats: each defending player pays {1} for each creature *they* block with, and
/// is checked against their own mana. Seat 1 blocks first and pays 1; seat 2 (one untapped land)
/// can still block once, paying for its own blocker only.
#[test]
fn archangel_of_tithes_block_tax_is_paid_per_defending_player() {
    let mut g = game4(true);
    let angel = put(&mut g, 0, "Archangel of Tithes");
    let a1 = put(&mut g, 0, "Savannah Lions");
    let a2 = put(&mut g, 0, "Savannah Lions");
    let b1 = put(&mut g, 1, "Grizzly Bears");
    let b2 = put(&mut g, 2, "Grizzly Bears");
    let b2b = put(&mut g, 2, "Grizzly Bears");
    lands_left(&mut g, 1, 1);
    lands_left(&mut g, 2, 1);
    to_attacks(&mut g, 3);
    for (c, q) in [(angel, 3), (a1, 1), (a2, 2)] {
        act(&mut g, Action::AttackPlayer(c, q));
    }
    act(&mut g, Action::FinishAttacks);
    let mut seen = Vec::new();
    for _ in 0..200 {
        if g.step == Step::Main2 {
            break;
        }
        let a = match g.pending {
            Pending::DeclareBlockers(1) if g.combat.as_ref().is_some_and(|c| c.blocks.is_empty()) => {
                Action::Block {
                    attacker: a1,
                    blocker: b1,
                }
            }
            Pending::DeclareBlockers(2) if !g.combat.as_ref().unwrap().is_blocking(b2) => {
                // Seat 1's blocker is already declared: seat 2 still has its own {1}.
                seen.push(blocks_offered(&g));
                Action::Block {
                    attacker: a2,
                    blocker: b2,
                }
            }
            Pending::DeclareBlockers(2) => {
                // One land, one blocker: a second blocker isn't payable.
                seen.push(blocks_offered(&g));
                Action::FinishBlocks
            }
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Decide(_) | Pending::ChooseTarget(_) => first(&g),
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    assert!(seen.len() == 2 && seen[0] > 0, "seat 2 could block: {seen:?}");
    assert_eq!(seen[1], 0, "no second blocker for seat 2");
    assert_eq!(untapped_lands(&g, 1), 0, "seat 1 paid {{1}} for its blocker");
    assert_eq!(untapped_lands(&g, 2), 0, "seat 2 paid {{1}} for its blocker");
    assert!(g.objects[b2b.0 as usize].zone == Zone::Battlefield);
}

/// Attack tax at 4 seats: "creatures can't attack you or planeswalkers you control" taxes only
/// attacks on the Archangel's controller. Seat 0 has no mana: it may attack seats 2 and 3, not 1.
#[test]
fn archangel_of_tithes_attack_tax_only_on_its_controller() {
    let mut g = game4(true);
    put(&mut g, 1, "Archangel of Tithes");
    let c = put(&mut g, 0, "Savannah Lions");
    lands_left(&mut g, 0, 0);
    to_attacks(&mut g, 1);
    let legal = g.legal_actions();
    assert!(!legal.contains(&Action::AttackPlayer(c, 1)), "{legal:?}");
    assert!(legal.contains(&Action::AttackPlayer(c, 2)), "{legal:?}");
    assert!(legal.contains(&Action::AttackPlayer(c, 3)), "{legal:?}");
    // With {1} the attack on seat 1 is allowed.
    lands_left(&mut g, 0, 1);
    assert!(g.legal_actions().contains(&Action::AttackPlayer(c, 1)));
}

// ---- Deadly Brew: each player chooses, then all sacrifice together ----

fn creatures_of(g: &Game, p: usize) -> usize {
    g.battlefield
        .iter()
        .filter(|&&x| g.objects[x.0 as usize].controller == p && g.types_of(x).creature)
        .count()
}

/// "Each player sacrifices a creature or planeswalker": every player chooses in turn order (the
/// caster first) and nothing is sacrificed until the last has chosen (CR 101.4).
#[test]
fn deadly_brew_sacrifices_every_pick_together() {
    let mut g = game4(false);
    for p in 0..4 {
        put(&mut g, p, "Grizzly Bears");
        put(&mut g, p, "Savannah Lions");
    }
    let brew = hand(&mut g, 0, "Deadly Brew");
    act(&mut g, Action::Cast(brew));
    let mut asked = Vec::new();
    settle(&mut g, &mut |g: &Game| {
        if let Some(Decision::SacrificeCreatureOrPlaneswalkerEach { .. }) = g.decision {
            let Pending::Decide(p) = g.pending else {
                unreachable!()
            };
            // Nobody has sacrificed yet: every seat still has both creatures.
            asked.push((p, (0..4).map(|q| creatures_of(g, q)).collect::<Vec<_>>()));
        }
        first(g)
    });
    let who: Vec<usize> = asked.iter().map(|a| a.0).collect();
    assert_eq!(who, vec![0, 1, 2, 3], "asked in turn order from the caster");
    for (p, counts) in &asked {
        assert_eq!(counts, &vec![2, 2, 2, 2], "seat {p} chose before any sacrifice");
    }
    assert_eq!(
        (0..4).map(|q| creatures_of(&g, q)).collect::<Vec<_>>(),
        vec![1, 1, 1, 1]
    );
}

// ---- Notion Thief: the drawing player chooses whose replacement applies ----

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// Notion Thieves under two different opponents: the drawing player chooses which one draws
/// instead, for each draw (CR 616.1). Seat 0 casts Divination; seats 1 and 2 each have a Thief.
#[test]
fn notion_thief_the_drawing_player_chooses_whose_thief() {
    let mut g = game4(false);
    put(&mut g, 1, "Notion Thief");
    put(&mut g, 2, "Notion Thief");
    let div = hand(&mut g, 0, "Divination");
    let hands: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    act(&mut g, Action::Cast(div));
    let mut asked = Vec::new();
    let mut picks = vec![2usize, 1].into_iter();
    settle(&mut g, &mut |g: &Game| match (&g.pending, &g.decision) {
        (Pending::Decide(p), Some(Decision::MaNotionThief { .. })) => {
            let mut opts: Vec<Action> = g.legal_actions();
            opts.sort_by_key(|a| format!("{a:?}"));
            asked.push((*p, opts));
            Action::ChoosePlayer(picks.next().expect("two draws"))
        }
        _ => no_questions(g),
    });
    let opts = vec![Action::ChoosePlayer(1), Action::ChoosePlayer(2)];
    assert_eq!(
        asked,
        vec![(0, opts.clone()), (0, opts)],
        "seat 0 chose twice between seats 1 and 2"
    );
    let after: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(
        after[0],
        hands[0] - 1,
        "Divination left the hand and seat 0 drew nothing"
    );
    assert_eq!(after[1], hands[1] + 1);
    assert_eq!(after[2], hands[2] + 1);
    assert_eq!(after[3], hands[3]);
}

/// Two Thieves under one opponent: no choice to make (that opponent draws instead).
#[test]
fn notion_thief_one_controller_asks_nothing() {
    let mut g = game4(false);
    put(&mut g, 1, "Notion Thief");
    put(&mut g, 1, "Notion Thief");
    let div = hand(&mut g, 0, "Divination");
    let before = hand_len(&g, 1);
    act(&mut g, Action::Cast(div));
    settle(&mut g, &mut no_questions);
    assert_eq!(hand_len(&g, 1), before + 2);
}

// ---- Myriad: each copy attacks the player or one of their planeswalkers ----

/// Scurry of Squirrels attacks seat 1. For seat 2 (who controls Jace Beleren) the controller makes
/// a copy and then chooses the player or Jace (CR 702.116a): Jace. For seat 3 (no planeswalker)
/// the copy is made and nothing more is asked.
#[test]
fn myriad_copy_may_attack_a_planeswalker_of_that_player() {
    let mut g = game4(true);
    let scurry = put(&mut g, 0, "Scurry of Squirrels");
    let jace = put(&mut g, 2, "Jace Beleren");
    g.objects[jace.0 as usize].loyalty = 3;
    to_attacks(&mut g, 1);
    act(&mut g, Action::AttackPlayer(scurry, 1));
    act(&mut g, Action::FinishAttacks);
    let mut myriad_to = Vec::new();
    let mut attack_asks = Vec::new();
    for _ in 0..300 {
        if g.step != Step::DeclareAttackers {
            break;
        }
        let a = match (&g.pending, &g.decision) {
            (_, Some(Decision::MyriadCopy { to, .. })) => {
                myriad_to.push(*to);
                Action::Yes
            }
            (Pending::Decide(p), Some(Decision::MaMyriadAttack { player, token, .. })) => {
                attack_asks.push((*p, *player, *token, g.legal_actions()));
                Action::Pick(jace)
            }
            (Pending::Decide(_) | Pending::ChooseTarget(_), _) => first(&g),
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    assert!(myriad_to.contains(&2) && myriad_to.contains(&3), "{myriad_to:?}");
    assert!(!attack_asks.is_empty(), "the planeswalker choice was asked");
    for (p, player, token, legal) in &attack_asks {
        assert_eq!((*p, *player), (0, 2), "asked of the attacker, about seat 2 only");
        assert_eq!(legal, &vec![Action::ChoosePlayer(2), Action::Pick(jace)]);
        let c = g.combat.as_ref().expect("still in combat");
        assert!(
            c.at_planeswalker.contains(&(*token, jace)),
            "the copy attacks Jace"
        );
    }
}
