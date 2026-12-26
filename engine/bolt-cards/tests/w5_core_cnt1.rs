//! Push 5 core, lane cnt1: the counts, the condition and the effects of bolt-core game/w5c_cnt1.rs,
//! each tested on a made-up card that opts in. The real cards are in tests/w5_cnt1.rs. Helpers
//! copied from tests/w5_core_post1.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::effect::{W3cCast, W3cKind, W3cWhen};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, Activated, CardDef, CommanderOptions, Condition, Controller, Decision, Effect, Filter,
    Game, Keywords, ManaCost, ObjId, Pending, Step, Target, Trigger, W5cCnt1Count as C, W5cCnt1Effect,
    W5cCnt1If, When, Who, Zone,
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
    if n > 2 {
        g.multi_combat = true;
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

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Resolves everything on the stack, answering targets and decisions with `f`.
fn run_with(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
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

fn settle(g: &mut Game) {
    run_with(g, first);
}

/// Answers targets and picks with the first offered of `want` (else the first legal action).
fn pick(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

/// Passes until `done` (no attacks or blocks; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

fn sorcery(name: &str, cost: &str, targets: Vec<Filter>, effects: Vec<Effect>) -> CardDef {
    CardDef::spell(name, cost, false, Ability::new(targets, effects))
}

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

fn leak<T>(x: T) -> &'static T {
    Box::leak(Box::new(x))
}

fn lane(e: W5cCnt1Effect) -> Effect {
    Effect::LaneW5cCnt1(e)
}

/// Seat 0 casts a made-up sorcery "You gain life equal to `count`" (with `ext` applied to it) and
/// resolves it, answering with `f`; the life gained.
fn count_with(g: &mut Game, count: N, ext: fn(&mut CardDef), f: impl FnMut(&Game) -> Action) -> i32 {
    let mut d = sorcery(
        "Test Counter",
        "{1}",
        vec![],
        vec![run(count, Do::GainLife(W::You))],
    );
    ext(&mut d);
    let def = made_up(g, d);
    let c = g.add_card(0, def, Zone::Hand);
    let before = g.players[0].life;
    act(g, Action::Cast(c));
    run_with(g, f);
    g.players[0].life - before
}

fn count_of(g: &mut Game, count: N) -> i32 {
    count_with(g, count, |_| {}, first)
}

fn creature(g: &mut Game, name: &str, subtypes: &[&str], changeling: bool) -> usize {
    let mut d = CardDef::creature(name, "{1}", 1, 1, Keywords::NONE);
    d.subtypes = subtypes.iter().map(|s| s.to_string()).collect();
    d.changeling = changeling;
    made_up(g, d)
}

fn token_def(g: &Game, name: &str) -> usize {
    g.defs
        .iter()
        .position(|d| d.token && d.name == name)
        .unwrap_or_else(|| panic!("{name} token"))
}

// ---- the gate ----

#[test]
fn the_gate_stays_off_without_the_lanes_cards() {
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Grizzly Bears");
    assert!(!g.w5ccnt1.on && !g.w5ccnt1.discards_on);
    let mut d = CardDef::creature("Test Watcher", "{1}", 1, 1, Keywords::NONE);
    d.lp_pb.w5c_cnt1.cast_x = true;
    let w = made_up(&mut g, d);
    put_def(&mut g, 0, w);
    assert!(g.w5ccnt1.on && !g.w5ccnt1.discards_on);
    let mut d = CardDef::creature("Test Discarder", "{1}", 1, 1, Keywords::NONE);
    d.lp_pb.w5c_cnt1.tracks_discards = true;
    let w = made_up(&mut g, d);
    put_def(&mut g, 0, w);
    assert!(g.w5ccnt1.discards_on);
}

// ---- counts ----

#[test]
fn federation_counts_creature_types_among_your_non_borg_creatures() {
    let mut g = game_with(4, 3);
    put(&mut g, 0, "Grizzly Bears"); // Bear
    let hw = creature(&mut g, "Test Human Wizard", &["Human", "Wizard"], false);
    put_def(&mut g, 0, hw); // Human, Wizard
    let hw2 = creature(&mut g, "Test Human Wizard Two", &["Human", "Wizard"], false);
    put_def(&mut g, 0, hw2); // nothing new
    let borg = creature(&mut g, "Test Borg Drone", &["Borg", "Drone"], false);
    put_def(&mut g, 0, borg); // a Borg: its Drone doesn't count
    let shifter = creature(&mut g, "Test Shapeshifter", &["Shapeshifter"], true);
    put_def(&mut g, 0, shifter); // changeling: every type, Borg included
    let elf = creature(&mut g, "Test Elf", &["Elf"], false);
    put_def(&mut g, 2, elf); // not yours
    assert_eq!(count_of(&mut g, N::W5cCnt1(C::Federation)), 3);
    // A type a creature gained counts (a Vehicle subtype never does).
    let mut d = CardDef::creature("Test Golem Vehicle", "{1}", 1, 1, Keywords::NONE);
    d.subtypes = vec!["Vehicle".to_string()];
    d.types.artifact = true;
    let v = made_up(&mut g, d);
    let x = put_def(&mut g, 0, v);
    g.objects[x.0 as usize].extra_subtypes.push("Golem");
    assert_eq!(count_of(&mut g, N::W5cCnt1(C::Federation)), 4);
}

#[test]
fn parley_counts_each_players_top_card() {
    let mut g = game_with(4, 1);
    g.add_card(2, cid("Grizzly Bears"), Zone::Library); // seat 2's top card: nonland
    assert_eq!(count_of(&mut g, N::W5cCnt1(C::TopOfLibraries { land: true })), 3);
    assert_eq!(count_of(&mut g, N::W5cCnt1(C::TopOfLibraries { land: false })), 1);
}

#[test]
fn graveyards_with_seven_or_more_cards() {
    let mut g = game_with(4, 1);
    for _ in 0..7 {
        g.add_card(2, cid("Plains"), Zone::Graveyard);
    }
    for _ in 0..6 {
        g.add_card(0, cid("Plains"), Zone::Graveyard);
    }
    assert_eq!(count_of(&mut g, N::W5cCnt1(C::GraveyardsWithAtLeast(7))), 1);
    g.add_card(0, cid("Plains"), Zone::Graveyard);
    assert_eq!(count_of(&mut g, N::W5cCnt1(C::GraveyardsWithAtLeast(7))), 2);
}

#[test]
fn the_most_cards_in_hand_and_the_difference_for_each_player() {
    let mut g = game_with(4, 1);
    for _ in 0..4 {
        g.add_card(2, cid("Plains"), Zone::Hand);
    }
    let most = g.players[2].hand.len() as i32;
    // The counter sorcery leaves seat 0's hand as it's cast.
    assert_eq!(count_of(&mut g, N::W5cCnt1(C::GreatestHand)), most);
    // "Draws cards equal to the difference": each player's own, counted before anyone draws.
    let hands: Vec<usize> = (0..4).map(|p| g.players[p].hand.len()).collect();
    let difference = N::Minus(leak(N::W5cCnt1(C::GreatestHand)), leak(N::Hand(W::Each)));
    let d = sorcery(
        "Test Tales",
        "{1}",
        vec![],
        vec![run(difference, Do::Draw(W::Everyone))],
    );
    let def = made_up(&mut g, d);
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    for p in 0..4 {
        let want = hands[p].max(most as usize);
        assert_eq!(g.players[p].hand.len(), want, "seat {p}");
    }
}

#[test]
fn the_greatest_number_of_cards_one_opponent_drew() {
    let mut g = game_with(4, 1);
    let d = sorcery(
        "Test Draws",
        "{1}",
        vec![],
        vec![
            run(N::Fixed(3), Do::Draw(W::Opponents)),
            run(N::Fixed(5), Do::Draw(W::You)),
        ],
    );
    let def = made_up(&mut g, d);
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    // Each opponent drew 3 (not 9 together); your own 5 don't count.
    assert_eq!(count_of(&mut g, N::W5cCnt1(C::GreatestDrawnByAnOpponent)), 3);
}

#[test]
fn mana_spent_to_cast_the_spell() {
    let mut g = game_with(2, 3);
    let d = sorcery(
        "Test Spent",
        "{2}{W}",
        vec![],
        vec![run(N::W5cCnt1(C::ManaSpentSource), Do::GainLife(W::You))],
    );
    let def = made_up(&mut g, d);
    let c = g.add_card(0, def, Zone::Hand);
    let before = g.players[0].life;
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(g.players[0].life - before, 3);
    // X counts: {X}{R} with X = 4 is five mana.
    let d = sorcery(
        "Test Spent X",
        "{X}{R}",
        vec![],
        vec![run(N::W5cCnt1(C::ManaSpentSource), Do::GainLife(W::You))],
    );
    let def = made_up(&mut g, d);
    let c = g.add_card(0, def, Zone::Hand);
    let before = g.players[0].life;
    act(&mut g, Action::CastX(c, 4));
    settle(&mut g);
    assert_eq!(g.players[0].life - before, 5);
}

#[test]
fn a_count_only_if_the_spell_was_cast_from_a_graveyard() {
    let mut g = game_with(2, 3);
    let count = N::W5cCnt1(C::IfSourceCastFromGraveyard(leak(N::Fixed(4))));
    let mut d = sorcery(
        "Test Recruit",
        "{1}",
        vec![],
        vec![run(count, Do::GainLife(W::You))],
    );
    d.flashback = ManaCost::parse("{2}");
    let def = made_up(&mut g, d);
    let c = g.add_card(0, def, Zone::Hand);
    let before = g.players[0].life;
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(g.players[0].life, before, "cast from hand: 0");
    assert_eq!(g.objects[c.0 as usize].zone, Zone::Graveyard);
    act(&mut g, Action::CastFlashback(c));
    settle(&mut g);
    assert_eq!(g.players[0].life - before, 4, "cast from the graveyard");
}

#[test]
fn card_types_and_mana_value_discarded_this_way() {
    let mut g = game_with(2, 3);
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Hand);
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Hand);
    let want = vec![
        Action::Pick(bears),
        Action::Pick(bolt),
        Action::Discard(bears),
        Action::Discard(bolt),
    ];
    let types = N::Sum(leak([N::Fixed(0), N::W5cCnt1(C::DiscardedTypes)]));
    let d = sorcery(
        "Test Discard",
        "{1}",
        vec![],
        vec![
            run(N::Fixed(2), Do::Discard(W::You)),
            run(types, Do::GainLife(W::You)),
            run(N::W5cCnt1(C::DiscardedMv), Do::LoseLife(W::Opponents)),
        ],
    );
    let mut d = d;
    d.lp_pb.w5c_cnt1.tracks_discards = true;
    let def = made_up(&mut g, d);
    let c = g.add_card(0, def, Zone::Hand);
    let (me, them) = (g.players[0].life, g.players[1].life);
    act(&mut g, Action::Cast(c));
    run_with(&mut g, pick(want));
    assert_eq!(g.objects[bears.0 as usize].zone, Zone::Graveyard);
    assert_eq!(g.objects[bolt.0 as usize].zone, Zone::Graveyard);
    assert_eq!(g.players[0].life - me, 2, "creature and instant");
    assert_eq!(them - g.players[1].life, 3, "mana values 2 + 1");
    // A later resolution doesn't see them.
    assert_eq!(count_of(&mut g, N::W5cCnt1(C::DiscardedTypes)), 0);
}

