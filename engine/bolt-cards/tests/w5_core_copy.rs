//! Push 5 core, lane copy: ability targets by source, copying an ability N times, gravestorm,
//! populate with a rider, goaded for the rest of the game, and exiled-from-graveyard copies (bolt-core
//! game/w5c_copy.rs), each tested on a made-up card that opts in. The real cards are in
//! tests/w5_copy.rs. Helpers copied from tests/w5_core_cond.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::effect::{Condition, Filter, Trigger, When, Who};
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, CardDef, CommanderOptions, Effect, Game, Keywords, ManaSource, ObjId, Pending, Step,
    Target, W5cCopyEffect, W5cCopyOnly, Zone,
};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with `k` of each basic land. Every priority stop is visible.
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

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    put_def(g, p, cid(name))
}

/// A permanent for `p`, there since before this turn (no summoning sickness, didn't enter now).
fn put_def(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

/// Adds a made-up card to the game's definitions; its index.
fn made_up(g: &mut Game, d: CardDef) -> usize {
    let mut all = g.defs.to_vec();
    all.push(d);
    g.defs = std::sync::Arc::new(all);
    g.defs.len() - 1
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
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

/// The objects offered as targets, each once (an ability's source on the battlefield is offered
/// both as a permanent and as an ability source).
fn object_targets(g: &Game) -> Vec<ObjId> {
    let mut v: Vec<ObjId> = Vec::new();
    for a in g.legal_actions() {
        if let Action::Target(Target::Object(x)) = a {
            if !v.contains(&x) {
                v.push(x);
            }
        }
    }
    v
}

fn sorcery(name: &str, cost: &str, targets: Vec<Filter>, effects: Vec<Effect>) -> CardDef {
    CardDef::spell(name, cost, false, Ability::new(targets, effects))
}

fn lane(e: W5cCopyEffect) -> Effect {
    Effect::LaneW5cCopy(e)
}

fn hand_def(g: &mut Game, p: usize, def: usize) -> ObjId {
    g.add_card(p, def, Zone::Hand)
}

fn token_def(name: &str) -> usize {
    let s = set("CMD").unwrap();
    (s.card_count()..s.defs.len())
        .find(|&i| s.defs[i].name == name)
        .unwrap_or_else(|| panic!("no {name} token"))
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn pass_until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 300, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => g.legal_actions()[0], // a cleanup discard
        };
        act(g, a);
    }
}

/// "target ability you control" with this lane's check.
fn ability_target(only: W5cCopyOnly) -> Filter {
    Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        spells: false,
        abilities: true,
        lppc_ability_you_control: true,
        w5c_copy: only,
        ..Filter::ANY
    }
}

/// A 1/1 with "{T}: copy target ability you control [check] `times` times".
fn copier(only: W5cCopyOnly, times: u8) -> CardDef {
    let mut d = CardDef::creature("Copier", "{1}", 1, 1, Keywords::NONE);
    d.colors[0] = true;
    d.activated.push(bolt_core::Activated {
        tap: true,
        ability: Ability::new(
            vec![ability_target(only)],
            vec![lane(W5cCopyEffect::CopyTargetAbility { slot: 0, times })],
        ),
        ..Default::default()
    });
    d
}

/// A creature (white, or colorless) with "When this enters, draw a card."
fn drawer(white: bool) -> CardDef {
    let mut d = CardDef::creature("Drawer", "{1}", 1, 1, Keywords::NONE);
    d.colors[0] = white;
    d.triggers.push(Trigger {
        when: When::Enters,
        ability: Ability::new(vec![], vec![Effect::Draw { who: Who::You, n: 1 }]),
    });
    d
}

/// Casts `card` and passes until its enters trigger is on the stack, seat 0 to act.
fn cast_to_trigger(g: &mut Game, card: ObjId) {
    act(g, Action::Cast(card));
    pass_until(g, |g| {
        g.objects[card.0 as usize].zone == Zone::Battlefield
            && g.items.len() == 1
            && g.pending == Pending::Priority(0)
    });
}

