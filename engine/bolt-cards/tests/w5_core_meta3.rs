//! Push 5 core, lane meta3: two-color and spell-type filters, planeswalkers exiled instead of
//! dying, Duress's discard, counter-unless-pays-then-exile, draw plus one, destroy all tapped or
//! untapped creatures, can't attack or block, blocks only fliers, uncounterable instants and
//! sorceries, Choke, the scopes, the colorless pick, the several-colors cast trigger and the wider
//! creature-type choice (bolt-core game/w5c_meta3.rs), each tested on a made-up card that opts in.
//! The real cards are in tests/w5_meta3.rs. Helpers copied from tests/w5_core_std1.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::effect::{Controller, Filter, Scope, Static};
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, Activated, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, LookRest,
    LookTo, ManaCost, ObjId, Pending, Pick, Step, Target, Trigger, W5cMeta3Effect, W5cMeta3Only, When, Who,
    Zone,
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

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.objects[x.0 as usize].tapped)
        .count()
}

fn lane(e: W5cMeta3Effect) -> Effect {
    Effect::LaneW5cMeta3(e)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn empty_hand(g: &mut Game, p: usize) {
    while let Some(x) = g.players[p].hand.pop() {
        g.objects[x.0 as usize].zone = Zone::Graveyard;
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

fn creature(name: &str, cost: &str, p: i32, t: i32) -> CardDef {
    CardDef::creature(name, cost, p, t, Keywords::NONE)
}

fn instant(name: &str, cost: &str, targets: Vec<Filter>, effects: Vec<Effect>) -> CardDef {
    CardDef::spell(name, cost, true, Ability::new(targets, effects))
}

fn static_of(scope: Scope, power: i32, toughness: i32) -> Static {
    Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope,
        your_turn_only: false,
        condition: None,
        power,
        toughness,
        keywords: Keywords::NONE,
        set_colors: None,
        becomes_land: false,
    }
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

const SPELL: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    spells: true,
    ..Filter::ANY
};

// ---- filters ----

/// `W5cMeta3Only::Colors`: a permanent of either color, not of neither; spells too.
#[test]
fn either_of_two_colors_filter() {
    let mut g = game_with(2, 1);
    let f = Filter {
        w5c_meta3: W5cMeta3Only::Colors(0b01010),
        ..Filter::CREATURE
    }; // blue or red
    let def = made_up(
        &mut g,
        instant("Test Kill", "{0}", vec![f], vec![Effect::Destroy(0)]),
    );
    let red = put(&mut g, 1, "Shivan Dragon");
    let green = put(&mut g, 1, "Llanowar Elves");
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    let t = object_targets(&g);
    assert!(t.contains(&red) && !t.contains(&green), "{t:?}");
    act(&mut g, Action::Target(Target::Object(red)));
    run(&mut g, first);
    assert_eq!(zone(&g, red), Zone::Graveyard);
}

/// `W5cMeta3Only::CreatureOrEnchantmentSpell`: creature and enchantment spells, not instants.
#[test]
fn creature_or_enchantment_spell_filter() {
    let mut g = game_with(2, 3);
    let f = Filter {
        w5c_meta3: W5cMeta3Only::CreatureOrEnchantmentSpell,
        ..SPELL
    };
    let def = made_up(
        &mut g,
        instant("Test Counter", "{0}", vec![f], vec![Effect::Counter(0)]),
    );
    let arena = g.add_card(0, cid("Phyrexian Arena"), Zone::Hand);
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(arena));
    act(&mut g, Action::Cast(c));
    assert!(object_targets(&g).contains(&arena));
    act(&mut g, Action::Target(Target::Object(arena)));
    run(&mut g, first);
    assert_eq!(zone(&g, arena), Zone::Graveyard, "countered");

    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Hand);
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Hand);
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(bears));
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, Action::Cast(c));
    let t = object_targets(&g);
    assert!(t.contains(&bears) && !t.contains(&bolt), "{t:?}");
}

