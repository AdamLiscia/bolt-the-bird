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

// ---- 11b. Every "each player sacrifices / discards" choice is made in APNAP order (CR 101.4) ----

/// An `n`-seat Commander game on the CMD pool (99 Plains each), player 0's first main phase on
/// turn 3, five of each basic for every player.
fn table_seats(n: usize) -> Game {
    use bolt_core::game::{CommanderOptions, MAX_SEATS};
    if n == 2 {
        return table();
    }
    let plains = vec![cid("Plains"); 99];
    let names = [
        "Bello, Bard of the Brambles",
        "Ms. Bumbleflower",
        "Atraxa, Praetors' Voice",
        "Kenrith, the Returned King",
    ];
    let cmd: Vec<[usize; 1]> = (0..n).map(|p| [cid(names[p % names.len()])]).collect();
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let cms: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cms, options, 7, 0);
    g.auto_pass = false;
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

/// `active`'s turn `turn`, first main phase, with priority passed round to player 0.
fn player0_priority_on_turn_of(g: &mut Game, turn: u32, active: usize) {
    g.start_turn(turn, active);
    while !(g.step == Step::Main1 && g.pending == Pending::Priority(active)) {
        act(g, Action::PassPriority);
    }
    while g.pending != Pending::Priority(0) {
        act(g, Action::PassPriority);
    }
}

/// Resolves everything, answering with the first legal action, and returns the players asked a
/// decision `is` accepts, in order.
fn deciders(g: &mut Game, is: fn(&Decision) -> bool) -> Vec<usize> {
    let mut order = Vec::new();
    for _ in 0..300 {
        match g.pending {
            Pending::Decide(p) => {
                if g.decision.as_ref().is_some_and(is) {
                    order.push(p);
                }
                let a = first(g);
                act(g, a);
            }
            Pending::ChooseTarget(_) => {
                let a = first(g);
                act(g, a);
            }
            Pending::Priority(_) if !g.items.is_empty() || !g.triggered.is_empty() => {
                act(g, Action::PassPriority);
            }
            _ => break,
        }
    }
    order
}

/// Turn order from `active` round the table.
fn apnap(n: usize, active: usize) -> Vec<usize> {
    (0..n).map(|i| (active + i) % n).collect()
}

/// Player 0 blinks `name` with Ephemerate on player 1's turn; every player has two Grizzly Bears.
/// Returns who was asked a decision `is` accepts.
fn blink_on_opponents_turn(n: usize, name: &str, is: fn(&Decision) -> bool) -> Vec<usize> {
    let mut g = table_seats(n);
    let it = put(&mut g, 0, name);
    for p in 0..n {
        for _ in 0..2 {
            put(&mut g, p, "Grizzly Bears");
        }
    }
    let eph = hand(&mut g, 0, "Ephemerate");
    player0_priority_on_turn_of(&mut g, 4, 1);
    act(&mut g, Action::Cast(eph));
    act(&mut g, Action::Target(Target::Object(it)));
    deciders(&mut g, is)
}

#[test]
fn item11b_fleshbag_marauder_blinked_on_an_opponents_turn_sacrifices_in_apnap_order() {
    // The explicit pair shape: Fleshbag Marauder, Merciless Executioner, Blasphemous Edict,
    // Liliana, Dreadhorde General's -4.
    for n in [2, 4] {
        let order = blink_on_opponents_turn(n, "Fleshbag Marauder", |d| {
            matches!(d, Decision::SacrificeCreatures { .. })
        });
        assert_eq!(order, apnap(n, 1), "{n} seats: the active player first");
    }
    let order = blink_on_opponents_turn(4, "Merciless Executioner", |d| {
        matches!(d, Decision::SacrificeCreatures { .. })
    });
    assert_eq!(order, apnap(4, 1));
}

