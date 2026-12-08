//! The identity-breaking 2-player bug batch (bugs-2p): one test per item of
//! ~/bolt-handoff/merger/phase2/bugs2p_list.md. Each failed before its fix. These change 2-player
//! play, so they wait for Adam's approval before merging anywhere.
#![allow(dead_code)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Decision, Game, ObjId, Pending, Step, Target, Zone};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// A 2-player Commander game on the CMD pool (99 Plains each), player 0's first main phase on
/// turn 3, five of each basic for both players.
fn table() -> Game {
    let plains = vec![cid("Plains"); 99];
    let mut g = Game::new_commander(
        set("CMD").unwrap().defs.clone(),
        [&plains, &plains],
        [cid("Bello, Bard of the Brambles"), cid("Ms. Bumbleflower")],
        7,
        0,
    );
    g.auto_pass = false;
    for p in 0..2 {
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
    g.objects[c.0 as usize].since_turn = 0;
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

fn cast_with(g: &mut Game, a: Action, f: &mut dyn FnMut(&Game) -> Action) {
    act(g, a);
    settle(g, f);
}

/// Every legal action is accepted by `apply` (nothing offered and then rolled back).
fn all_legal_apply(g: &Game) {
    for a in g.legal_actions() {
        let mut h = g.clone();
        assert!(h.apply(a).is_ok(), "{a:?} was offered but is illegal");
    }
}

// ---- 2. Yawgmoth's Will: a graveyard spell with no legal target isn't offered (CR 601.2c) ----

#[test]
fn item2_yawgmoths_will_offers_only_castable_targeted_spells() {
    let mut g = table();
    let murder = grave(&mut g, 0, "Doom Blade");
    let whisper = grave(&mut g, 0, "Night's Whisper");
    let c = hand(&mut g, 0, "Yawgmoth's Will");
    cast_with(&mut g, Action::Cast(c), &mut first);
    let legal = g.legal_actions();
    let cast = bolt_core::game::YAWGMOTH_CAST;
    assert!(legal.contains(&Action::CastFromGraveyardAs(whisper, cast)));
    assert!(
        !legal.contains(&Action::CastFromGraveyardAs(murder, cast)),
        "no creature to target: Doom Blade can't be cast"
    );
    // With a creature it can.
    put(&mut g, 1, "Grizzly Bears");
    assert!(g
        .legal_actions()
        .contains(&Action::CastFromGraveyardAs(murder, cast)));
}

// ---- 3. A phased-out permanent's statics don't apply (CR 702.26b) ----

#[test]
fn item3_a_phased_out_anthem_stops_applying() {
    let mut g = table();
    let anthem = put(&mut g, 0, "Anthem of Champions");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(g.power(bears), 3);
    let c = hand(&mut g, 0, "Clever Concealment");
    cast_with(&mut g, Action::Cast(c), &mut |g: &Game| {
        let legal = g.legal_actions();
        let want = Action::Target(Target::Object(anthem));
        if legal.contains(&want) {
            return want;
        }
        *legal
            .iter()
            .find(|a| !matches!(a, Action::Target(_)))
            .unwrap_or(&legal[0])
    });
    assert!(g.phased_out_now(anthem));
    assert!(!g.phased_out_now(bears));
    assert_eq!(
        g.power(bears),
        2,
        "the phased-out Anthem doesn't exist (CR 702.26b)"
    );
    g.check_invariants().unwrap();
    // It phases back in at its controller's next untap step and applies again.
    g.start_turn(5, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    assert!(!g.phased_out_now(anthem));
    assert_eq!(g.power(bears), 3);
    g.check_invariants().unwrap();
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

// ---- 4. A target-dependent cost increase is in the pre-target affordability (CR 601.2f) ----

#[test]
fn item4_charix_tax_is_priced_before_targets() {
    // Exactly {3}{B}: Deadly Rollick can't pay Charix's {2} more, and Charix is the only creature.
    let mut g = table();
    leave_untapped(&mut g, 0, &[("Swamp", 1), ("Plains", 3)]);
    let charix = put(&mut g, 1, "Charix, the Raging Isle");
    let c = hand(&mut g, 0, "Deadly Rollick");
    assert!(
        !g.legal_actions().contains(&Action::Cast(c)),
        "no affordable target"
    );
    all_legal_apply(&g);
    // With another creature: castable, and Charix isn't offered as its target.
    let bears = put(&mut g, 1, "Grizzly Bears");
    assert!(g.legal_actions().contains(&Action::Cast(c)));
    act(&mut g, Action::Cast(c));
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Target(Target::Object(bears))));
    assert!(!legal.contains(&Action::Target(Target::Object(charix))));
    // With {2} more it can target Charix.
    let mut g = table();
    leave_untapped(&mut g, 0, &[("Swamp", 1), ("Plains", 5)]);
    let charix = put(&mut g, 1, "Charix, the Raging Isle");
    let c = hand(&mut g, 0, "Deadly Rollick");
    act(&mut g, Action::Cast(c));
    assert!(g
        .legal_actions()
        .contains(&Action::Target(Target::Object(charix))));
}

// ---- 5. Bonus Round: the player who cast the spell copies it (CR 707.10) ----

#[test]
fn item5_bonus_round_copy_is_the_casters() {
    use bolt_core::game::StackKind;
    let mut g = table();
    let br = hand(&mut g, 0, "Bonus Round");
    cast_with(&mut g, Action::Cast(br), &mut first);
    let mine = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(mine));
    act(&mut g, Action::Target(Target::Player(1)));
    // Player 0's own copy trigger: resolve it, keeping the copy's targets.
    let copies = |g: &Game| {
        g.items
            .iter()
            .filter(|i| i.kind == StackKind::SpellCopy)
            .map(|i| i.controller)
            .collect::<Vec<_>>()
    };
    for _ in 0..20 {
        if !copies(&g).is_empty() {
            break;
        }
        let a = if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            first(&g)
        };
        act(&mut g, a);
    }
    assert_eq!(copies(&g), vec![0]);
    // Player 1 answers with a Bolt of their own: their copy.
    while g.pending != Pending::Priority(1) {
        act(&mut g, Action::PassPriority);
        assert!(
            !g.items.is_empty(),
            "player 1 never got priority with the spell on the stack"
        );
    }
    let theirs = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::Cast(theirs));
    act(&mut g, Action::Target(Target::Player(0)));
    for _ in 0..20 {
        if copies(&g).len() > 1 {
            break;
        }
        let a = if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            first(&g)
        };
        act(&mut g, a);
    }
    assert_eq!(
        copies(&g),
        vec![0, 1],
        "the copy of player 1's Bolt is player 1's"
    );
}