#[test]
fn nontoken_creatures_that_entered_under_your_control_this_turn() {
    let mut g = game_with(2, 3);
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Hand);
    act(&mut g, Action::Cast(bears));
    settle(&mut g);
    let soldier = token_def(&g, "Soldier");
    let d = sorcery(
        "Test Tokens",
        "{1}",
        vec![],
        vec![run(
            N::Fixed(2),
            Do::Tokens {
                who: W::You,
                def: soldier,
            },
        )],
    );
    let def = made_up(&mut g, d);
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    put(&mut g, 0, "Colossal Dreadmaw"); // put there directly: it didn't enter this turn
    assert_eq!(count_of(&mut g, N::W5cCnt1(C::NontokenCreaturesEntered)), 1);
}

#[test]
fn card_types_among_your_permanents_and_graveyard() {
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Grizzly Bears");
    g.add_card(0, cid("Lightning Bolt"), Zone::Graveyard);
    g.add_card(1, cid("Divination"), Zone::Graveyard); // not yours
                                                       // Land, creature, instant (the counter itself is on the stack as it resolves).
    assert_eq!(
        count_of(&mut g, N::W5cCnt1(C::CardTypesYourPermanentsAndGraveyard)),
        3
    );
    assert_eq!(count_of(&mut g, N::W5cCnt1(C::StartingLife)), 40);
}