// ---- exile instead of dying ----

/// A planeswalker (and a creature) marked this turn is exiled when it would die; next turn, not.
#[test]
fn planeswalker_exiled_instead_of_dying_this_turn() {
    let mut g = game_with(2, 1);
    let def = made_up(
        &mut g,
        instant(
            "Test Burn",
            "{0}",
            vec![Filter {
                players: false,
                ..Filter::ANY
            }],
            vec![lane(W5cMeta3Effect::ExileIfDiesThisTurn(0))],
        ),
    );
    let lili = put(&mut g, 1, "Liliana of the Veil");
    g.objects[lili.0 as usize].loyalty = 3;
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(lili)));
    run(&mut g, first);
    assert_eq!(zone(&g, lili), Zone::Battlefield, "only marked");
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Hand);
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Object(lili)));
    run(&mut g, first);
    assert_eq!(zone(&g, lili), Zone::Exile);

    // Marked, but it dies on a later turn: the graveyard.
    let mut g = game_with(2, 1);
    let def = made_up(
        &mut g,
        instant(
            "Test Burn",
            "{0}",
            vec![Filter {
                players: false,
                ..Filter::ANY
            }],
            vec![lane(W5cMeta3Effect::ExileIfDiesThisTurn(0))],
        ),
    );
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(bears)));
    run(&mut g, first);
    advance(&mut g, |g| g.active == 1 && g.step == Step::Main1);
    let bolt = g.add_card(1, cid("Lightning Bolt"), Zone::Hand);
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Object(bears)));
    run(&mut g, first);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
}

// ---- discard ----

/// Duress's discard offers only noncreature, nonland cards; the plain `ChooseDiscard` after it is
/// unchanged (creatures allowed).
#[test]
fn noncreature_nonland_discard_then_plain_discard_unchanged() {
    let mut g = game_with(2, 1);
    let def = made_up(
        &mut g,
        instant(
            "Test Duress",
            "{0}",
            vec![Filter::PLAYER.controlled_by(Controller::Opponent)],
            vec![lane(W5cMeta3Effect::ChooseDiscardNoncreatureNonland(0))],
        ),
    );
    let bears = g.add_card(1, cid("Grizzly Bears"), Zone::Hand);
    let bolt = g.add_card(1, cid("Lightning Bolt"), Zone::Hand);
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        if let Some(Decision::PickDiscard { .. }) = g.decision {
            let l = g.legal_actions();
            assert!(!l.contains(&Action::Pick(bears)), "{l:?}");
            return Action::Pick(bolt);
        }
        first(g)
    });
    assert_eq!(zone(&g, bolt), Zone::Graveyard);
    let plain = made_up(
        &mut g,
        instant(
            "Test Plain",
            "{0}",
            vec![Filter::PLAYER.controlled_by(Controller::Opponent)],
            vec![Effect::ChooseDiscard { slot: 0 }],
        ),
    );
    let c = g.add_card(0, plain, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        if let Some(Decision::PickDiscard { .. }) = g.decision {
            assert!(g.legal_actions().contains(&Action::Pick(bears)));
            return Action::Pick(bears);
        }
        first(g)
    });
    assert_eq!(zone(&g, bears), Zone::Graveyard);
}

// ---- counter unless pays, exiled ----

