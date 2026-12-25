//! Push 5 core, lane attack (bolt-core game/w5c_attack.rs): each piece on made-up cards, and the
//! gate staying off in a game of ordinary cards. The cards it unlocks: tests/w5_attack.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::effect::{W3cBAct, W3cBEffect, W3cBWho};
use bolt_core::game::w3c_a::{W3cACount, W3cAWhat, W3cAWho};
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, CardDef, CommanderOptions, Controller, Decision, Effect, Filter, Game, Keywords, ObjId,
    Pending, Pick, Step, Target, Trigger, W5cAttackAct, W5cAttackEffect, W5cAttackOnly, W5cAttackWhen,
    W5cSmallKinds, When, Who, Zone,
};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with five of each basic land. Every priority stop is visible.
fn game_n(n: usize) -> Game {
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
            for _ in 0..5 {
                put(&mut g, p, land);
            }
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    put_def(g, p, cid(name))
}

fn put_def(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn made_up(g: &mut Game, d: CardDef) -> usize {
    let mut all = g.defs.to_vec();
    all.push(d);
    g.defs = std::sync::Arc::new(all);
    g.defs.len() - 1
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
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

fn player_targets(g: &Game) -> Vec<usize> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Player(p)) => Some(p),
            _ => None,
        })
        .collect()
}

const NO_KINDS: W5cSmallKinds = W5cSmallKinds {
    land: false,
    creature: false,
    artifact: false,
    enchantment: false,
    planeswalker: false,
    instant: false,
    sorcery: false,
    subtypes: &[],
};

fn your_graveyard(only: W5cAttackOnly) -> Filter {
    Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        graveyard: Some(false),
        controller: Controller::You,
        w5c_attack: only,
        ..Filter::ANY
    }
}

/// A made-up sorcery: `targets`, then `effects`.
fn sorcery(g: &mut Game, targets: Vec<Filter>, effects: Vec<Effect>) -> ObjId {
    let def = made_up(
        g,
        CardDef::spell("Test Sorcery", "{0}", false, Ability::new(targets, effects)),
    );
    g.add_card(0, def, Zone::Hand)
}

fn surveil_cards(g: &Game) -> usize {
    match &g.decision {
        Some(Decision::Surveil { cards }) => cards.len(),
        _ => 0,
    }
}

// ---- the gate ----

/// No existing card opts in: the lane's gate stays off in a game of ordinary cards.
#[test]
fn the_gate_stays_off_without_the_lanes_texts() {
    let g = game_n(4);
    assert!(!g.w5ca.on && !g.w5ca.watch && g.w5ca.damaged.is_empty());
}

// ---- target restrictions ----

/// "Target artifact or enchantment card from your graveyard": either type, not a creature card, not
/// another player's card.
#[test]
fn a_graveyard_card_of_either_kind_is_a_legal_target() {
    let mut g = game_n(2);
    let k = W5cSmallKinds {
        artifact: true,
        enchantment: true,
        ..NO_KINDS
    };
    let art = graveyard(&mut g, 0, "Sol Ring");
    let ench = graveyard(&mut g, 0, "Glorious Anthem");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Mind Stone");
    let relic = put(&mut g, 0, "Darksteel Relic");
    let c = sorcery(
        &mut g,
        vec![your_graveyard(W5cAttackOnly::Cards(k))],
        vec![Effect::Bounce(0)],
    );
    act(&mut g, Action::Cast(c));
    let offered = object_targets(&g);
    assert!(offered.contains(&art) && offered.contains(&ench));
    assert!(!offered.contains(&bear) && !offered.contains(&theirs) && !offered.contains(&relic));
    run(&mut g, |g| {
        if g.legal_actions().contains(&Action::Target(Target::Object(ench))) {
            Action::Target(Target::Object(ench))
        } else {
            first(g)
        }
    });
    assert_eq!(zone(&g, ench), Zone::Hand);
}

/// A subtype counts as one of the kinds ("Aura or Equipment card"), and the filter's own mana value
/// limit still applies.
#[test]
fn a_subtype_kind_and_a_mana_value_limit_combine() {
    let mut g = game_n(2);
    let k = W5cSmallKinds {
        subtypes: &["Aura", "Equipment"],
        ..NO_KINDS
    };
    let aura = graveyard(&mut g, 0, "Pacifism");
    let gear = graveyard(&mut g, 0, "Bonesplitter");
    let plain = graveyard(&mut g, 0, "Glorious Anthem");
    let f = Filter {
        max_mana_value: Some(1),
        ..your_graveyard(W5cAttackOnly::Cards(k))
    };
    let c = sorcery(&mut g, vec![f], vec![Effect::Bounce(0)]);
    act(&mut g, Action::Cast(c));
    let offered = object_targets(&g);
    // Pacifism is {1}{W} (2): over the limit. Bonesplitter is {1}.
    assert_eq!(offered, vec![gear]);
    assert!(!offered.contains(&aura) && !offered.contains(&plain));
}