#[test]
fn every_count_at_least_is_an_intervening_if() {
    let mut g = game_with(2, 3);
    let all: &'static [(&'static N, i32)] = leak([
        (leak(N::Fixed(1)), 1),
        (leak(N::Permanents(W::You, What::CREATURE)), 2),
    ]);
    let mut d = CardDef::creature("Test Checker", "{1}", 1, 1, Keywords::NONE);
    let mut ability = Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 5 }]);
    ability.condition = Some(Condition::W5cCnt1(W5cCnt1If::AllAtLeast(all)));
    d.triggers.push(Trigger {
        when: When::Enters,
        ability,
    });
    let def = made_up(&mut g, d);
    let life = g.players[0].life;
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(g.players[0].life, life, "one creature: not both");
    put(&mut g, 0, "Grizzly Bears");
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(g.players[0].life, life + 5);
}

// ---- last-known X of a cast spell ----

/// A watcher: "Whenever you cast a spell with {X} in its mana cost, you gain X life."
fn x_watcher(g: &mut Game, cast_x: bool) -> usize {
    let mut d = CardDef::creature("Test X Watcher", "{1}", 1, 1, Keywords::NONE);
    d.lp_pb.w5c_cnt1.cast_x = cast_x;
    let when = When::W3cC(W3cWhen::YouCast(W3cCast {
        has_x: true,
        ..W3cCast::of(W3cKind::Any)
    }));
    d.triggers.push(Trigger {
        when,
        ability: Ability::new(vec![], vec![run(N::X, Do::GainLife(W::You))]),
    });
    made_up(g, d)
}