// ---- 14. Will of the Abzan: "any number of target opponents" includes none (CR 601.2c, 115.1) ----

#[test]
fn item14_will_of_the_abzan_may_target_no_opponent() {
    let mut g = table();
    let ghoul = put(&mut g, 1, "Hungry Ghoul");
    let will = hand(&mut g, 0, "Will of the Abzan");
    act(&mut g, Action::CastModal(will, 0));
    assert!(matches!(g.pending, Pending::ChooseTarget(_)));
    assert!(
        g.legal_actions().contains(&Action::No),
        "zero target opponents is a choice"
    );
    act(&mut g, Action::No);
    settle(&mut g, &mut first);
    assert_eq!(g.obj(will).zone, Zone::Graveyard);
    assert_eq!(g.obj(ghoul).zone, Zone::Battlefield);
    assert_eq!(g.players[1].life, 40);
    // Both modes (with a commander): the creature card, and no opponent.
    let back = grave(&mut g, 0, "Vampire Gourmand");
    let will = hand(&mut g, 0, "Will of the Abzan");
    let bello = g.commanders[0].expect("a commander");
    cast_with(&mut g, Action::Cast(bello), &mut first);
    act(&mut g, Action::CastModal(will, 2));
    act(&mut g, Action::Target(Target::Object(back)));
    assert!(g.legal_actions().contains(&Action::No));
    act(&mut g, Action::No);
    settle(&mut g, &mut first);
    assert_eq!(g.obj(back).zone, Zone::Battlefield);
    assert_eq!(g.players[1].life, 40);
}

