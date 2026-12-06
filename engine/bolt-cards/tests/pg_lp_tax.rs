//! Mac lane TAX: attack and block taxes (bolt-core/src/game/lp_tax.rs). Norn's Annex (Faerie
//! Tribal, NL 103): {W/P} per attacker, {W} or 2 life by the attacker's choice. Archangel of
//! Tithes (Angels, NL 101): {1} per attacker while untapped, {1} per blocker while attacking.
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Decision, Game, ObjId, Pending, Step, Zone};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// A Commander game on the CMD pool (99 Plains each) at player 0's first main phase on turn 3,
/// with `lands[p]` for each player and whatever `setup` puts in.
fn game(lands: [&[&str]; 2], setup: impl FnOnce(&mut Game)) -> Game {
    let plains = vec![cid("Plains"); 99];
    let mut g = Game::new_commander(
        set("CMD").unwrap().defs.clone(),
        [&plains, &plains],
        [cid("Bello, Bard of the Brambles"), cid("Ms. Bumbleflower")],
        7,
        0,
    );
    g.auto_pass = false;
    for (p, ls) in lands.iter().enumerate() {
        for &l in ls.iter() {
            put(&mut g, p, l);
        }
    }
    setup(&mut g);
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Battlefield)
}

/// Passes toward player 0's declare-attackers step: true if it comes, false if the engine skips
/// it (no creature can attack) and the turn reaches its second main phase.
fn reaches_attackers(g: &mut Game) -> bool {
    loop {
        if g.pending == Pending::DeclareAttackers(0) {
            return true;
        }
        if g.step == Step::Main2 || g.step == Step::End {
            return false;
        }
        act(g, Action::PassPriority);
    }
}

fn untapped(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p)
        .filter(|&x| g.def_of(x).name == name && !g.obj(x).tapped)
        .count()
}

fn asks_pip(g: &Game) -> bool {
    matches!(g.decision, Some(Decision::LpTaxPhyrexianPip { .. }))
        && g.pending == Pending::Decide(0)
        && g.legal_actions() == vec![Action::Yes, Action::No]
}

fn attacking(g: &Game, c: ObjId) -> bool {
    g.combat.as_ref().is_some_and(|k| k.attackers.contains(&c))
}

#[test]
fn every_lane_lp_tax_card_is_supported() {
    let t = set("CMD").unwrap();
    for name in bolt_cards::scripts::PG_LP_TAX_SCRIPTED {
        assert!(t.supported[cid(name)], "{name}");
    }
}

#[test]
fn norns_annex_one_attacker_pays_w_when_the_player_chooses_mana() {
    let mut lions = ObjId(0);
    let mut g = game([&["Plains"], &[]], |g| {
        put(g, 1, "Norn's Annex");
        lions = put(g, 0, "Savannah Lions");
    });
    assert!(reaches_attackers(&mut g));
    act(&mut g, Action::Attack(lions));
    assert!(asks_pip(&g), "{{W}} or 2 life is the attacker's choice");
    assert!(!attacking(&g, lions), "declared once the tax is paid");
    act(&mut g, Action::No);
    assert!(attacking(&g, lions));
    assert_eq!(untapped(&g, 0, "Plains"), 0, "paid {{W}}");
    assert_eq!(g.players[0].life, 40);
    assert_eq!(g.pending, Pending::DeclareAttackers(0));
}

#[test]
fn norns_annex_one_attacker_pays_2_life_when_the_player_chooses_life() {
    let mut lions = ObjId(0);
    let mut g = game([&["Plains"], &[]], |g| {
        put(g, 1, "Norn's Annex");
        lions = put(g, 0, "Savannah Lions");
    });
    assert!(reaches_attackers(&mut g));
    act(&mut g, Action::Attack(lions));
    assert!(asks_pip(&g));
    act(&mut g, Action::Yes);
    assert!(attacking(&g, lions));
    assert_eq!(untapped(&g, 0, "Plains"), 1, "the Plains stays untapped");
    assert_eq!(g.players[0].life, 38);
}