#[test]
fn item11b_plaguecrafter_blinked_on_an_opponents_turn_chooses_in_apnap_order() {
    for n in [2, 4] {
        let order = blink_on_opponents_turn(n, "Plaguecrafter", |d| {
            matches!(d, Decision::SacrificeCreatureOrPlaneswalker)
        });
        assert_eq!(order, apnap(n, 1), "{n} seats: the active player first");
    }
}

/// `name`'s trigger 0 in mode `mode`, controlled by player 0, put on the stack on player 1's turn.
fn trigger_on_opponents_turn(n: usize, name: &str, mode: usize, is: fn(&Decision) -> bool) -> Vec<usize> {
    use bolt_core::game::{StackItem, StackKind};
    let mut g = table_seats(n);
    let src = put(&mut g, 0, name);
    for p in 0..n {
        for _ in 0..2 {
            put(&mut g, p, "Grizzly Bears");
            hand(&mut g, p, "Grizzly Bears");
        }
    }
    player0_priority_on_turn_of(&mut g, 4, 1);
    g.triggered.push(StackItem {
        source: src,
        controller: 0,
        kind: StackKind::Trigger(0),
        targets: Vec::new(),
        kicked: false,
        flashback: false,
        extra: None,
        mode: Some(mode as u8),
        amount: 0,
        alt: false,
        x: 0,
        division: Vec::new(),
        source_zcc: None,
        about: None,
    });
    deciders(&mut g, is)
}

#[test]
fn item11b_mapped_and_modal_shapes_choose_in_apnap_order() {
    let sac: fn(&Decision) -> bool = |d| matches!(d, Decision::SacrificeCreatures { .. });
    let discard: fn(&Decision) -> bool = |d| matches!(d, Decision::Discard { .. });
    for n in [2, 4] {
        // Henrika's first mode ([ActivePlayer, NonActivePlayers].map: Liliana, Defiant
        // Necromancer's +2 discard is the same shape).
        let order = trigger_on_opponents_turn(n, "Henrika Domnathi // Henrika, Infernal Seer", 0, sac);
        assert_eq!(order, apnap(n, 1), "Henrika, {n} seats");
        // Rankle's "choose any number" sets: mode index m-1 for the bit set m (bit 0 discard, bit 2
        // sacrifice).
        let order = trigger_on_opponents_turn(n, "Rankle, Master of Pranks", 0, discard);
        assert_eq!(order, apnap(n, 1), "Rankle discard, {n} seats");
        let order = trigger_on_opponents_turn(n, "Rankle, Master of Pranks", 3, sac);
        assert_eq!(order, apnap(n, 1), "Rankle sacrifice, {n} seats");
        // Rankle and Torbran: bit 1 sacrifice.
        let order = trigger_on_opponents_turn(n, "Rankle and Torbran", 1, sac);
        assert_eq!(order, apnap(n, 1), "Rankle and Torbran, {n} seats");
    }
}

#[test]
fn item11b_no_each_player_choice_script_starts_with_its_controller() {
    // Every script whose "each player" discard / sacrifice was [You, EachOpponent].
    let cs = set("CMD").unwrap();
    for name in [
        "Blasphemous Edict",
        "Liliana, Dreadhorde General",
        "Plaguecrafter",
        "Rankle, Master of Pranks",
        "Rankle and Torbran",
        "Merciless Executioner",
        "Henrika Domnathi // Henrika, Infernal Seer",
        "Liliana, Heretical Healer // Liliana, Defiant Necromancer",
        "Fleshbag Marauder",
        "Geier Reach Sanitarium",
    ] {
        let d = format!("{:?}", cs.defs[cid(name)]);
        for bad in [
            "SacrificeCreatures { who: You",
            "Discard { who: You",
            "ElseDiscard { who: You",
        ] {
            assert!(!d.contains(bad), "{name}: {bad}");
        }
        assert!(d.contains("who: NonActivePlayers"), "{name}");
    }
}

// ---- 2 (lane BX). Zopandrel / Mondrak: the player picks both sacrifices (CR 601.2h, 602.2b) ----