#[test]
fn the_cast_spells_x_is_remembered_even_if_the_spell_is_countered() {
    let mut g = game_with(2, 4);
    let w = x_watcher(&mut g, true);
    put_def(&mut g, 0, w);
    let blast = g.add_card(0, cid("Stroke of Genius"), Zone::Hand);
    let life = g.players[0].life;
    act(&mut g, Action::CastX(blast, 3));
    act(&mut g, Action::Target(Target::Player(1)));
    // The trigger is on the stack above Blaze: counter Blaze first.
    let cs = g.add_card(0, cid("Counterspell"), Zone::Hand);
    while !legal(&g, Action::Cast(cs)) {
        let a = first(&g);
        act(&mut g, a);
    }
    act(&mut g, Action::Cast(cs));
    run_with(&mut g, pick(vec![Action::Target(Target::Object(blast))]));
    assert_eq!(g.objects[blast.0 as usize].zone, Zone::Graveyard, "countered");
    assert_eq!(g.players[0].life, life + 3, "X is still 3");
}

#[test]
fn a_watcher_without_the_flag_keeps_its_old_x_of_zero() {
    let mut g = game_with(2, 4);
    let w = x_watcher(&mut g, false);
    put_def(&mut g, 0, w);
    let blast = g.add_card(0, cid("Stroke of Genius"), Zone::Hand);
    let life = g.players[0].life;
    act(&mut g, Action::CastX(blast, 3));
    run_with(&mut g, pick(vec![Action::Target(Target::Player(1))]));
    assert_eq!(g.players[0].life, life, "the trigger's own X, 0, as before");
}

// ---- effects ----

#[test]
fn destroy_each_creature_with_mana_value_equal_to_the_count() {
    let mut g = game_with(4, 1);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let giant = put(&mut g, 0, "Colossal Dreadmaw");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let d = sorcery(
        "Test Plasm",
        "{1}",
        vec![],
        vec![lane(W5cCnt1Effect::DestroyCreaturesMvEquals(leak(N::Fixed(2))))],
    );
    let def = made_up(&mut g, d);
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(g.objects[bears.0 as usize].zone, Zone::Graveyard);
    assert_eq!(g.objects[theirs.0 as usize].zone, Zone::Graveyard);
    assert_eq!(g.objects[giant.0 as usize].zone, Zone::Battlefield);
}

#[test]
fn reveal_the_top_x_and_put_the_permanents_onto_the_battlefield_tapped() {
    let mut g = game_with(2, 1);
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Library);
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let forest = g.add_card(0, cid("Forest"), Zone::Library); // top
    let d = sorcery(
        "Test Timeline",
        "{1}",
        vec![],
        vec![lane(W5cCnt1Effect::RevealTopPermanentsTapped(leak(N::Fixed(3))))],
    );
    let def = made_up(&mut g, d);
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    for x in [bears, forest] {
        assert_eq!(g.objects[x.0 as usize].zone, Zone::Battlefield);
        assert!(g.objects[x.0 as usize].tapped);
    }
    assert_eq!(g.players[0].library[0], bolt, "the rest on the bottom");
}