#[test]
fn norns_annex_with_no_white_mana_the_pip_is_paid_with_life() {
    let mut lions = ObjId(0);
    let mut g = game([&["Island"], &[]], |g| {
        put(g, 1, "Norn's Annex");
        lions = put(g, 0, "Savannah Lions");
    });
    assert!(reaches_attackers(&mut g));
    act(&mut g, Action::Attack(lions));
    assert!(g.decision.is_none(), "only life can pay it: there's no choice");
    assert!(attacking(&g, lions));
    assert_eq!((g.players[0].life, untapped(&g, 0, "Island")), (38, 1));
}

#[test]
fn norns_annex_taxes_each_of_several_attackers() {
    let mut lions = [ObjId(0); 3];
    let mut g = game([&["Plains"], &[]], |g| {
        put(g, 1, "Norn's Annex");
        lions = [
            put(g, 0, "Savannah Lions"),
            put(g, 0, "Savannah Lions"),
            put(g, 0, "Savannah Lions"),
        ];
    });
    g.players[0].life = 4;
    assert!(reaches_attackers(&mut g));
    act(&mut g, Action::Attack(lions[0]));
    assert!(asks_pip(&g));
    act(&mut g, Action::No); // {W}: the one Plains
    assert_eq!(untapped(&g, 0, "Plains"), 0);
    act(&mut g, Action::Attack(lions[1]));
    assert!(g.decision.is_none(), "no white mana left: 2 life");
    assert_eq!(g.players[0].life, 2);
    act(&mut g, Action::Attack(lions[2]));
    assert_eq!(
        g.players[0].life, 0,
        "paying life down to 0 is allowed (CR 119.4)"
    );
    assert!(lions.iter().all(|&c| attacking(&g, c)));
}

#[test]
fn norns_annex_a_creature_that_cant_be_paid_for_cant_attack() {
    let mut lions = [ObjId(0); 2];
    let mut g = game([&["Island"], &[]], |g| {
        put(g, 1, "Norn's Annex");
        lions = [put(g, 0, "Savannah Lions"), put(g, 0, "Savannah Lions")];
    });
    g.players[0].life = 3;
    assert!(reaches_attackers(&mut g));
    act(&mut g, Action::Attack(lions[0])); // 2 life, the only way
    assert_eq!(g.players[0].life, 1);
    assert!(
        !g.legal_actions().contains(&Action::Attack(lions[1])),
        "1 life and no {{W}}: the second can't attack"
    );
    assert!(g.apply(Action::Attack(lions[1])).is_err());

    // 1 life and no white mana from the start: no attack step at all.
    let mut g = game([&["Island"], &[]], |g| {
        put(g, 1, "Norn's Annex");
        put(g, 0, "Savannah Lions");
    });
    g.players[0].life = 1;
    assert!(!reaches_attackers(&mut g));
}

#[test]
fn norns_annex_taxes_attacks_on_planeswalkers_too() {
    let (mut lions, mut walker) = (ObjId(0), ObjId(0));
    let mut g = game([&["Plains"], &[]], |g| {
        put(g, 1, "Norn's Annex");
        walker = put(g, 1, "Garruk, Cursed Huntsman");
        g.objects[walker.0 as usize].loyalty = 5;
        lions = put(g, 0, "Savannah Lions");
    });
    assert!(reaches_attackers(&mut g));
    act(&mut g, Action::AttackPlaneswalker(lions, walker));
    assert!(asks_pip(&g));
    act(&mut g, Action::Yes);
    assert!(attacking(&g, lions));
    assert_eq!(g.players[0].life, 38);
    assert_eq!(g.combat.as_ref().unwrap().at_planeswalker, vec![(lions, walker)]);
}