/// "Target basic land card from your graveyard": a basic, snow ones included; not a nonbasic land.
#[test]
fn a_basic_land_card_is_the_only_land_card_offered() {
    let mut g = game_n(2);
    let forest = graveyard(&mut g, 0, "Forest");
    let snow = graveyard(&mut g, 0, "Snow-Covered Island");
    let orchard = graveyard(&mut g, 0, "Exotic Orchard");
    let c = sorcery(
        &mut g,
        vec![your_graveyard(W5cAttackOnly::BasicLand)],
        vec![Effect::Bounce(0)],
    );
    act(&mut g, Action::Cast(c));
    let offered = object_targets(&g);
    assert!(offered.contains(&forest) && offered.contains(&snow));
    assert!(!offered.contains(&orchard));
}

/// "Any target that was dealt damage this turn": a player (aimed at seat 2 of four) and a creature
/// dealt damage this turn; not the others.
#[test]
fn only_players_and_permanents_dealt_damage_this_turn_are_targets() {
    let mut g = game_n(4);
    let only = Filter {
        w5c_attack: W5cAttackOnly::DealtDamageThisTurn,
        ..Filter::ANY
    };
    let c = sorcery(&mut g, vec![only], vec![Effect::Bounce(0)]);
    assert!(g.w5ca.watch);
    let hurt = put(&mut g, 1, "Grizzly Bears");
    let fine = put(&mut g, 3, "Grizzly Bears");
    // Shock seat 2, and Shock seat 1's Bears.
    for t in [Target::Player(2), Target::Object(hurt)] {
        let s = g.add_card(0, cid("Shock"), Zone::Hand);
        act(&mut g, Action::Cast(s));
        run(&mut g, |g| {
            if g.legal_actions().contains(&Action::Target(t)) {
                Action::Target(t)
            } else {
                first(g)
            }
        });
    }
    assert_eq!(g.players[2].life, 38);
    act(&mut g, Action::Cast(c));
    assert_eq!(player_targets(&g), vec![2]);
    let objects = object_targets(&g);
    assert!(!objects.contains(&hurt), "the Bears died to Shock");
    assert!(!objects.contains(&fine));
}

/// A creature that survived its damage is a target; one that changed zones since is a new object.
#[test]
fn a_damaged_creature_is_a_target_until_it_changes_zones() {
    let mut g = game_n(2);
    let only = Filter {
        w5c_attack: W5cAttackOnly::DealtDamageThisTurn,
        ..Filter::ANY
    };
    let c = sorcery(&mut g, vec![only], vec![Effect::Bounce(0)]);
    let big = put(&mut g, 1, "Fire Elemental");
    let s = g.add_card(0, cid("Shock"), Zone::Hand);
    act(&mut g, Action::Cast(s));
    run(&mut g, |g| {
        let t = Action::Target(Target::Object(big));
        if g.legal_actions().contains(&t) {
            t
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(big).damage, 2);
    act(&mut g, Action::Cast(c));
    assert_eq!(object_targets(&g), vec![big]);
    assert_eq!(player_targets(&g), Vec::<usize>::new());
    run(&mut g, first);
    assert_eq!(zone(&g, big), Zone::Hand);
}

// ---- a must pick ----

/// "Return a creature card from your graveyard to the battlefield": only creature cards, and no
/// `No` while there's one.
#[test]
fn the_must_pick_returns_a_creature_card_and_cant_be_declined() {
    let mut g = game_n(2);
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Sol Ring");
    let c = sorcery(
        &mut g,
        vec![],
        vec![Effect::LaneW5cAttack(
            W5cAttackEffect::ReturnCreatureToBattlefield,
        )],
    );
    act(&mut g, Action::Cast(c));
    let mut asked = false;
    run(&mut g, |g| {
        if let Some(Decision::LookPick { .. }) = g.decision {
            asked = true;
            assert_eq!(g.legal_actions(), vec![Action::Pick(bear)]);
        }
        first(g)
    });
    assert!(asked);
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    assert_eq!(g.obj(bear).controller, 0);
}

/// With no creature card, nothing is asked.
#[test]
fn the_must_pick_asks_nothing_without_a_creature_card() {
    let mut g = game_n(2);
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let c = sorcery(
        &mut g,
        vec![],
        vec![Effect::LaneW5cAttack(
            W5cAttackEffect::ReturnCreatureToBattlefield,
        )],
    );
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        assert!(!matches!(g.decision, Some(Decision::LookPick { .. })));
        first(g)
    });
    assert_eq!(zone(&g, ring), Zone::Graveyard);
}

// ---- payments during resolution ----