#[test]
fn ability_from_a_creature_source_is_checked_and_copied_n_times() {
    let mut g = game_with(2, 2);
    let c = made_up(&mut g, copier(W5cCopyOnly::AbilityFromCreatureSource, 3));
    let w = made_up(&mut g, drawer(true));
    let cp = put_def(&mut g, 0, c);
    let card = hand_def(&mut g, 0, w);
    cast_to_trigger(&mut g, card);
    let before = g.players[0].hand.len();
    act(&mut g, Action::Activate(cp, 0));
    assert_eq!(object_targets(&g), vec![card]);
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(card))) {
            Action::Target(Target::Object(card))
        } else {
            l[0]
        }
    });
    assert_eq!(
        g.players[0].hand.len(),
        before + 4,
        "the trigger and three copies"
    );
}

#[test]
fn ability_from_a_colorless_source_only() {
    let mut g = game_with(2, 2);
    let c = made_up(&mut g, copier(W5cCopyOnly::AbilityFromColorlessSource, 1));
    let (white, colorless) = (made_up(&mut g, drawer(true)), made_up(&mut g, drawer(false)));
    let cp = put_def(&mut g, 0, c);
    let card = hand_def(&mut g, 0, white);
    cast_to_trigger(&mut g, card);
    assert!(!can(&g, Action::Activate(cp, 0)), "a white source");
    run(&mut g, |g| g.legal_actions()[0]);
    let card = hand_def(&mut g, 0, colorless);
    cast_to_trigger(&mut g, card);
    let before = g.players[0].hand.len();
    act(&mut g, Action::Activate(cp, 0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(card))) {
            Action::Target(Target::Object(card))
        } else {
            l[0]
        }
    });
    assert_eq!(g.players[0].hand.len(), before + 2);
}

/// A {0} instant: gravestorm, "Draw a card."
fn grave_draw() -> CardDef {
    let mut d = CardDef::spell(
        "Grave Draw",
        "{0}",
        true,
        Ability::new(vec![], vec![Effect::Draw { who: Who::You, n: 1 }]),
    );
    d.lp_pb.w5c_copy.gravestorm = true;
    d.triggers.push(Trigger {
        when: When::YouCastThis,
        ability: Ability::new(vec![], vec![lane(W5cCopyEffect::Gravestorm)]),
    });
    d
}

/// A {0} instant: "Destroy target creature."
fn kill() -> CardDef {
    CardDef::spell(
        "Kill",
        "{0}",
        true,
        Ability::new(vec![Filter::CREATURE], vec![Effect::Destroy(0)]),
    )
}

#[test]
fn gravestorm_counts_tokens_and_cards_this_turn_only() {
    let mut g = game_with(2, 2);
    let (gd, k) = (made_up(&mut g, grave_draw()), made_up(&mut g, kill()));
    // In the game before the deaths (the count is kept once a gravestorm card is in the game).
    let c = hand_def(&mut g, 0, gd);
    let tok = g.add_card(1, token_def("Soldier"), Zone::Battlefield);
    let bear = put(&mut g, 1, "Grizzly Bears");
    for victim in [tok, bear] {
        let c = hand_def(&mut g, 0, k);
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Target(Target::Object(victim)));
        run(&mut g, |g| g.legal_actions()[0]);
    }
    let before = g.players[0].hand.len();
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| g.legal_actions()[0]);
    assert_eq!(
        g.players[0].hand.len(),
        before + 3 - 1,
        "a token and a card died: two copies"
    );
    // Seat 1's turn: nothing has died this turn.
    pass_until(&mut g, |g| {
        g.turn == 4 && g.step == Step::Main1 && g.pending == Pending::Priority(1)
    });
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(0));
    let before = g.players[0].hand.len();
    let c = hand_def(&mut g, 0, gd);
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| g.legal_actions()[0]);
    assert_eq!(
        g.players[0].hand.len(),
        before + 1 - 1 + 1,
        "added, cast, drew once: no copies"
    );
}

