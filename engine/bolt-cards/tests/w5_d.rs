//! Cards push 5, lane D. Scripts in src/scripts/w5_d.rs. Helpers copied from handoff/push4/test_helpers.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj, resolve_all};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

fn supported(name: &str) {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with five of each basic land. Every priority stop is visible.
fn game_n(n: usize) -> Game {
    game_with(n, 5)
}

/// `game_n` with `k` of each basic land per player.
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

fn game2() -> Game {
    game_n(2)
}

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

/// A permanent for `p`, there since before this turn (no summoning sickness).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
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

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn yes_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::Yes) {
        Action::Yes
    } else {
        l[0]
    }
}

fn no_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::No) {
        Action::No
    } else {
        l[0]
    }
}

fn settle(g: &mut Game) {
    run(g, first);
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

/// Seat `q`'s turn `turn`, at its first main phase with priority.
fn turn_of(g: &mut Game, turn: u32, q: usize) {
    // Played through, not `start_turn`, which skips the cleanup step's "until end of turn".
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

/// Casts `card` from hand, answering targets and decisions with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Answers the first target offered of `want` (else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

fn at(id: ObjId) -> Action {
    Action::Target(Target::Object(id))
}

fn face(p: usize) -> Action {
    Action::Target(Target::Player(p))
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn land_of(g: &Game, p: usize, name: &str) -> ObjId {
    g.permanents(p).find(|&x| g.def_of(x).name == name).unwrap()
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

#[test]
fn pious_evangel_gains_transforms_and_its_back_drains_the_chosen_opponent() {
    let mut g = multi(4);
    let e = put(&mut g, 0, "Pious Evangel // Wayward Disciple");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(g.players[0].life, 41, "another creature entered");
    let plains = land_of(&g, 0, "Plains");
    act(&mut g, Action::ActivateWith(e, 0, plains));
    settle(&mut g);
    assert!(g.obj(e).transformed);
    assert_eq!(g.obj(plains).zone, Zone::Graveyard);
    let murder = hand(&mut g, 0, "Murder");
    cast_with(
        &mut g,
        murder,
        pick(vec![Target::Object(bears), Target::Player(2)]),
    );
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![42, 40, 39, 40]);
}

#[test]
fn knight_of_the_ebon_legion_pumps_and_grows_after_a_big_loss() {
    let mut g = game2();
    let k = put(&mut g, 0, "Knight of the Ebon Legion");
    act(&mut g, Action::Activate(k, 0));
    settle(&mut g);
    assert_eq!((g.power(k), g.toughness(k)), (4, 5));
    assert!(g.keywords(k).has(Keywords::DEATHTOUCH));
    for spell in ["Lightning Bolt", "Shock"] {
        let c = hand(&mut g, 0, spell);
        cast_with(&mut g, c, pick(vec![Target::Player(1)]));
    }
    assert_eq!(g.players[1].life, 35);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(k).counters, 1);
    assert_eq!((g.power(k), g.toughness(k)), (2, 3), "the pump ended");
}

#[test]
fn knight_of_the_ebon_legion_doesnt_grow_without_the_loss() {
    let mut g = game2();
    let k = put(&mut g, 0, "Knight of the Ebon Legion");
    let c = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, c, pick(vec![Target::Player(1)]));
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(k).counters, 0);
}

#[test]
fn seraph_of_the_scales_grants_itself_keywords_and_leaves_two_spirits() {
    let mut g = game2();
    let s = put(&mut g, 0, "Seraph of the Scales");
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    act(&mut g, Action::Activate(s, 1));
    settle(&mut g);
    let k = g.keywords(s);
    assert!(k.has(Keywords::VIGILANCE) && k.has(Keywords::DEATHTOUCH) && k.has(Keywords::FLYING));
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, pick(vec![Target::Object(s)]));
    let spirits: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
    assert_eq!(spirits.len(), 2);
    for x in spirits {
        assert!(g.keywords(x).has(Keywords::FLYING));
        assert_eq!((g.power(x), g.toughness(x)), (1, 1));
    }
}

#[test]
fn dranas_emissary_drains_every_opponent_on_your_upkeep() {
    let mut g = multi(4);
    put(&mut g, 0, "Drana's Emissary");
    turn_of(&mut g, 7, 0);
    assert_eq!(life(&g), vec![41, 39, 39, 39]);
}

