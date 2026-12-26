//! Push 5 core, lane zone1: once-each-turn casts, free from hand by mana value, casts as an ability
//! resolves, exiled cards to play, "can't be blocked by power N or greater" (bolt-core
//! game/w5c_zone1.rs), each on a made-up card that opts in. The real cards are in tests/w5_zone1.rs.
//! Helpers copied from tests/w5_core_post1.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, CardDef, CommanderOptions, Effect, Game, Keywords, ObjId, Pending, Step, Target,
    Trigger, W3cECards, W5cZ1If, W5cZ1Mv, W5cZ1Once, W5cZ1Pool, W5cZ1Then, W5cZ1Zone, W5cZone1Effect, When,
    Who, Zone,
};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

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

fn put_def(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

fn made_up(g: &mut Game, d: CardDef) -> usize {
    let mut all = g.defs.to_vec();
    all.push(d);
    g.defs = std::sync::Arc::new(all);
    g.defs.len() - 1
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

/// Resolves everything on the stack (stopping at a cast window), answering with `f`.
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
            Pending::FreeCast(_) => return,
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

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

/// A {0} artifact with a once-each-turn permission.
fn permission(g: &mut Game, once: W5cZ1Once) -> usize {
    let mut d = CardDef::spell("Test Permission", "{0}", false, Ability::new(vec![], vec![]));
    d.spell = None;
    d.types.sorcery = false;
    d.types.artifact = true;
    d.lp_pb.w5c_zone1.once = Some(once);
    made_up(g, d)
}

/// A {0} sorcery that does `e`.
fn sorcery(g: &mut Game, e: W5cZone1Effect) -> usize {
    made_up(
        g,
        CardDef::spell(
            "Test Sorcery",
            "{0}",
            false,
            Ability::new(vec![], vec![Effect::LaneW5cZone1(e)]),
        ),
    )
}

fn cast_now(
    pool: W5cZ1Pool,
    cards: W3cECards,
    mv: W5cZ1Mv,
    exile_after: bool,
    then: W5cZ1Then,
) -> W5cZone1Effect {
    W5cZone1Effect::CastNow {
        pool,
        cards,
        mv,
        free: true,
        exile_after,
        then,
    }
}

#[test]
fn the_gate_stays_off_without_lane_cards() {
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Grizzly Bears");
    assert!(!g.w5cz1.on);
    let once = W5cZ1Once {
        zone: W5cZ1Zone::Hand,
        cards: W3cECards::InstantOrSorcery,
        free: true,
        finality: false,
    };
    let x = permission(&mut g, once);
    put_def(&mut g, 0, x);
    assert!(g.w5cz1.on);
}

#[test]
fn the_gate_on_without_lane_permanents_changes_no_action() {
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Grizzly Bears");
    hand(&mut g, 0, "Lightning Bolt");
    hand(&mut g, 0, "Exsanguinate");
    hand(&mut g, 0, "Divination");
    g.add_card(0, cid("Lightning Bolt"), Zone::Graveyard);
    top(&mut g, 0, "Sol Ring");
    assert!(!g.w5cz1.on);
    let off = g.legal_actions();
    g.w5cz1.on = true;
    assert_eq!(g.legal_actions(), off);
}

#[test]
fn a_free_hand_permission_offers_x_zero_only() {
    let mut g = game_with(2, 2);
    let once = W5cZ1Once {
        zone: W5cZ1Zone::Hand,
        cards: W3cECards::InstantOrSorcery,
        free: true,
        finality: false,
    };
    let def = permission(&mut g, once);
    let x = put_def(&mut g, 0, def);
    let fb = hand(&mut g, 0, "Exsanguinate");
    assert!(legal(&g, Action::CastX(fb, 1)), "paid normally, X 1");
    assert!(legal(&g, Action::CastWith(fb, x)));
    act(&mut g, Action::CastWith(fb, x));
    assert!(matches!(g.pending, Pending::FreeCast(0)));
    assert!(
        !legal(&g, Action::CastX(fb, 1)) && !legal(&g, Action::CastX(fb, 2)),
        "free: X is 0"
    );
    assert!(legal(&g, Action::CastX(fb, 0)));
}

#[test]
fn free_from_hand_by_creature_count_isnt_free_with_x_above_zero() {
    let mut g = game_with(2, 0);
    let mut d = CardDef::spell("Test Presence", "{0}", false, Ability::new(vec![], vec![]));
    d.spell = None;
    d.types.sorcery = false;
    d.types.enchantment = true;
    d.lp_pb.w5c_zone1.free_from_hand_mv_at_most_creatures = true;
    let def = made_up(&mut g, d);
    put_def(&mut g, 0, def);
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Llanowar Elves");
    put(&mut g, 0, "Swamp");
    let ex = hand(&mut g, 0, "Exsanguinate");
    assert!(legal(&g, Action::CastX(ex, 0)), "X 0: mana value 2, free");
    assert!(
        !legal(&g, Action::CastX(ex, 1)),
        "X 1 is paid: {{1}}{{B}}{{B}} with one land"
    );
}

#[test]
fn a_free_cast_now_window_offers_x_zero_only() {
    let mut g = game_with(2, 3);
    let s = sorcery(
        &mut g,
        cast_now(
            W5cZ1Pool::Hand,
            W3cECards::Any,
            W5cZ1Mv::Any,
            false,
            W5cZ1Then::Nothing,
        ),
    );
    let fb = hand(&mut g, 0, "Exsanguinate");
    let c = g.add_card(0, s, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert!(matches!(g.pending, Pending::FreeCast(0)));
    assert!(!legal(&g, Action::CastX(fb, 1)));
    assert!(legal(&g, Action::CastX(fb, 0)));
}

#[test]
fn a_hand_permission_casts_free_at_the_cards_own_timing_once_each_turn() {
    let mut g = game_with(2, 0);
    let once = W5cZ1Once {
        zone: W5cZ1Zone::Hand,
        cards: W3cECards::InstantOrSorcery,
        free: true,
        finality: false,
    };
    let def = permission(&mut g, once);
    let x = put_def(&mut g, 0, def);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let div = hand(&mut g, 0, "Divination");
    // With a spell on the stack, the sorcery can't be cast; the instant can.
    let b2 = hand(&mut g, 0, "Lightning Bolt");
    put(&mut g, 0, "Mountain");
    act(&mut g, Action::Cast(b2));
    act(&mut g, Action::Target(Target::Player(1)));
    assert!(matches!(g.pending, Pending::Priority(0)));
    assert!(legal(&g, Action::CastWith(bolt, x)));
    assert!(!legal(&g, Action::CastWith(div, x)), "sorcery timing");
    act(&mut g, Action::CastWith(bolt, x));
    assert!(matches!(g.pending, Pending::FreeCast(0)));
    assert!(!legal(&g, Action::PassPriority), "the cast chosen is made");
    act(&mut g, Action::Cast(bolt));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(g.players[1].life, 34);
    assert!(!legal(&g, Action::CastWith(div, x)), "used this turn");
}

#[test]
fn a_graveyard_permission_pays_and_gives_finality() {
    let mut g = game_with(2, 1);
    let once = W5cZ1Once {
        zone: W5cZ1Zone::Graveyard,
        cards: W3cECards::ArtifactCreature,
        free: false,
        finality: true,
    };
    let def = permission(&mut g, once);
    let x = put_def(&mut g, 0, def);
    let myr = g.add_card(0, cid("Myr Retriever"), Zone::Graveyard);
    act(&mut g, Action::CastWith(myr, x));
    act(&mut g, Action::Cast(myr));
    run(&mut g, first);
    assert_eq!(zone(&g, myr), Zone::Battlefield);
    assert!(g.objects[myr.0 as usize].finality);
    let untapped = g
        .permanents(0)
        .filter(|&l| g.types_of(l).land && !g.objects[l.0 as usize].tapped)
        .count();
    assert_eq!(untapped, 3, "its {{2}} was paid");
}

#[test]
fn a_top_permission_casts_only_that_kind() {
    let mut g = game_with(2, 1);
    let once = W5cZ1Once {
        zone: W5cZ1Zone::Top,
        cards: W3cECards::Artifact,
        free: false,
        finality: false,
    };
    let def = permission(&mut g, once);
    let x = put_def(&mut g, 0, def);
    let bears = top(&mut g, 0, "Grizzly Bears");
    assert!(!legal(&g, Action::CastWith(bears, x)));
    let ring = top(&mut g, 0, "Sol Ring");
    assert!(legal(&g, Action::CastWith(ring, x)));
    act(&mut g, Action::CastWith(ring, x));
    act(&mut g, Action::Cast(ring));
    run(&mut g, first);
    assert_eq!(zone(&g, ring), Zone::Battlefield);
    assert_eq!(zone(&g, bears), Zone::Library);
}

#[test]
fn free_from_hand_by_creature_count() {
    let mut g = game_with(2, 0);
    let mut d = CardDef::spell("Test Presence", "{0}", false, Ability::new(vec![], vec![]));
    d.spell = None;
    d.types.sorcery = false;
    d.types.enchantment = true;
    d.lp_pb.w5c_zone1.free_from_hand_mv_at_most_creatures = true;
    let def = made_up(&mut g, d);
    put_def(&mut g, 0, def);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    assert!(!legal(&g, Action::Cast(bolt)), "no creatures");
    put(&mut g, 0, "Grizzly Bears");
    assert!(legal(&g, Action::Cast(bolt)));
}

#[test]
fn cast_now_from_the_top_n_bottoms_the_rest() {
    let mut g = game_with(2, 0);
    let s = sorcery(
        &mut g,
        cast_now(
            W5cZ1Pool::TopOfLibrary(3),
            W3cECards::InstantOrSorcery,
            W5cZ1Mv::AtMost(1),
            false,
            W5cZ1Then::Nothing,
        ),
    );
    let deep = top(&mut g, 0, "Island");
    let div = top(&mut g, 0, "Divination");
    let bolt = top(&mut g, 0, "Lightning Bolt");
    let opt = top(&mut g, 0, "Opt");
    let c = g.add_card(0, s, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert!(matches!(g.pending, Pending::FreeCast(0)));
    assert!(legal(&g, Action::Cast(bolt)) && legal(&g, Action::Cast(opt)));
    assert!(!legal(&g, Action::Cast(div)), "mana value 3");
    act(&mut g, Action::PassPriority);
    let lib = &g.players[0].library;
    assert_eq!(*lib.last().unwrap(), deep, "all three went to the bottom");
    for x in [div, bolt, opt] {
        assert!(lib[..3].contains(&x));
    }
}

#[test]
fn cast_now_from_the_graveyard_exiles_the_spell() {
    let mut g = game_with(2, 0);
    let s = sorcery(
        &mut g,
        cast_now(
            W5cZ1Pool::YourGraveyard,
            W3cECards::InstantOrSorcery,
            W5cZ1Mv::Any,
            true,
            W5cZ1Then::Nothing,
        ),
    );
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Graveyard);
    let c = g.add_card(0, s, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    act(&mut g, Action::Cast(bolt));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(g.players[1].life, 37);
    assert_eq!(zone(&g, bolt), Zone::Exile);
}

#[test]
fn cast_now_odd_top_card_or_draw() {
    let mut g = game_with(2, 0);
    let s = sorcery(
        &mut g,
        cast_now(
            W5cZ1Pool::TopCard,
            W3cECards::Any,
            W5cZ1Mv::Odd,
            false,
            W5cZ1Then::DrawIfNotCast,
        ),
    );
    let div = top(&mut g, 0, "Divination");
    let c = g.add_card(0, s, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert!(legal(&g, Action::Cast(div)), "mana value 3 is odd");
    let n = g.players[0].hand.len();
    act(&mut g, Action::Cast(div));
    run(&mut g, first);
    assert_eq!(g.players[0].hand.len(), n + 2, "Divination's two, no extra draw");
}

#[test]
fn cast_now_from_hand_by_attackers() {
    let mut g = game_with(2, 0);
    let s = sorcery(
        &mut g,
        cast_now(
            W5cZ1Pool::Hand,
            W3cECards::Any,
            W5cZ1Mv::AtMostAttackers,
            false,
            W5cZ1Then::Nothing,
        ),
    );
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let c = g.add_card(0, s, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert!(
        !matches!(g.pending, Pending::FreeCast(_)),
        "no attackers: nothing"
    );
    assert_eq!(zone(&g, bolt), Zone::Hand);
}

#[test]
fn daxos_exile_gains_life_and_permits_a_cast_only() {
    let mut g = game_with(2, 0);
    let s = sorcery(&mut g, W5cZone1Effect::ExileThatPlayersTopGainLifeCastAnyColor);
    let forest = top(&mut g, 1, "Forest");
    let c = g.add_card(0, s, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert_eq!(zone(&g, forest), Zone::Exile);
    assert_eq!(g.players[0].life, 40, "a land's mana value is 0");
    assert!(!legal(&g, Action::PlayLand(forest)), "cast, not play");
}

#[test]
fn exile_until_nonland_permits_that_card_this_turn() {
    let mut g = game_with(2, 1);
    let s = sorcery(&mut g, W5cZone1Effect::ExileTopUntilNonlandPlayThisTurn);
    let bolt = top(&mut g, 0, "Lightning Bolt");
    let a = top(&mut g, 0, "Plains");
    let b = top(&mut g, 0, "Island");
    let c = g.add_card(0, s, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert_eq!(
        (zone(&g, a), zone(&g, b), zone(&g, bolt)),
        (Zone::Exile, Zone::Exile, Zone::Exile)
    );
    assert!(legal(&g, Action::Cast(bolt)));
    assert!(!legal(&g, Action::PlayLand(a)), "only the nonland card");
}

#[test]
fn only_if_cast_from_hand_stops_the_rest() {
    let mut g = game_with(2, 0);
    let fx = vec![
        Effect::LaneW5cZone1(W5cZone1Effect::OnlyIf(W5cZ1If::CastFromHand)),
        Effect::Draw { who: Who::You, n: 1 },
    ];
    let def = made_up(
        &mut g,
        CardDef::spell("Test Hand", "{0}", false, Ability::new(vec![], fx)),
    );
    let c = g.add_card(0, def, Zone::Hand);
    let n = g.players[0].hand.len();
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert_eq!(g.players[0].hand.len(), n, "cast from hand: drew one");
    // From the top of the library (a permission), no draw.
    let once = W5cZ1Once {
        zone: W5cZ1Zone::Top,
        cards: W3cECards::Any,
        free: true,
        finality: false,
    };
    let p = permission(&mut g, once);
    let x = put_def(&mut g, 0, p);
    let c2 = g.add_card(0, def, Zone::Library);
    let n = g.players[0].hand.len();
    act(&mut g, Action::CastWith(c2, x));
    act(&mut g, Action::Cast(c2));
    run(&mut g, first);
    assert_eq!(g.players[0].hand.len(), n);
}

#[test]
fn cant_be_blocked_by_power_n_or_greater() {
    let mut g = game_with(2, 0);
    let mut d = CardDef::creature("Test Sneak", "{1}", 2, 2, Keywords::NONE);
    d.lp_pb.w5c_zone1.not_blocked_by_power_at_least = Some(3);
    let def = made_up(&mut g, d);
    let s = put_def(&mut g, 0, def);
    let big = put(&mut g, 1, "Colossal Dreadmaw");
    let small = put(&mut g, 1, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(s));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    assert!(!legal(
        &g,
        Action::Block {
            blocker: big,
            attacker: s
        }
    ));
    assert!(legal(
        &g,
        Action::Block {
            blocker: small,
            attacker: s
        }
    ));
}