#[test]
fn gravestorm_counts_as_the_trigger_resolves() {
    let mut g = game_with(2, 2);
    let (gd, k) = (made_up(&mut g, grave_draw()), made_up(&mut g, kill()));
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand_def(&mut g, 0, gd);
    act(&mut g, Action::Cast(c));
    // In response to the gravestorm trigger, a creature dies: it counts.
    let kc = hand_def(&mut g, 0, k);
    let before = g.players[0].hand.len();
    act(&mut g, Action::Cast(kc));
    act(&mut g, Action::Target(Target::Object(bear)));
    run(&mut g, |g| g.legal_actions()[0]);
    assert_eq!(g.players[0].hand.len(), before - 1 + 2, "the spell and one copy");
}

#[test]
fn populate_with_a_rider_does_nothing_without_a_token_and_never_touches_older_tokens() {
    let mut g = game_with(2, 2);
    let mut d = CardDef::creature("Popper", "{1}", 1, 1, Keywords::NONE);
    d.triggers.push(Trigger {
        when: When::Enters,
        ability: Ability::new(vec![], vec![lane(W5cCopyEffect::PopulateHasteSacrificeAtEnd)]),
    });
    let pop = made_up(&mut g, d);
    let c = hand_def(&mut g, 0, pop);
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| g.legal_actions()[0]);
    assert!(g.permanents(0).all(|x| !g.is_token(x)), "no token to copy");
    let soldier = g.add_card(0, token_def("Soldier"), Zone::Battlefield);
    let c = hand_def(&mut g, 0, pop);
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| g.legal_actions()[0]);
    let toks: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
    assert_eq!(toks.len(), 2);
    let new = toks.into_iter().find(|&x| x != soldier).unwrap();
    assert!(g.keywords(new).has(Keywords::HASTE) && g.objects[new.0 as usize].sacrifice_at_end);
    assert!(
        !g.objects[soldier.0 as usize].sacrifice_at_end,
        "the populated token is untouched"
    );
}

#[test]
fn tokens_goaded_for_the_rest_of_the_game_four_players() {
    let mut g = game_with(4, 1);
    let soldier = token_def("Soldier");
    let s = sorcery(
        "Gift of Goads",
        "{0}",
        vec![],
        vec![
            Effect::CreateToken {
                who: Who::EachOpponent,
                def: soldier,
                n: 1,
            },
            lane(W5cCopyEffect::GoadLastCreatedForever),
        ],
    );
    let s = made_up(&mut g, s);
    let c = hand_def(&mut g, 0, s);
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| g.legal_actions()[0]);
    for q in 1..4 {
        let t: Vec<ObjId> = g.permanents(q).filter(|&x| g.is_token(x)).collect();
        assert_eq!(t.len(), 1, "seat {q}");
        assert!(g
            .goaded
            .iter()
            .any(|&(x, _, until, by)| x == t[0] && until == u32::MAX && by == 0));
    }
}

#[test]
fn the_card_exiled_from_your_graveyard_is_found_for_a_copy() {
    use bolt_core::effect::{W3cObjs, W3cTokens};
    let mut g = game_with(2, 1);
    let s = sorcery(
        "Grave Mirror",
        "{0}",
        vec![],
        vec![
            lane(W5cCopyEffect::SnapshotGraveyard),
            Effect::MayExileFromGraveyard {
                n: 1,
                creature_only: true,
            },
            lane(W5cCopyEffect::FoundExiledFromGraveyard),
            W3cTokens::of(W3cObjs::Found).effect(),
        ],
    );
    let s = made_up(&mut g, s);
    let bear = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
    let angel = g.add_card(0, cid("Serra Angel"), Zone::Graveyard);
    let c = hand_def(&mut g, 0, s);
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(angel)) {
            Action::Pick(angel)
        } else {
            l[0]
        }
    });
    assert_eq!(g.objects[angel.0 as usize].zone, Zone::Exile);
    assert_eq!(g.objects[bear.0 as usize].zone, Zone::Graveyard);
    let copies: Vec<ObjId> = g
        .permanents(0)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == "Serra Angel")
        .collect();
    assert_eq!(copies.len(), 1, "a copy of the card exiled, not of the other");
}