#[test]
fn treetop_village_becomes_an_ape_until_end_of_turn() {
    let mut g = game2();
    let v = put(&mut g, 0, "Treetop Village");
    assert!(!g.types_of(v).creature);
    act(&mut g, Action::Activate(v, 0));
    settle(&mut g);
    assert!(g.types_of(v).creature && g.types_of(v).land);
    assert_eq!((g.power(v), g.toughness(v)), (3, 3));
    assert!(g.keywords(v).has(Keywords::TRAMPLE));
    turn_of(&mut g, 4, 1);
    assert!(!g.types_of(v).creature);
}

#[test]
fn treetop_village_enters_tapped() {
    let mut g = game2();
    let v = hand(&mut g, 0, "Treetop Village");
    act(&mut g, Action::PlayLand(v));
    settle(&mut g);
    assert!(g.obj(v).tapped);
}

#[test]
fn shardless_agent_cascades_into_a_cheaper_spell() {
    let mut g = game2();
    let opt = g.add_card(0, cid("Opt"), Zone::Library);
    let a = hand(&mut g, 0, "Shardless Agent");
    act(&mut g, Action::Cast(a));
    for _ in 0..50 {
        if can(&g, Action::Cast(opt)) {
            act(&mut g, Action::Cast(opt));
            break;
        }
        let x = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => yes_or_first(&g),
        };
        act(&mut g, x);
    }
    settle(&mut g);
    assert_eq!(g.obj(a).zone, Zone::Battlefield);
    assert_eq!(g.obj(opt).zone, Zone::Graveyard, "Opt was cast free");
}

#[test]
fn surgical_skullbomb_draws_or_bounces_and_draws() {
    let mut g = game2();
    let b = put(&mut g, 0, "Surgical Skullbomb");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(b, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    let b = put(&mut g, 0, "Surgical Skullbomb");
    let bears = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(b, 1));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Hand);
    assert_eq!(hand_len(&g, 0), n + 2);
}

#[test]
fn dryads_revival_returns_a_card_and_flashes_back() {
    let mut g = game2();
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let r = hand(&mut g, 0, "Dryad's Revival");
    cast_with(&mut g, r, pick(vec![Target::Object(bolt)]));
    assert_eq!(g.obj(bolt).zone, Zone::Hand);
    assert_eq!(g.obj(r).zone, Zone::Graveyard);
    let land = graveyard(&mut g, 0, "Forest");
    act(&mut g, Action::CastFlashback(r));
    run(&mut g, pick(vec![Target::Object(land)]));
    assert_eq!(g.obj(land).zone, Zone::Hand);
    assert_eq!(g.obj(r).zone, Zone::Exile);
}

fn exploiting(c: ObjId) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        [Action::Pick(c), Action::Yes, Action::Target(Target::Player(2))]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

/// Attacks player `q` with `a` and plays out combat to the second main phase.
fn attack_player(g: &mut Game, a: ObjId, q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(g, Action::AttackPlayer(a, q));
    act(g, Action::FinishAttacks);
    advance(g, |g| g.step == Step::Main2);
}

fn count(g: &Game, p: usize) -> usize {
    g.permanents(p).count()
}

#[test]
fn deathgreeter_may_gain_when_another_creature_dies() {
    let mut g = game2();
    put(&mut g, 0, "Deathgreeter");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&at(bears)) {
            at(bears)
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.players[0].life, 41);
    let elf = put(&mut g, 0, "Llanowar Elves");
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&at(elf)) {
            at(elf)
        } else {
            no_or_first(g)
        }
    });
    assert_eq!(g.players[0].life, 41, "declined");
}

#[test]
fn claws_of_gix_sacrifices_any_permanent_to_gain_one() {
    let mut g = game2();
    let c = put(&mut g, 0, "Claws of Gix");
    let land = land_of(&g, 0, "Island");
    act(&mut g, Action::ActivateWith(c, 0, land));
    settle(&mut g);
    assert_eq!(g.obj(land).zone, Zone::Graveyard);
    assert_eq!(g.players[0].life, 41);
    act(&mut g, Action::ActivateWith(c, 0, c));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Graveyard, "it can sacrifice itself");
    assert_eq!(g.players[0].life, 42);
}