#[test]
fn base_power_and_toughness_for_good() {
    let mut g = game_with(2, 3);
    let mut d = CardDef::creature("Test Grower", "{1}", 0, 4, Keywords::NONE);
    d.activated.push(Activated {
        mana: ManaCost::parse("{1}").unwrap(),
        ability: Ability::new(vec![], vec![lane(W5cCnt1Effect::BasePtSelfForGood(7, 9))]),
        ..Activated::default()
    });
    let def = made_up(&mut g, d);
    let x = put_def(&mut g, 0, def);
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    assert_eq!((g.power(x), g.toughness(x)), (7, 9));
    advance(&mut g, |g| g.active == 1 && g.step == Step::Main1);
    assert_eq!((g.power(x), g.toughness(x)), (7, 9), "no duration");
}

#[test]
fn the_nth_resolution_runs_the_other_branch() {
    let mut g = game_with(2, 3);
    let mut d = CardDef::creature("Test Gatherer", "{1}", 1, 1, Keywords::NONE);
    let nth = W5cCnt1Effect::NthElse {
        key: 0,
        nth: 2,
        then: vec![Effect::GainLife { who: Who::You, n: 10 }].leak(),
        otherwise: vec![Effect::GainLife { who: Who::You, n: 1 }].leak(),
    };
    d.triggers.push(Trigger {
        when: When::AnotherCreatureYouControlEnters,
        ability: Ability::new(vec![], vec![lane(nth)]),
    });
    let def = made_up(&mut g, d);
    put_def(&mut g, 0, def);
    let soldier = token_def(&g, "Soldier");
    let s = sorcery(
        "Test Tokens",
        "{1}",
        vec![],
        vec![run(
            N::Fixed(3),
            Do::Tokens {
                who: W::You,
                def: soldier,
            },
        )],
    );
    let s = made_up(&mut g, s);
    let life = g.players[0].life;
    let c = g.add_card(0, s, Zone::Hand);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(
        g.players[0].life,
        life + 1 + 10 + 1,
        "first, second (instead), third"
    );
}

#[test]
fn a_counter_on_each_creature_that_entered_under_your_control_this_turn() {
    let mut g = game_with(4, 3);
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Hand);
    act(&mut g, Action::Cast(bears));
    settle(&mut g);
    let old = put(&mut g, 0, "Colossal Dreadmaw");
    let d = sorcery(
        "Test Shaile",
        "{1}",
        vec![],
        vec![lane(W5cCnt1Effect::CounterOnEachEnteredUnderYou)],
    );
    let def = made_up(&mut g, d);
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(g.objects[bears.0 as usize].counters, 1);
    assert_eq!(g.objects[old.0 as usize].counters, 0);
    // Seat 2 gains control of the Bears: it still entered under seat 0's control, not seat 2's.
    g.objects[bears.0 as usize].controller = 2;
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(g.objects[bears.0 as usize].counters, 2);
}

#[test]
fn keen_duelist_reveal_against_a_non_adjacent_opponent() {
    let mut g = game_with(4, 3);
    let mine = g.add_card(0, cid("Grizzly Bears"), Zone::Library); // mana value 2
    let theirs = g.add_card(2, cid("Colossal Dreadmaw"), Zone::Library); // mana value 6
    let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
    let d = sorcery(
        "Test Duel",
        "{1}",
        vec![opp],
        vec![lane(W5cCnt1Effect::KeenDuelist(0))],
    );
    let def = made_up(&mut g, d);
    let c = g.add_card(0, def, Zone::Hand);
    let life: Vec<i32> = (0..4).map(|p| g.players[p].life).collect();
    act(&mut g, Action::Cast(c));
    run_with(&mut g, pick(vec![Action::Target(Target::Player(2))]));
    assert_eq!(g.players[0].life, life[0] - 6);
    assert_eq!(g.players[2].life, life[2] - 2);
    assert_eq!((g.players[1].life, g.players[3].life), (life[1], life[3]));
    assert_eq!(g.objects[mine.0 as usize].zone, Zone::Hand);
    assert_eq!(g.objects[theirs.0 as usize].zone, Zone::Hand);
    assert_eq!(g.objects[theirs.0 as usize].owner, 2);
}