/// Declined: exiled. Paid: it resolves, and a later Mana Leak's countered spell goes to the
/// graveyard as before.
#[test]
fn counter_unless_pays_exile_then_mana_leak_unchanged() {
    let mut g = game_with(2, 3);
    let def = made_up(
        &mut g,
        instant(
            "Test Lies",
            "{0}",
            vec![SPELL],
            vec![lane(W5cMeta3Effect::CounterUnlessPaysExile { slot: 0, n: 2 })],
        ),
    );
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Hand);
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(bears));
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(bears)));
    run(&mut g, |g| match g.decision {
        Some(Decision::PayOrCountered { .. }) => Action::Yes,
        _ => first(g),
    });
    assert_eq!(zone(&g, bears), Zone::Battlefield, "paid");
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Hand);
    let leak = g.add_card(0, cid("Mana Leak"), Zone::Hand);
    act(&mut g, Action::Cast(bears));
    act(&mut g, Action::Cast(leak));
    act(&mut g, Action::Target(Target::Object(bears)));
    run(&mut g, |g| match g.decision {
        Some(Decision::PayOrCountered { .. }) => Action::No,
        _ => first(g),
    });
    assert_eq!(
        zone(&g, bears),
        Zone::Graveyard,
        "Mana Leak: its owner's graveyard"
    );
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Hand);
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(bears));
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(bears)));
    run(&mut g, |g| match g.decision {
        Some(Decision::PayOrCountered { .. }) => Action::No,
        _ => first(g),
    });
    assert_eq!(zone(&g, bears), Zone::Exile);
}

// ---- draw plus one ----

/// One per source: two Riddlers make a draw three; with two cards in hand, nothing.
#[test]
fn draw_plus_one_per_source() {
    let mut g = game_with(2, 1);
    let mut d = creature("Test Riddler", "{0}", 1, 1);
    d.lp_pb.w5c_meta3.draw_plus_one = true;
    let def = made_up(&mut g, d);
    put_def(&mut g, 0, def);
    put_def(&mut g, 0, def);
    let draw = made_up(
        &mut g,
        instant(
            "Test Draw",
            "{0}",
            vec![],
            vec![Effect::Draw { who: Who::You, n: 1 }],
        ),
    );
    empty_hand(&mut g, 0);
    let c = g.add_card(0, draw, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert_eq!(hand_len(&g, 0), 3);
    let c = g.add_card(0, draw, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert_eq!(hand_len(&g, 0), 4, "three cards in hand: one");
}

// ---- mass destruction, combat ----

#[test]
fn destroy_all_tapped_creatures() {
    let mut g = game_with(2, 1);
    let def = made_up(
        &mut g,
        instant(
            "Test Split",
            "{0}",
            vec![],
            vec![lane(W5cMeta3Effect::DestroyAllCreaturesTapped(true))],
        ),
    );
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    let land = put(&mut g, 1, "Forest");
    g.objects[land.0 as usize].tapped = true;
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert_eq!(zone(&g, a), Zone::Battlefield);
    assert_eq!(zone(&g, b), Zone::Graveyard);
    assert_eq!(zone(&g, land), Zone::Battlefield, "not a creature");
}

/// "Can't attack or block this turn": it can't block now; next turn it can attack.
#[test]
fn cant_attack_or_block_this_turn_only() {
    let mut g = game_with(2, 1);
    let def = made_up(
        &mut g,
        instant(
            "Test Hold",
            "{0}",
            vec![Filter::CREATURE],
            vec![lane(W5cMeta3Effect::CantAttackOrBlockThisTurn(0))],
        ),
    );
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(theirs)));
    run(&mut g, first);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(mine));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        matches!(g.pending, Pending::DeclareBlockers(1)) || g.step == Step::Main2
    });
    assert!(!g.legal_actions().contains(&Action::Block {
        blocker: theirs,
        attacker: mine
    }));
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[1].life, 38, "unblocked");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(1)));
    assert!(g.legal_actions().contains(&Action::Attack(theirs)), "next turn");
}

#[test]
fn blocks_only_fliers() {
    let mut g = game_with(2, 1);
    let mut d = CardDef::creature("Test Borrower", "{0}", 1, 1, Keywords::FLYING);
    d.lp_pb.w5c_meta3.blocks_only_fliers = true;
    let def = made_up(&mut g, d);
    let b = put_def(&mut g, 0, def);
    let plain = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let bears = put(&mut g, 1, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(1)));
    act(&mut g, Action::Attack(angel));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(0)));
    let l = g.legal_actions();
    assert!(l.contains(&Action::Block {
        blocker: b,
        attacker: angel
    }));
    assert!(!l.contains(&Action::Block {
        blocker: b,
        attacker: bears
    }));
    assert!(
        l.contains(&Action::Block {
            blocker: plain,
            attacker: bears
        }),
        "others unchanged"
    );
}