#[test]
fn weaponcraft_enthusiast_fabricates_two() {
    for servos in [false, true] {
        let mut g = game2();
        let c = hand(&mut g, 0, "Weaponcraft Enthusiast");
        cast_with(&mut g, c, if servos { no_or_first } else { yes_or_first });
        let made = g.permanents(0).filter(|&x| g.is_token(x)).count();
        if servos {
            assert_eq!((made, g.obj(c).counters), (2, 0));
        } else {
            assert_eq!((made, g.obj(c).counters), (0, 2));
        }
    }
}

#[test]
fn fell_stinger_exploits_and_the_chosen_player_draws_and_loses() {
    let mut g = multi(4);
    let elf = put(&mut g, 0, "Llanowar Elves");
    let c = hand(&mut g, 0, "Fell Stinger");
    let hands: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    cast_with(&mut g, c, exploiting(elf));
    assert_eq!(g.obj(elf).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    assert_eq!(hand_len(&g, 2), hands[2] + 2);
    assert_eq!(hand_len(&g, 0), hands[0] - 1);
}

#[test]
fn pestilence_hits_every_creature_and_player_then_goes_when_none_are_left() {
    let mut g = multi(4);
    let p = put(&mut g, 0, "Pestilence");
    let elf = put(&mut g, 3, "Llanowar Elves");
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![39, 39, 39, 39]);
    assert_eq!(g.obj(elf).zone, Zone::Graveyard);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(p).zone, Zone::Graveyard, "sacrificed at the end step");
}

#[test]
fn pestilence_stays_while_a_creature_lives() {
    let mut g = game2();
    let p = put(&mut g, 0, "Pestilence");
    put(&mut g, 1, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(p).zone, Zone::Battlefield);
}

#[test]
fn lilianas_triumph_edicts_each_opponent_and_discards_with_a_liliana() {
    for with in [false, true] {
        let mut g = multi(4);
        if with {
            let l = hand(&mut g, 0, "Liliana, Dreadhorde General");
            cast_with(&mut g, l, first);
            assert_eq!(g.obj(l).zone, Zone::Battlefield);
        }
        let bears: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
        for p in 1..4 {
            hand(&mut g, p, "Plains");
        }
        let hands: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
        let c = hand(&mut g, 0, "Liliana's Triumph");
        cast_with(&mut g, c, first);
        for b in &bears {
            assert_eq!(g.obj(*b).zone, Zone::Graveyard);
        }
        for p in 1..4 {
            assert_eq!(hand_len(&g, p), hands[p] - usize::from(with), "seat {p}");
        }
    }
}

#[test]
fn illustrious_wanderglyph_makes_gnomes_each_upkeep_and_pumps_with_the_blessing() {
    let mut g = multi(4);
    let w = put(&mut g, 0, "Illustrious Wanderglyph");
    turn_of(&mut g, 5, 2);
    let gnomes: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
    assert_eq!(gnomes.len(), 2, "one each upkeep (seats 1 and 2)");
    assert!(g.types_of(gnomes[0]).artifact);
    // 25 lands + the Wanderglyph + gnomes: the city's blessing (it checks continuously).
    let ornithopter = put(&mut g, 0, "Ornithopter");
    settle(&mut g);
    assert_eq!((g.power(ornithopter), g.toughness(ornithopter)), (2, 4));
    assert_eq!((g.power(w), g.toughness(w)), (2, 2), "others only");
}

#[test]
fn illustrious_wanderglyph_doesnt_pump_without_the_blessing() {
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Illustrious Wanderglyph");
    let o = put(&mut g, 0, "Ornithopter");
    settle(&mut g);
    assert_eq!((g.power(o), g.toughness(o)), (0, 2));
}

#[test]
fn nulldrifter_draws_on_cast_and_annihilates_only_the_defender() {
    let mut g = multi(4);
    let n = hand_len(&g, 0);
    let c = hand(&mut g, 0, "Nulldrifter");
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), n + 2);
    g.objects[c.0 as usize].since_turn = 0;
    let before: Vec<usize> = (0..4).map(|p| count(&g, p)).collect();
    attack_player(&mut g, c, 2);
    let after: Vec<usize> = (0..4).map(|p| count(&g, p)).collect();
    assert_eq!(after[2], before[2] - 1);
    assert_eq!((after[1], after[3]), (before[1], before[3]));
    assert_eq!(g.players[2].life, 36);
}