// ---- 6. Humble Defector targets the opponent (CR 115.1, 602.2b) ----

#[test]
fn item6_humble_defector_targets_an_opponent() {
    let mut g = table();
    let hd = put(&mut g, 0, "Humble Defector");
    put(&mut g, 1, "Crystal Barricade");
    assert!(
        !g.legal_actions().contains(&Action::Activate(hd, 0)),
        "a hexproof opponent can't be the target"
    );
    let mut g = table();
    let hd = put(&mut g, 0, "Humble Defector");
    let before = g.players[0].hand.len();
    act(&mut g, Action::Activate(hd, 0));
    assert_eq!(g.legal_actions(), vec![Action::Target(Target::Player(1))]);
    act(&mut g, Action::Target(Target::Player(1)));
    settle(&mut g, &mut first);
    assert_eq!(g.players[0].hand.len(), before + 2);
    assert_eq!(g.obj(hd).controller, 1);
}

/// Player 0's creatures attack: `at` a planeswalker (or the player with `None`), then on to
/// player 1's priority in the declare attackers step with the stack empty.
fn attack(g: &mut Game, attackers: &[ObjId], at: Option<ObjId>) {
    while g.pending != Pending::DeclareAttackers(0) {
        act(g, Action::PassPriority);
    }
    for &a in attackers {
        act(
            g,
            at.map_or(Action::Attack(a), |w| Action::AttackPlaneswalker(a, w)),
        );
    }
    act(g, Action::FinishAttacks);
    settle(g, &mut first);
    while g.pending != Pending::Priority(1) {
        act(g, Action::PassPriority);
    }
    assert_eq!(g.step, Step::DeclareAttackers);
}

fn walker(g: &mut Game, p: usize) -> ObjId {
    let w = put(g, p, "Garruk, Cursed Huntsman");
    g.objects[w.0 as usize].loyalty = 5;
    w
}

// ---- 7. Iridescent Vinelasher's landfall damage targets an opponent ----

#[test]
fn item7_vinelasher_targets_only_an_opponent() {
    let mut g = table();
    put(&mut g, 0, "Iridescent Vinelasher");
    let land = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(land));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.legal_actions(), vec![Action::Target(Target::Player(1))]);
}

// ---- 9. Stalking Leonin exiles only a creature attacking you (CR 506.2, 508.1b) ----

#[test]
fn item9_stalking_leonin_ignores_attackers_at_your_planeswalker() {
    let mut g = table();
    let leonin = put(&mut g, 1, "Stalking Leonin");
    let w = walker(&mut g, 1);
    let lions = put(&mut g, 0, "Savannah Lions");
    attack(&mut g, &[lions], Some(w));
    assert!(
        !g.legal_actions().contains(&Action::Activate(leonin, 0)),
        "the Lions attack Garruk, not you"
    );
    let mut g = table();
    let leonin = put(&mut g, 1, "Stalking Leonin");
    let lions = put(&mut g, 0, "Savannah Lions");
    attack(&mut g, &[lions], None);
    assert!(g.legal_actions().contains(&Action::Activate(leonin, 0)));
}

// ---- 10. Curse of Opulence: a player is attacked only by creatures attacking them ----