/// Activates `source`'s first ability with `first` as the first sacrifice, then picks `second`;
/// returns the other legal second picks offered.
fn sacrifice_two(g: &mut Game, source: ObjId, first: ObjId, second: ObjId) -> Vec<Action> {
    act(g, Action::ActivateWith(source, 0, first));
    assert!(matches!(
        g.decision,
        Some(Decision::SacrificeCreaturesForCost { need: 2, .. })
    ));
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::No), "the cost can be cancelled");
    act(g, Action::Pick(second));
    legal
}

#[test]
fn item2b_zopandrel_sacrifices_the_two_creatures_its_player_picks() {
    let mut g = table();
    let z = put(&mut g, 0, "Zopandrel, Hunger Dominus");
    let squirrel = put(&mut g, 0, "Ravenous Squirrel");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let wurm = put(&mut g, 0, "Colossal Dreadmaw");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let offered = sacrifice_two(&mut g, z, bears, wurm);
    assert!(offered.contains(&Action::Pick(squirrel)));
    for not in [z, bears, theirs] {
        assert!(
            !offered.contains(&Action::Pick(not)),
            "only another of your creatures"
        );
    }
    // The player's pick (the 6/6), not the lowest power, and both were sacrificed: the Squirrel
    // saw two sacrifices.
    assert_eq!(g.obj(wurm).zone, Zone::Graveyard);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(squirrel).zone, Zone::Battlefield);
    settle(&mut g, &mut first);
    assert_eq!(g.obj(squirrel).counters, 2);
    // Cancelled at the second pick: nothing is sacrificed.
    let mut g = table();
    let z = put(&mut g, 0, "Zopandrel, Hunger Dominus");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(z, 0, a));
    act(&mut g, Action::No);
    assert_eq!(g.pending, Pending::Priority(0));
    assert!([a, b].iter().all(|&c| g.obj(c).zone == Zone::Battlefield));
}

#[test]
fn item2b_mondrak_sacrifices_the_two_artifacts_or_creatures_its_player_picks() {
    let mut g = table();
    let m = put(&mut g, 0, "Mondrak, Glory Dominus");
    let squirrel = put(&mut g, 0, "Ravenous Squirrel");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let rock = put(&mut g, 0, "Mind Stone");
    let treasure = g.add_card(0, token_id(&g, "Treasure"), Zone::Battlefield);
    let offered = sacrifice_two(&mut g, m, bears, rock);
    for c in [squirrel, treasure] {
        assert!(offered.contains(&Action::Pick(c)));
    }
    assert!(!offered.contains(&Action::Pick(m)) && !offered.contains(&Action::Pick(bears)));
    // The Mind Stone the player picked, not the token the engine used to prefer.
    assert_eq!(g.obj(rock).zone, Zone::Graveyard);
    assert_eq!(g.obj(treasure).zone, Zone::Battlefield);
    settle(&mut g, &mut first);
    assert_eq!(g.obj(squirrel).counters, 2, "both went through sacrificed()");
}

fn token_id(g: &Game, name: &str) -> usize {
    g.defs
        .iter()
        .position(|d| d.name == name && d.token)
        .unwrap_or_else(|| panic!("no {name} token"))
}

// ---- 3 (lane BX). The Rat token is black (CR 111.4: "1/1 black Rat") ----

#[test]
fn item3b_rat_tokens_are_black() {
    let mut g = table();
    put(&mut g, 0, "Ogre Slumlord");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Doom Blade");
    cast_with(&mut g, Action::Cast(c), &mut |g: &Game| {
        let want = Action::Target(Target::Object(bears));
        let legal = g.legal_actions();
        if legal.contains(&want) {
            want
        } else if legal.contains(&Action::Yes) {
            Action::Yes
        } else {
            legal[0]
        }
    });
    let rats: Vec<ObjId> = g
        .battlefield
        .iter()
        .copied()
        .filter(|&x| g.is_token(x) && g.def_of(x).name == "Rat")
        .collect();
    assert_eq!(rats.len(), 1);
    assert_eq!(g.def_of(rats[0]).colors, [false, false, true, false, false]);
}