#[test]
fn nulldrifter_evoked_draws_and_is_sacrificed() {
    let mut g = game2();
    let n = hand_len(&g, 0);
    let c = hand(&mut g, 0, "Nulldrifter");
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 2);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

fn tap_lands(g: &mut Game, p: usize) {
    for x in g.permanents(p).collect::<Vec<_>>() {
        if g.types_of(x).land {
            g.objects[x.0 as usize].tapped = true;
        }
    }
}

/// Answers with the first of `want` that's legal now (else the first legal action).
fn want(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        *want.iter().find(|a| l.contains(a)).unwrap_or(&l[0])
    }
}

#[test]
fn pendelhaven_pumps_only_a_one_one() {
    let mut g = game2();
    let p = put(&mut g, 0, "Pendelhaven");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let bears = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(p, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&elf) && !offered.contains(&bears));
    run(&mut g, pick(vec![Target::Object(elf)]));
    assert_eq!((g.power(elf), g.toughness(elf)), (2, 3));
}

#[test]
fn wizards_lightning_costs_two_less_with_a_wizard() {
    for wizard in [false, true] {
        let mut g = game_with(2, 0);
        put(&mut g, 0, "Mountain");
        if wizard {
            put(&mut g, 0, "Faerie Seer");
        }
        let c = hand(&mut g, 0, "Wizard's Lightning");
        assert_eq!(can(&g, Action::Cast(c)), wizard);
        if wizard {
            cast_with(&mut g, c, pick(vec![Target::Player(1)]));
            assert_eq!(g.players[1].life, 37);
        }
    }
}

#[test]
fn countersquall_counters_a_noncreature_spell_and_its_controller_loses_two() {
    let mut g = game2();
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let cs = hand(&mut g, 0, "Countersquall");
    act(&mut g, Action::Cast(bears));
    assert!(!can(&g, Action::Cast(cs)), "no noncreature spell to target");
    settle(&mut g);
    let div = hand(&mut g, 0, "Divination");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Cast(div));
    act(&mut g, Action::Cast(cs));
    run(&mut g, pick(vec![Target::Object(div)]));
    assert_eq!(g.obj(div).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n - 2, "Divination drew nothing");
    assert_eq!(g.players[0].life, 38);
}

#[test]
fn flamekin_harbinger_may_put_an_elemental_on_top() {
    let mut g = game2();
    let target = g.add_card(0, cid("Flamekin Harbinger"), Zone::Library);
    let lib = &mut g.players[0].library;
    lib.retain(|&x| x != target);
    lib.insert(0, target); // on the bottom
    let c = hand(&mut g, 0, "Flamekin Harbinger");
    cast_with(&mut g, c, want(vec![Action::Yes, Action::Pick(target)]));
    assert_eq!(*g.players[0].library.last().unwrap(), target);
}

#[test]
fn sarkhan_fireblood_loots_makes_dragon_mana_and_dragons() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Sarkhan, Fireblood");
    cast_with(&mut g, s, first);
    let card = hand(&mut g, 0, "Lightning Bolt");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Loyalty(s, 0));
    run(&mut g, want(vec![Action::Yes, Action::Discard(card)]));
    assert_eq!(g.obj(card).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n);
    assert_eq!(g.obj(s).loyalty, 4);
    turn_of(&mut g, 5, 0);
    tap_lands(&mut g, 0);
    act(&mut g, Action::Loyalty(s, 1));
    settle(&mut g);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let sprite = hand(&mut g, 0, "Sprite Dragon");
    assert!(!can(&g, Action::Cast(bears)), "only Dragon spells");
    cast_with(&mut g, sprite, first);
    assert_eq!(g.obj(sprite).zone, Zone::Battlefield);
    turn_of(&mut g, 7, 0);
    g.objects[s.0 as usize].loyalty = 7;
    act(&mut g, Action::Loyalty(s, 2));
    settle(&mut g);
    let dragons: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
    assert_eq!(dragons.len(), 4);
    for d in dragons {
        assert_eq!((g.power(d), g.toughness(d)), (5, 5));
        assert!(g.keywords(d).has(Keywords::FLYING));
        assert_eq!(g.def_of(d).colors, [false, false, false, true, false]);
    }
}