#[test]
fn item10_curse_of_opulence_ignores_attacks_on_planeswalkers() {
    let gold = |g: &Game| {
        g.battlefield
            .iter()
            .filter(|&&x| g.obj(x).controller == 0 && g.def_of(x).name == "Gold")
            .count()
    };
    let mut g = table();
    let curse = put(&mut g, 0, "Curse of Opulence");
    g.objects[curse.0 as usize].enchanted_player = Some(1);
    let w = walker(&mut g, 1);
    let lions = put(&mut g, 0, "Savannah Lions");
    attack(&mut g, &[lions], Some(w));
    assert_eq!(gold(&g), 0, "only Garruk was attacked");
    let mut g = table();
    let curse = put(&mut g, 0, "Curse of Opulence");
    g.objects[curse.0 as usize].enchanted_player = Some(1);
    let lions = put(&mut g, 0, "Savannah Lions");
    attack(&mut g, &[lions], None);
    assert_eq!(gold(&g), 1);
}

// ---- 11. "Each player discards" made on the opponent's turn: APNAP (CR 101.4) ----

#[test]
fn item11_geier_reach_discards_in_apnap_order() {
    let mut g = table();
    let geier = put(&mut g, 0, "Geier Reach Sanitarium");
    for p in 0..2 {
        hand(&mut g, p, "Grizzly Bears");
    }
    // Player 1's turn: player 0 activates it in their main phase.
    g.start_turn(4, 1);
    while !(g.step == Step::Main1 && g.pending == Pending::Priority(1)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(0));
    act(&mut g, Action::Activate(geier, 0));
    let mut order = Vec::new();
    for _ in 0..50 {
        match g.pending {
            Pending::Decide(p) => {
                if matches!(g.decision, Some(Decision::Discard { .. })) {
                    order.push(p);
                }
                let a = first(&g);
                act(&mut g, a);
            }
            Pending::Priority(_) if !g.items.is_empty() => {
                act(&mut g, Action::PassPriority);
            }
            _ => break,
        }
    }
    assert_eq!(order, vec![1, 0], "the active player chooses first");
}

// ---- 12. A promised gift card is a gift given (CR 702.174, Jolly Gerbils) ----

#[test]
fn item12_dawns_truce_and_peerless_recycling_give_gifts() {
    let mut g = table();
    put(&mut g, 0, "Jolly Gerbils");
    let truce = hand(&mut g, 0, "Dawn's Truce");
    let (mine, theirs) = (g.players[0].hand.len(), g.players[1].hand.len());
    cast_with(&mut g, Action::CastKicked(truce), &mut first);
    assert_eq!(g.players[1].hand.len(), theirs + 1, "the gift card");
    assert_eq!(g.players[0].hand.len(), mine - 1 + 1, "Jolly Gerbils draws");
    let a = grave(&mut g, 0, "Grizzly Bears");
    let b = grave(&mut g, 0, "Savannah Lions");
    let pr = hand(&mut g, 0, "Peerless Recycling");
    let (mine, theirs) = (g.players[0].hand.len(), g.players[1].hand.len());
    cast_with(&mut g, Action::CastKicked(pr), &mut first);
    assert_eq!(g.obj(a).zone, Zone::Hand);
    assert_eq!(g.obj(b).zone, Zone::Hand);
    assert_eq!(g.players[1].hand.len(), theirs + 1);
    assert_eq!(
        g.players[0].hand.len(),
        mine - 1 + 2 + 1,
        "two cards back and the Gerbils' draw"
    );
}

// ---- 13. The Elf Warrior token is green (CR 111.4, 105.2) ----

#[test]
fn item13_elf_warrior_tokens_are_green() {
    let mut g = table();
    put(&mut g, 0, "Elfsworn Giant");
    let land = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g, &mut first);
    let elf = *g
        .battlefield
        .iter()
        .find(|&&x| g.def_of(x).name == "Elf Warrior")
        .expect("an Elf Warrior token");
    assert_eq!(g.colors_of(elf), [false, false, false, false, true]);
}