// ---- 4 (lane BX). Lithoform Engine targets only an ability you control (CR 115.1, 601.2c) ----

/// Player `p` activates their Ravenous Squirrel (sacrificing `fodder`) on player 0's turn, and
/// priority comes back to player 0 with the ability on the stack.
fn squirrel_ability_on_stack(g: &mut Game, p: usize, squirrel: ObjId, fodder: ObjId) {
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
    }
    act(g, Action::ActivateWith(squirrel, 0, fodder));
    while g.pending != Pending::Priority(0) {
        act(g, Action::PassPriority);
    }
    assert!(g.items.iter().any(|i| i.source == squirrel && i.controller == p));
}

/// The targets Lithoform Engine's first ability may choose now (none if it can't be activated).
fn lithoform_targets(g: &Game, engine: ObjId) -> Vec<Action> {
    if !g.legal_actions().contains(&Action::Activate(engine, 0)) {
        return Vec::new();
    }
    let mut h = g.clone();
    act(&mut h, Action::Activate(engine, 0));
    h.legal_actions()
        .into_iter()
        .filter(|a| matches!(a, Action::Target(_)))
        .collect()
}

#[test]
fn item4b_lithoform_engine_cant_target_an_opponents_ability() {
    for n in [2, 4] {
        let mut g = table_seats(n);
        let engine = put(&mut g, 0, "Lithoform Engine");
        let theirs = put(&mut g, 1, "Ravenous Squirrel");
        let fodder = put(&mut g, 1, "Grizzly Bears");
        act(&mut g, Action::PassPriority);
        squirrel_ability_on_stack(&mut g, 1, theirs, fodder);
        assert_eq!(
            lithoform_targets(&g, engine),
            Vec::new(),
            "{n} seats: an opponent's ability"
        );
        // Its controller's own ability can be.
        let mut g = table_seats(n);
        let engine = put(&mut g, 0, "Lithoform Engine");
        let mine = put(&mut g, 0, "Ravenous Squirrel");
        let fodder = put(&mut g, 0, "Grizzly Bears");
        squirrel_ability_on_stack(&mut g, 0, mine, fodder);
        let t = lithoform_targets(&g, engine);
        assert!(
            t.contains(&Action::Target(Target::Object(mine))),
            "{n} seats: {t:?}"
        );
    }
}

// ---- 15 (lane BX). Prevented combat damage isn't "deals combat damage to a player" (CR 615.1,
// 120.3, 510.3a) ----

/// Player 0 attacks with Grizzly Bears under Ohran Frostfang ("Whenever a creature you control
/// deals combat damage to a player, draw a card"), all combat damage prevented or not; returns
/// how many cards player 0 drew in combat and player 1's life.
fn ohran_hit(prevented: bool) -> (usize, i32) {
    let mut g = table();
    put(&mut g, 0, "Ohran Frostfang");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[bears], None);
    if prevented {
        g.combat_damage_prevented_turn = Some(g.turn); // Spore Frog / a Fog
    }
    let hand = g.players[0].hand.len();
    for _ in 0..200 {
        if g.step == Step::Main2 {
            break;
        }
        let a = match g.pending {
            Pending::Decide(_) | Pending::ChooseTarget(_) => first(&g),
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    assert_eq!(g.step, Step::Main2);
    (g.players[0].hand.len() - hand, g.players[1].life)
}

#[test]
fn item15_prevented_combat_damage_doesnt_trigger_on_a_hit() {
    let (drew, life) = ohran_hit(false);
    assert_eq!((drew, life), (1, 38));
    let (drew, life) = ohran_hit(true);
    assert_eq!((drew, life), (0, 40), "all of it prevented: no hit");
}