#[test]
fn thought_knot_seer_exiles_from_the_chosen_opponent_who_later_draws() {
    let mut g = multi(4);
    let bolt = hand(&mut g, 2, "Lightning Bolt");
    let hands: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    put(&mut g, 0, "Sol Ring"); // the {C}
    let c = hand(&mut g, 0, "Thought-Knot Seer");
    cast_with(&mut g, c, want(vec![face(2), Action::Pick(bolt)]));
    assert_eq!(g.obj(bolt).zone, Zone::Exile);
    assert_eq!(hand_len(&g, 2), hands[2] - 1);
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, want(vec![at(c), face(2)]));
    assert_eq!(hand_len(&g, 2), hands[2]);
    assert_eq!((hand_len(&g, 1), hand_len(&g, 3)), (hands[1], hands[3]));
}

#[test]
fn vein_ripper_drains_the_chosen_opponent_whenever_a_creature_dies() {
    let mut g = multi(4);
    let v = put(&mut g, 0, "Vein Ripper");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, want(vec![at(bears), face(2)]));
    assert_eq!(life(&g), vec![42, 40, 38, 40]);
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, want(vec![at(v), face(3)]));
    assert_eq!(g.obj(v).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![44, 40, 38, 38], "its own death too");
}

#[test]
fn vein_rippers_ward_is_a_creature_sacrifice() {
    let g = game2();
    let d = &g.defs[cid("Vein Ripper")];
    assert!(d.ward_sacrifice == 1 && d.ward_sacrifice_creature);
}

fn library_len(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

#[test]
fn feedback_bolt_hits_the_chosen_player_or_a_planeswalker_per_artifact() {
    let mut g = multi(4);
    put(&mut g, 0, "Sol Ring");
    put(&mut g, 0, "Ornithopter");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let jace = put(&mut g, 3, "Jace Beleren");
    g.objects[jace.0 as usize].loyalty = 5;
    let c = hand(&mut g, 0, "Feedback Bolt");
    act(&mut g, Action::Cast(c));
    let offered = object_targets(&g);
    assert!(offered.contains(&jace) && !offered.contains(&bears));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    let c = hand(&mut g, 0, "Feedback Bolt");
    cast_with(&mut g, c, pick(vec![Target::Object(jace)]));
    assert_eq!(g.obj(jace).loyalty, 3);
}

#[test]
fn boon_of_boseiju_pumps_by_greatest_mana_value_and_untaps() {
    let mut g = game2();
    put(&mut g, 0, "Serra Angel");
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Boon of Boseiju");
    cast_with(&mut g, c, pick(vec![Target::Object(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (7, 7));
    assert!(!g.obj(bears).tapped);
}

#[test]
fn bearded_axe_counts_equipment_dwarves_and_vehicles() {
    let mut g = game2();
    let axe = put(&mut g, 0, "Bearded Axe");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(axe, 0));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 3));
    put(&mut g, 0, "Lightning Greaves");
    put(&mut g, 1, "Lightning Greaves");
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 4), "yours only");
}

#[test]
fn knight_of_the_reliquary_grows_with_lands_and_trades_a_forest_or_plains() {
    let mut g = game2();
    let k = put(&mut g, 0, "Knight of the Reliquary");
    graveyard(&mut g, 0, "Island");
    graveyard(&mut g, 0, "Swamp");
    graveyard(&mut g, 0, "Lightning Bolt");
    assert_eq!((g.power(k), g.toughness(k)), (4, 4));
    let island = land_of(&g, 0, "Island");
    let forest = land_of(&g, 0, "Forest");
    let plains = land_of(&g, 0, "Plains");
    assert!(!can(&g, Action::ActivateWith(k, 0, island)));
    assert!(!can(&g, Action::ActivateWith(k, 0, plains)));
    assert!(can(&g, Action::ActivateWith(k, 1, plains)));
    let lands = g.permanents(0).filter(|&x| g.types_of(x).land).count();
    act(&mut g, Action::ActivateWith(k, 0, forest));
    settle(&mut g);
    assert_eq!(g.obj(forest).zone, Zone::Graveyard);
    assert_eq!(g.permanents(0).filter(|&x| g.types_of(x).land).count(), lands);
    assert_eq!((g.power(k), g.toughness(k)), (5, 5));
}