#[test]
fn norns_annex_and_archangel_of_tithes_together() {
    // {1} (the untapped Archangel) plus {W/P}: one Plains pays the {1}, so the pip takes life.
    let mut lions = ObjId(0);
    let mut g = game([&["Plains"], &[]], |g| {
        put(g, 1, "Norn's Annex");
        put(g, 1, "Archangel of Tithes");
        lions = put(g, 0, "Savannah Lions");
    });
    assert_eq!((g.attack_tax(1, false), g.attack_tax(1, true)), (1, 1));
    assert!(reaches_attackers(&mut g));
    act(&mut g, Action::Attack(lions));
    assert!(g.decision.is_none(), "{{1}}{{W}} isn't payable: life for the pip");
    assert_eq!((g.players[0].life, untapped(&g, 0, "Plains")), (38, 0));

    // Two Plains: {1}{W} or {1} and 2 life, the player's choice.
    let mut g = game([&["Plains", "Plains"], &[]], |g| {
        put(g, 1, "Norn's Annex");
        put(g, 1, "Archangel of Tithes");
        lions = put(g, 0, "Savannah Lions");
    });
    assert!(reaches_attackers(&mut g));
    act(&mut g, Action::Attack(lions));
    assert!(asks_pip(&g));
    act(&mut g, Action::No);
    assert_eq!((g.players[0].life, untapped(&g, 0, "Plains")), (40, 0));

    // No mana: the {1} can't be paid, whatever the life.
    let mut g = game([&[], &[]], |g| {
        put(g, 1, "Norn's Annex");
        put(g, 1, "Archangel of Tithes");
        put(g, 0, "Savannah Lions");
    });
    assert!(!reaches_attackers(&mut g));
}

#[test]
fn archangel_of_tithes_taxes_attacks_only_while_untapped() {
    let mut lions = ObjId(0);
    let mut angel = ObjId(0);
    let mut g = game([&[], &[]], |g| {
        angel = put(g, 1, "Archangel of Tithes");
        lions = put(g, 0, "Savannah Lions");
    });
    assert_eq!(g.attack_tax(1, false), 1);
    assert!(!reaches_attackers(&mut g), "no mana for {{1}}");

    let mut g = game([&[], &[]], |g| {
        angel = put(g, 1, "Archangel of Tithes");
        lions = put(g, 0, "Savannah Lions");
    });
    g.objects[angel.0 as usize].tapped = true;
    assert_eq!(g.attack_tax(1, false), 0, "tapped: no tax");
    assert!(reaches_attackers(&mut g));
    act(&mut g, Action::Attack(lions));
    assert!(attacking(&g, lions));

    // Untapped with a land: it's paid.
    let mut g = game([&["Island"], &[]], |g| {
        put(g, 1, "Archangel of Tithes");
        lions = put(g, 0, "Savannah Lions");
    });
    assert!(reaches_attackers(&mut g));
    act(&mut g, Action::Attack(lions));
    assert!(attacking(&g, lions));
    assert_eq!(untapped(&g, 0, "Island"), 0);
}

/// Player 0 attacks with Archangel of Tithes and Savannah Lions; player 1 has `lands` and two
/// Savannah Lions. Returns the game at player 1's declare-blockers step, the attacking Lions and
/// player 1's Lions.
fn archangel_attacks(lands: &[&str]) -> (Game, ObjId, [ObjId; 2]) {
    let (mut angel, mut lions, mut theirs) = (ObjId(0), ObjId(0), [ObjId(0); 2]);
    let mut g = game([&[], lands], |g| {
        angel = put(g, 0, "Archangel of Tithes");
        lions = put(g, 0, "Savannah Lions");
        theirs = [put(g, 1, "Savannah Lions"), put(g, 1, "Savannah Lions")];
    });
    assert!(reaches_attackers(&mut g));
    act(&mut g, Action::Attack(angel));
    act(&mut g, Action::Attack(lions));
    act(&mut g, Action::FinishAttacks);
    while g.pending != Pending::DeclareBlockers(1) {
        act(&mut g, Action::PassPriority);
    }
    (g, lions, theirs)
}