// ---- statics ----

/// Your instants and sorceries can't be countered; an opponent's can.
#[test]
fn your_instants_and_sorceries_uncounterable() {
    let mut g = game_with(2, 5);
    let mut d = creature("Test Sphinx", "{0}", 1, 1);
    d.lp_pb.w5c_meta3.your_instants_sorceries_uncounterable = true;
    let def = made_up(&mut g, d);
    put_def(&mut g, 0, def);
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Hand);
    let cs = g.add_card(0, cid("Counterspell"), Zone::Hand);
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, Action::Cast(cs));
    act(&mut g, Action::Target(Target::Object(bolt)));
    run(&mut g, first);
    assert_eq!(g.players[1].life, 37);
    // Seat 1's instant (on their turn) is countered by seat 0.
    advance(&mut g, |g| {
        g.active == 1 && g.step == Step::Main1 && g.pending == Pending::Priority(1)
    });
    let bolt = g.add_card(1, cid("Lightning Bolt"), Zone::Hand);
    let cs = g.add_card(0, cid("Counterspell"), Zone::Hand);
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(0)));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(cs));
    act(&mut g, Action::Target(Target::Object(bolt)));
    run(&mut g, first);
    assert_eq!(g.players[0].life, 40, "countered");
}

/// Choke: tapped Islands stay tapped in their controller's untap step; other lands untap.
#[test]
fn islands_dont_untap() {
    let mut g = game_with(2, 0);
    let mut d = creature("Test Choke", "{0}", 1, 1);
    d.lp_pb.w5c_meta3.choke = true;
    let def = made_up(&mut g, d);
    put_def(&mut g, 0, def);
    let island = put(&mut g, 1, "Island");
    let forest = put(&mut g, 1, "Forest");
    g.objects[island.0 as usize].tapped = true;
    g.objects[forest.0 as usize].tapped = true;
    advance(&mut g, |g| g.active == 1 && g.step == Step::Upkeep);
    assert!(g.objects[island.0 as usize].tapped);
    assert!(!g.objects[forest.0 as usize].tapped);
}

/// The three scopes: other creatures of a subtype (anyone's), creature tokens, an opponent's
/// creatures of the chosen type (a changeling included, yours not).
#[test]
fn the_scopes() {
    let mut g = game_with(2, 0);
    let mut d = creature("Test Lord", "{0}", 1, 1);
    d.subtypes = vec!["Elf".into()];
    d.statics
        .push(static_of(Scope::W5cMeta3OtherSubtypeCreatures("Elf"), 1, 1));
    let lord = made_up(&mut g, d);
    let l = put_def(&mut g, 0, lord);
    let theirs = put(&mut g, 1, "Llanowar Elves");
    assert_eq!(g.power(l), 1, "not itself");
    assert_eq!(g.power(theirs), 2);
    let changeling = put(&mut g, 1, "Changeling Outcast");
    assert_eq!(g.power(changeling), 2, "a changeling is an Elf");

    let mut g = game_with(2, 0);
    let mut d = creature("Test Illness", "{0}", 1, 1);
    d.statics.push(static_of(Scope::W5cMeta3CreatureTokens, 1, 0));
    let ill = made_up(&mut g, d);
    let src = put_def(&mut g, 0, ill);
    let token = g.defs.iter().position(|d| d.token && d.types.creature).unwrap();
    let t = g.add_card(1, token, Zone::Battlefield);
    let base = g.defs[token].power;
    assert_eq!(g.power(t), base + 1);
    assert_eq!(g.power(src), 1, "not a token");

    let mut g = game_with(2, 0);
    let mut d = creature("Test Engineer", "{0}", 1, 1);
    d.statics
        .push(static_of(Scope::W5cMeta3OpponentsCreaturesOfChosenType, 5, 0));
    let eng = made_up(&mut g, d);
    let e = put_def(&mut g, 0, eng);
    g.objects[e.0 as usize].chosen_type = Some("Elf".into());
    let theirs = put(&mut g, 1, "Llanowar Elves");
    let changeling = put(&mut g, 1, "Changeling Outcast");
    let other = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Llanowar Elves");
    assert_eq!(g.power(theirs), 6);
    assert_eq!(g.power(changeling), 6, "a changeling is an Elf");
    assert_eq!(g.power(other), 2);
    assert_eq!(g.power(mine), 1, "yours aren't");
}