#[test]
fn king_darien_pumps_others_makes_soldiers_and_protects_tokens() {
    let mut g = game2();
    let king = put(&mut g, 0, "King Darien XLVIII");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert_eq!((g.power(bears), g.power(king)), (3, 2));
    act(&mut g, Action::Activate(king, 0));
    settle(&mut g);
    assert_eq!(g.obj(king).counters, 1);
    let soldier = g.permanents(0).find(|&x| g.is_token(x)).unwrap();
    assert_eq!((g.power(soldier), g.toughness(soldier)), (2, 2));
    assert_eq!(g.def_of(soldier).colors, [true, false, false, false, false]);
    act(&mut g, Action::Activate(king, 1));
    settle(&mut g);
    assert_eq!(g.obj(king).zone, Zone::Graveyard);
    let k = g.keywords(soldier);
    assert!(k.has(Keywords::HEXPROOF) && k.has(Keywords::INDESTRUCTIBLE));
    assert!(!g.keywords(bears).has(Keywords::HEXPROOF));
    assert_eq!(g.power(bears), 2);
}

#[test]
fn ipnu_rivulet_sacrifices_a_desert_to_mill_the_chosen_player_four() {
    let mut g = multi(4);
    let r = put(&mut g, 0, "Ipnu Rivulet");
    let libs: Vec<usize> = (0..4).map(|p| library_len(&g, p)).collect();
    act(&mut g, Action::ActivateWith(r, 0, r));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(g.obj(r).zone, Zone::Graveyard);
    let now: Vec<usize> = (0..4).map(|p| library_len(&g, p)).collect();
    assert_eq!(now, vec![libs[0], libs[1], libs[2] - 4, libs[3]]);
}

#[test]
fn seeker_of_skybreak_untaps_a_creature() {
    let mut g = game2();
    let s = put(&mut g, 0, "Seeker of Skybreak");
    let bears = put(&mut g, 1, "Grizzly Bears");
    g.objects[bears.0 as usize].tapped = true;
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert!(!g.obj(bears).tapped && g.obj(s).tapped);
}

#[test]
fn sowing_mycospawn_fetches_a_land_and_exiles_one_if_kicked() {
    for kicked in [false, true] {
        let mut g = game2();
        put(&mut g, 0, "Sol Ring");
        let theirs = land_of(&g, 1, "Forest");
        let lands = g.permanents(0).filter(|&x| g.types_of(x).land).count();
        let c = hand(&mut g, 0, "Sowing Mycospawn");
        assert_eq!(g.def_of(c).colors, [false; 5]);
        act(
            &mut g,
            if kicked {
                Action::CastKicked(c)
            } else {
                Action::Cast(c)
            },
        );
        run(&mut g, pick(vec![Target::Object(theirs)]));
        assert_eq!(g.permanents(0).filter(|&x| g.types_of(x).land).count(), lands + 1);
        let gone = if kicked { Zone::Exile } else { Zone::Battlefield };
        assert_eq!(g.obj(theirs).zone, gone);
    }
}

#[test]
fn roiling_canopy_pumps_when_a_forest_enters_with_five_others() {
    for forests in [4, 5] {
        let mut g = game_with(2, 0);
        let c = put(&mut g, 0, "Roiling Canopy");
        for _ in 0..forests {
            put(&mut g, 0, "Forest");
        }
        let bears = put(&mut g, 0, "Grizzly Bears");
        let f = hand(&mut g, 0, "Forest");
        act(&mut g, Action::PlayLand(f));
        run(&mut g, pick(vec![Target::Object(bears)]));
        let want = if forests == 5 { 5 } else { 2 };
        assert_eq!(g.power(bears), want, "{forests} other Forests");
        assert!(!g.types_of(c).creature);
    }
}