#[test]
fn archangel_of_tithes_attacking_taxes_each_blocker() {
    let (mut g, lions, theirs) = archangel_attacks(&["Plains", "Plains"]);
    act(
        &mut g,
        Action::Block {
            blocker: theirs[0],
            attacker: lions,
        },
    );
    act(
        &mut g,
        Action::Block {
            blocker: theirs[1],
            attacker: lions,
        },
    );
    assert_eq!(
        untapped(&g, 1, "Plains"),
        2,
        "paid as the declaration is finished"
    );
    act(&mut g, Action::FinishBlocks);
    assert_eq!(untapped(&g, 1, "Plains"), 0, "{{1}} for each blocker");
}

#[test]
fn archangel_of_tithes_a_block_that_cant_be_paid_for_is_illegal() {
    // No mana: no block is possible, so the engine skips the declare-blockers step; both
    // attackers go unblocked (3 + 2 damage).
    let (mut angel, mut lions) = (ObjId(0), ObjId(0));
    let mut g = game([&[], &[]], |g| {
        angel = put(g, 0, "Archangel of Tithes");
        lions = put(g, 0, "Savannah Lions");
        put(g, 1, "Savannah Lions");
    });
    assert!(reaches_attackers(&mut g));
    act(&mut g, Action::Attack(angel));
    act(&mut g, Action::Attack(lions));
    act(&mut g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        assert_ne!(g.pending, Pending::DeclareBlockers(1), "no payable block");
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.players[1].life, 35);

    // One land: one blocker, not two.
    let (mut g, lions, theirs) = archangel_attacks(&["Plains"]);
    act(
        &mut g,
        Action::Block {
            blocker: theirs[0],
            attacker: lions,
        },
    );
    let second = Action::Block {
        blocker: theirs[1],
        attacker: lions,
    };
    assert!(!g.legal_actions().contains(&second), "{{2}} with one land");
    assert!(g.apply(second).is_err());
    act(&mut g, Action::FinishBlocks);
    assert_eq!(untapped(&g, 1, "Plains"), 0);
}

#[test]
fn archangel_of_tithes_no_block_tax_when_it_isnt_attacking() {
    let (mut lions, mut theirs) = (ObjId(0), ObjId(0));
    let mut g = game([&[], &[]], |g| {
        put(g, 0, "Archangel of Tithes");
        lions = put(g, 0, "Savannah Lions");
        theirs = put(g, 1, "Savannah Lions");
    });
    assert!(reaches_attackers(&mut g));
    act(&mut g, Action::Attack(lions));
    act(&mut g, Action::FinishAttacks);
    while g.pending != Pending::DeclareBlockers(1) {
        act(&mut g, Action::PassPriority);
    }
    act(
        &mut g,
        Action::Block {
            blocker: theirs,
            attacker: lions,
        },
    );
    act(&mut g, Action::FinishBlocks);
}

#[test]
fn a_creature_that_attacks_each_combat_isnt_forced_to_pay_an_attack_tax() {
    // CR 508.1d: a requirement never obliges its player to pay a cost. Juggernaut may attack
    // through the Archangel's {1}, or stay home.
    let mut jugg = ObjId(0);
    let mut g = game([&["Island"], &[]], |g| {
        put(g, 1, "Archangel of Tithes");
        jugg = put(g, 0, "Juggernaut");
    });
    assert!(reaches_attackers(&mut g));
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Attack(jugg)));
    assert!(legal.contains(&Action::FinishAttacks), "it needn't pay");

    // With no tax, it must still attack.
    let mut g = game([&["Island"], &[]], |g| {
        jugg = put(g, 0, "Juggernaut");
    });
    assert!(reaches_attackers(&mut g));
    assert!(!g.legal_actions().contains(&Action::FinishAttacks));
}