fn may(act: W5cAttackAct, then: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::May {
        who: W3cBWho::You,
        act: W3cBAct::W5cAttack(act),
        then: then.leak(),
        otherwise: &[],
    })
}

const CREATURE_OR_ARTIFACT: W5cSmallKinds = W5cSmallKinds {
    creature: true,
    artifact: true,
    ..NO_KINDS
};

/// "You may sacrifice another creature or artifact. If you do, ...": the source and lands aren't
/// offered; saying no does nothing.
#[test]
fn may_sacrifice_another_offers_others_only() {
    let mut g = game_n(2);
    let mut d = CardDef::creature("Test Trader", "{0}", 2, 2, Keywords::NONE);
    let then = vec![Effect::GainLife { who: Who::You, n: 3 }];
    let ab = Ability::new(
        vec![],
        vec![may(W5cAttackAct::SacrificeAnother(CREATURE_OR_ARTIFACT), then)],
    );
    d.activated.push(bolt_core::Activated {
        ability: ab,
        ..Default::default()
    });
    let def = made_up(&mut g, d);
    let src = put_def(&mut g, 0, def);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 0, "Sol Ring");
    // Declined: nothing.
    act(&mut g, Action::Activate(src, 0));
    run(&mut g, |g| {
        if g.decision == Some(Decision::May) {
            Action::No
        } else {
            first(g)
        }
    });
    assert_eq!(g.players[0].life, 40);
    // Accepted: the source isn't offered; the Bears are sacrificed.
    act(&mut g, Action::Activate(src, 0));
    let mut offered = Vec::new();
    run(&mut g, |g| match &g.decision {
        Some(Decision::May) => Action::Yes,
        Some(Decision::SacrificeOneOf { cards }) => {
            offered = cards.clone();
            Action::Pick(bear)
        }
        _ => first(g),
    });
    assert!(offered.contains(&bear) && offered.contains(&ring) && !offered.contains(&src));
    assert!(offered.iter().all(|&x| !g.types_of(x).land));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(g.players[0].life, 43);
}

/// With nothing else to sacrifice, it isn't asked.
#[test]
fn may_sacrifice_another_isnt_asked_with_nothing_to_sacrifice() {
    let mut g = game_n(2);
    let mut d = CardDef::creature("Test Trader", "{0}", 2, 2, Keywords::NONE);
    let then = vec![Effect::GainLife { who: Who::You, n: 3 }];
    let ab = Ability::new(
        vec![],
        vec![may(W5cAttackAct::SacrificeAnother(CREATURE_OR_ARTIFACT), then)],
    );
    d.activated.push(bolt_core::Activated {
        ability: ab,
        ..Default::default()
    });
    let def = made_up(&mut g, d);
    let src = put_def(&mut g, 0, def);
    act(&mut g, Action::Activate(src, 0));
    run(&mut g, |g| {
        assert!(g.decision != Some(Decision::May));
        first(g)
    });
    assert_eq!(g.players[0].life, 40);
    assert_eq!(zone(&g, src), Zone::Battlefield);
}

/// "You may pay {2} and sacrifice a token": the mana is paid and a token of the player's choice
/// sacrificed; not offered without a token.
#[test]
fn pay_and_sacrifice_a_token_pays_both() {
    let mut g = game_n(2);
    let two = bolt_core::ManaCost::parse("{2}").expect("cost");
    let then = vec![Effect::GainLife { who: Who::You, n: 5 }];
    let c = sorcery(
        &mut g,
        vec![],
        vec![may(W5cAttackAct::PayAndSacrificeToken(two), then.clone())],
    );
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        assert!(
            !matches!(g.decision, Some(Decision::MayPay { .. })),
            "no token: not asked"
        );
        first(g)
    });
    let treasure = g
        .defs
        .iter()
        .position(|d| d.token && d.name == "Treasure")
        .expect("Treasure");
    let tok = g.add_card(0, treasure, Zone::Battlefield);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let untapped = |g: &Game| {
        g.permanents(0)
            .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
            .count()
    };
    let before = untapped(&g);
    let c = sorcery(
        &mut g,
        vec![],
        vec![may(W5cAttackAct::PayAndSacrificeToken(two), then)],
    );
    act(&mut g, Action::Cast(c));
    let mut offered = Vec::new();
    run(&mut g, |g| match &g.decision {
        Some(Decision::MayPay { .. }) => Action::Yes,
        Some(Decision::SacrificeOneOf { cards }) => {
            offered = cards.clone();
            Action::Pick(tok)
        }
        _ => first(g),
    });
    assert_eq!(offered, vec![tok]);
    assert!(!offered.contains(&bear));
    assert_eq!(untapped(&g), before - 2);
    assert_eq!(g.players[0].life, 45);
    assert!(g.permanents(0).all(|x| x != tok));
}

// ---- surveil X ----