/// A colorless card from a look at the top.
#[test]
fn colorless_pick() {
    let mut g = game_with(2, 0);
    let def = made_up(
        &mut g,
        instant(
            "Test Stirrings",
            "{0}",
            vec![],
            vec![Effect::LookAtTop {
                n: 3,
                pick: Pick::W5cMeta3Colorless,
                chosen_to: LookTo::Hand,
                rest_to: LookRest::LpGuBottomAnyOrder,
            }],
        ),
    );
    let ring = g.add_card(0, cid("Memnite"), Zone::Library);
    let elf = g.add_card(0, cid("Llanowar Elves"), Zone::Library);
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(ring)) {
            assert!(!l.contains(&Action::Pick(elf)));
            return Action::Pick(ring);
        }
        first(g)
    });
    assert_eq!(zone(&g, ring), Zone::Hand);
}

/// One trigger for a spell of several of the colors; none for a spell of none of them.
#[test]
fn cast_a_spell_of_any_of_several_colors() {
    let mut g = game_with(2, 3);
    let mut d = creature("Test Druid", "{0}", 1, 1);
    d.triggers.push(Trigger {
        when: When::W5cMeta3YouCastColors(0b01100), // black or red
        ability: Ability::new(vec![], vec![Effect::CountersSelf { n: 1 }]),
    });
    let def = made_up(&mut g, d);
    let x = put_def(&mut g, 0, def);
    // Terminate is black and red: one trigger.
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = g.add_card(0, cid("Terminate"), Zone::Hand);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(bears)));
    run(&mut g, first);
    assert_eq!(g.objects[x.0 as usize].counters, 1, "one trigger");
    let c = g.add_card(0, cid("Giant Growth"), Zone::Hand);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(x)));
    run(&mut g, first);
    assert_eq!(g.objects[x.0 as usize].counters, 1);
}

/// The wider creature-type choice names an opponent's creature type; without the flag, only yours.
#[test]
fn choose_any_seen_creature_type() {
    for wide in [false, true] {
        let mut g = game_with(2, 1);
        let mut d = creature("Test Chooser", "{0}", 1, 1);
        d.choose_creature_type = true;
        d.lp_pb.w5c_meta3.choose_any_seen_type = wide;
        if !wide {
            // The lane's on in both games, so only the flag differs.
            let mut other = creature("Test Other", "{0}", 1, 1);
            other.lp_pb.w5c_meta3.choke = true;
            let o = made_up(&mut g, other);
            g.add_card(0, o, Zone::Graveyard);
        }
        let def = made_up(&mut g, d);
        put(&mut g, 1, "Llanowar Elves");
        let c = g.add_card(0, def, Zone::Hand);
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::PassPriority);
        act(&mut g, Action::PassPriority);
        match &g.decision {
            Some(Decision::ChooseCreatureType { options, .. }) => {
                assert_eq!(options.iter().any(|o| o == "Elf"), wide, "{options:?}");
            }
            other => assert!(!wide, "{other:?}"),
        }
    }
}