#[test]
fn every_lane_w5_d_card_is_supported() {
    // Parked, one line per card:
    // Bontu's Last Reckoning: [needs:other] "lands you control don't untap during your next untap step" — no such effect for all of a player's lands
    // Hero in Training: [needs:branch] "if you control another Hero" checked as it resolves (earlier park stands)
    // Ruthless Knave: [needs:choice] "Sacrifice three Treasures" — sacrifice_subtype_count picks the other two for the player
    // Edgar, Ancient Bloodlord: [needs:cost] "Sacrifice another creature or planeswalker" cost
    // Supper for Spiders: [needs:other] mass reanimation as Food artifacts of creature cards put there from the battlefield this turn
    // Gemstone Mine: [needs:counters] "if there are no mining counters on this land, sacrifice it" after its mana ability removes the last
    // Owlbear Cub: [needs:other] attacks-a-player-with-eight-lands trigger, then a creature from the top eight onto the battlefield tapped and attacking that player
    // Tyvar Kell: [needs:other] Elves you control have "{T}: Add {B}." (no subtype black-mana grant); also the Elf-spell haste-and-draw emblem
    // Gollum, Riddle Master: [needs:choice] odd or even choice, and modes that haven't been chosen
    // Glamdring: [needs:count][needs:zone-cast] +1/+0 per instant and sorcery card in your graveyard; free cast from hand with mana value up to the damage
    // Sphinx of the Final Word: [needs:other] "Instant and sorcery spells you control can't be countered"
    // Sphinx's Approach: [needs:other] exile this spell and four named cards from your graveyard, then a Sphinx creature onto the battlefield
    // Waterlogged Teachings // Inundated Archive: [needs:other] search for an instant card or a card with flash — no such SearchFor
    // Nest of Scarabs: [needs:counters][needs:count] trigger on -1/-1 counters you put on a creature, that many 1/1 black Insect tokens
    // Mosswood Dreadknight // Dread Whispers: [needs:zone-cast] cast it from the graveyard as an Adventure until the end of your next turn
    // Reed Richards, Smartest Man: [needs:other] draw replacement — the first draw each turn outside the draw step's first becomes four
    // Clay-Fired Bricks // Cosmium Kiln: [needs:cost] craft with artifact (exile another artifact you control or an artifact card from your graveyard)
    // Painter's Servant: [needs:other] chosen colour added to every card in every zone, spells and permanents
    // Zameck Guildmage: [needs:other][needs:counters] "This turn, each creature you control enters with an additional +1/+1 counter on it"
    // The Mindskinner: [needs:other] prevent damage your sources would deal to opponents and mill that many instead
    // Tasha, the Witch Queen: [needs:other] cast-a-spell-you-don't-own trigger, page counters on exiled cards, free cast from among them (and a 3/3 black Demon token)
    // Hindering Light: [needs:other] counter a spell that targets you or a permanent you control (the filter covers creatures only)
    // Armadillo Cloak: [needs:other] "Whenever enchanted creature deals damage, you gain that much life" — DealsDamageAmount is for the source only
    // Braids, Cabal Minion: [needs:other] each player's upkeep, that player sacrifices an artifact, creature, or land of their choice (no such sacrifice filter)
    // Noosegraf Mob: [needs:branch][needs:counters] "remove a +1/+1 counter from this creature. If you do, create a 2/2 black Zombie" on any player's spell
    // Ancient Bronze Dragon: [needs:random] roll a d20, then X +1/+1 counters on each of up to two targets
    // Mystical Teachings: [needs:other] search for an instant card or a card with flash — no such SearchFor
    // Rootweaver Druid: [needs:multiplayer][needs:choice] each opponent may search for up to three basics, one onto the battlefield under your control
    // Éowyn, Fearless Knight: [needs:other] target creature with greater power than the source; protection from each of that creature's colours for your legendary creatures
    // Invasion of Tarkir // Defiant Thundermaw: [needs:count] reveal any number of Dragon cards from hand, X plus 2 damage to any other target
    // Sothera, the Supervoid: [needs:multiplayer][needs:choice] each opponent chooses and exiles a creature; return with two extra counters when sacrificed
    // Sengir Autocrat: [needs:token=0/1 B Serf creature] the Serf token; "exile all Serf tokens" exists (ExileOtherTokensWithSubtype)
    // Ultima, Origin of Oblivion: [needs:counters][needs:other] blight counter making a land lose its types and abilities; extra {C} from lands tapped for {C}
    // Doomsday Excruciator: [needs:other] each player exiles all but the bottom six cards of their library face down, if it was cast
    // Iron Man, Bleeding Edge: [needs:copy] copy an artifact spell except not legendary, once each turn
    // Sorin, Vengeful Bloodlord: [needs:other] lifelink for planeswalkers you control during your turn; −X reanimation that becomes a Vampire
    // Ovika, Enigma Goliath: [needs:token=1/1 R Phyrexian Goblin][needs:count] X tokens with haste until end of turn; ward with mana and life
    // Doomsday: [needs:choice] search library and graveyard for five, exile the rest, order them on top; lose half your life rounded up
    // Verdant Kraken: [needs:multiplayer][needs:token=3/3 G Forest Tentacle land creature with "{T}: Add {G}."] earlier park stands
    // Prism Ring: [needs:other] "Whenever you cast a spell of the chosen color" — no chosen-colour cast trigger
    // Tyvar the Bellicose: [needs:other] Elves-attack batch deathtouch grant; granted mana-ability-resolves counters trigger
    // Serpent of Yawning Depths: [needs:other] sea creatures can't be blocked except by sea creatures (subtype-restricted blocking)
    // Asgardian Inspiration: [needs:zone-cast][needs:branch] graveyard trigger on noncombat damage to an opponent, pay {2} to return it to hand
    // Birthing Ritual: [needs:branch][needs:count] may sacrifice; a creature with mana value up to 1 plus the sacrificed one's from the top seven
    // Sorin of House Markov // Sorin, Ravenous Neonate: [needs:branch][needs:count] −1 damage equal to life gained this turn; −6 lifelink counter only with another white permanent
    // Ashling's Command: [needs:other] 2 damage to each creature target player controls (earlier park stands)
    // Bayek of Siwa: [needs:other] disguise, and double strike for other historic creatures during your turn
    // Flubs, the Fool: [needs:branch] draw if your hand is empty, otherwise discard, on playing a land or casting a spell
    // Sage of Hours: [needs:count] remove all +1/+1 counters, an extra turn for each five removed
    // Reality Spasm: [needs:count] X target permanents
    // The Jolly Balloon Man: [needs:copy] token copy that's a 1/1 red Balloon with flying and haste, sacrificed at the next end step
    // Aettir and Priwen: [needs:count] equipped base power and toughness equal to your life total (earlier park stands)
    // Danitha, New Benalia's Light: [needs:zone-cast] once during each of your turns, cast an Aura or Equipment spell from your graveyard
    // Vicious Rivalry: [needs:other] artifacts and creatures with mana value X or less, X life paid as the additional cost (earlier park stands)
    // First Day of Class: [needs:other] learn (Lesson cards from outside the game, or rummage)
    // Shortcut to Mushrooms: [needs:branch] "if a permanent you controlled left the battlefield this turn" as an end-step condition; the Ring tempts you
    // Mirrodin Besieged: [needs:choice] Mirran or Phyrexian as it enters; fifteen artifact cards in graveyard makes target opponent lose
    // Moonshadow: [needs:counters] permanent cards to your graveyard from anywhere remove a -1/-1 counter (earlier park stands)
    // Acolyte of Bahamut: [needs:cost] commander creatures you own grant "the first Dragon spell you cast each turn costs {2} less"
    // Riveteers Ascendancy: [needs:other] return a creature card with lesser mana value than the sacrificed creature, once each turn
    // Rockslide Sorcerer: [needs:other] cast trigger for instant, sorcery, or Wizard spells
    // Quicksilver Elemental: [needs:other] gains all activated abilities of target creature; blue mana spent as any colour for its abilities
    // Mm'menon, the Right Hand: [needs:zone-cast] earlier park stands
    // Tezzeret, Master of the Bridge: [needs:cost] creature and planeswalker spells you cast have affinity for artifacts
    // Saprazzan Skerry: [needs:counters] sacrifice when the last depletion counter is removed by its mana ability ({U}{U})
    // Quillspike: [needs:counters][needs:cost] "Remove a -1/-1 counter from a creature you control" cost
    // Abhorrent Oculus: [needs:cost][needs:other] exile six cards from your graveyard as an additional cost; manifest dread at each opponent's upkeep
    // Slash the Ranks: [needs:other] destroy all creatures and planeswalkers except commanders
    for name in bolt_cards::scripts::W5_D_SCRIPTED {
        supported(name);
    }
}