/// Surveil X with X the artifacts you control, counted as it resolves; surveil 0 asks nothing.
#[test]
fn surveil_x_looks_at_that_many() {
    let mut g = game_n(2);
    let artifacts = W3cACount::Permanents(
        W3cAWho::You,
        W3cAWhat {
            artifact: true,
            ..W3cAWhat::ANY
        },
    );
    let e = Effect::LaneW5cAttack(W5cAttackEffect::Surveil(Box::leak(Box::new(artifacts))));
    let c = sorcery(&mut g, vec![], vec![e]);
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        assert_eq!(surveil_cards(g), 0);
        first(g)
    });
    put(&mut g, 0, "Sol Ring");
    put(&mut g, 0, "Mind Stone");
    let c = sorcery(&mut g, vec![], vec![e]);
    act(&mut g, Action::Cast(c));
    let mut seen = 0;
    let gy = g.players[0].graveyard.len();
    run(&mut g, |g| {
        seen = seen.max(surveil_cards(g));
        if surveil_cards(g) > 0 {
            Action::Yes
        } else {
            first(g)
        }
    });
    assert_eq!(seen, 2);
    // Both into the graveyard (the sorcery too).
    assert_eq!(g.players[0].graveyard.len(), gy + 3);
}

// ---- combat ----

/// Drives to the declare blockers step of player 0's attack with `attacker` at seat 1, where seat 1
/// blocks with `blocker`.
fn attack_and_block(g: &mut Game, attacker: ObjId, blocker: ObjId) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
    let l = g.legal_actions();
    let at = Action::AttackPlayer(attacker, 1);
    act(
        g,
        if l.contains(&at) {
            at
        } else {
            Action::Attack(attacker)
        },
    );
    act(g, Action::FinishAttacks);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        guard += 1;
        assert!(guard < 400, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    act(g, Action::Block { blocker, attacker });
    act(g, Action::FinishBlocks);
}

/// "Whenever this creature deals combat damage to a creature, destroy that creature at end of
/// combat": the blocker survives the damage step and is destroyed as the end of combat step begins.
#[test]
fn a_creature_dealt_combat_damage_is_destroyed_at_end_of_combat() {
    let mut g = game_n(2);
    let mut d = CardDef::creature("Test Viper", "{0}", 1, 6, Keywords::NONE);
    let that = Filter {
        triggering: true,
        ..Filter::CREATURE
    };
    d.triggers.push(Trigger {
        when: When::Never,
        ability: Ability::new(vec![that], vec![Effect::Destroy(0)]),
    });
    let hit = Effect::LaneW5cAttack(W5cAttackEffect::DestroyAtEndOfCombat { slot: 0, trigger: 0 });
    d.triggers.push(Trigger {
        when: When::LaneW5cAttack(W5cAttackWhen::DealsCombatDamageToCreature),
        ability: Ability::new(vec![that], vec![hit]),
    });
    let def = made_up(&mut g, d);
    let viper = put_def(&mut g, 0, def);
    assert!(g.w5ca.on);
    let big = put(&mut g, 1, "Fire Elemental");
    attack_and_block(&mut g, viper, big);
    let mut guard = 0;
    while g.step != Step::EndCombat {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        assert_eq!(zone(&g, big), Zone::Battlefield, "alive until end of combat");
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(&g),
        };
        act(&mut g, a);
    }
    run(&mut g, first);
    assert_eq!(zone(&g, big), Zone::Graveyard);
    assert_eq!(zone(&g, viper), Zone::Battlefield);
}

// ---- onto the battlefield ----

/// An Aura card put onto the battlefield from your graveyard: you choose what it enters attached
/// to (CR 303.4f); with nothing it could enchant, it stays in the graveyard (CR 303.4g).
#[test]
fn an_aura_card_enters_attached_to_what_its_owner_picks() {
    let mut g = game_n(2);
    let to_bf = Effect::LaneW5cAttack(W5cAttackEffect::ToBattlefield(0));
    let any_card = your_graveyard(W5cAttackOnly::Cards(W5cSmallKinds {
        enchantment: true,
        ..NO_KINDS
    }));
    let aura = graveyard(&mut g, 0, "Pacifism");
    let c = sorcery(&mut g, vec![any_card], vec![to_bf]);
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert_eq!(zone(&g, aura), Zone::Graveyard, "no creature: it stays");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = sorcery(&mut g, vec![any_card], vec![to_bf]);
    act(&mut g, Action::Cast(c));
    let mut asked = false;
    run(&mut g, |g| {
        if let Some(Decision::GraveyardAuraEntersAttachedTo { .. }) = g.decision {
            asked = true;
            return Action::Pick(theirs);
        }
        first(g)
    });
    assert!(asked);
    assert_eq!(zone(&g, aura), Zone::Battlefield);
    assert_eq!(g.obj(aura).attached_to.map(|a| a.0), Some(theirs));
}
