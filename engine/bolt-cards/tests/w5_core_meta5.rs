//! Push 5 core, lane meta5: counts, branches, intervening "if", look at the top X, Nth
//! resolution, a target's mana value against a count and Ensnaring Bridge (bolt-core
//! game/w5c_meta5.rs), each tested on a made-up card that opts in. The real cards are in
//! tests/w5_meta5.rs. Helpers copied from tests/w5_core_std1.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::card::ExtraCost;
use bolt_core::effect::{Condition, Filter, LookRest, LookTo, Pick};
use bolt_core::game::w3c_a::{W3cACount as N, W3cADo, W3cAEffect, W3cAWhat, W3cAWho as W};
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ManaCost, ObjId, Pending,
    Step, Target, Trigger, W5cMeta5Cond as Cond, W5cMeta5Count as K, W5cMeta5Effect, W5cMeta5If,
    W5cMeta5Target, When, Who, Zone,
};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with `k` of each basic land and an empty hand.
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
    for p in 0..n {
        for c in g.players[p].hand.clone() {
            g.move_card(c, Zone::Library);
        }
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

fn prefer(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn leak<T>(v: T) -> &'static T {
    Box::leak(Box::new(v))
}

fn effects(v: Vec<Effect>) -> &'static [Effect] {
    Box::leak(v.into_boxed_slice())
}

fn m5(k: K) -> N {
    N::W5cMeta5(k)
}

fn gain(count: N) -> Effect {
    W3cAEffect::Run(count, W3cADo::GainLife(W::You)).effect()
}

fn gain_n(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

fn if_(cond: Cond, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW5cMeta5(W5cMeta5Effect::If {
        cond: leak(cond),
        then: effects(then),
        otherwise: effects(otherwise),
    })
}

fn sorcery(name: &str, targets: Vec<Filter>, effects: Vec<Effect>) -> CardDef {
    CardDef::spell(name, "{1}", false, Ability::new(targets, effects))
}

/// A made-up sorcery that tracks the lane's history (`W5cMeta5Ext::tracks`).
fn tracking(name: &str, targets: Vec<Filter>, effects: Vec<Effect>) -> CardDef {
    let mut d = sorcery(name, targets, effects);
    d.lp_pb.w5c_meta5.tracks = true;
    d
}

fn life(g: &Game, p: usize) -> i32 {
    g.players[p].life
}

/// Casts made-up `def` from player 0's hand and resolves it with `f`; player 0's life gained.
fn cast_def(g: &mut Game, def: usize, f: impl FnMut(&Game) -> Action) -> i32 {
    let c = g.add_card(0, def, Zone::Hand);
    let before = life(g, 0);
    act(g, Action::Cast(c));
    run(g, f);
    life(g, 0) - before
}

fn obj(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

// ---- counts ----

#[test]
fn domain_power_of_two_and_per_every() {
    let mut g = game_with(2, 0);
    for l in ["Plains", "Island", "Island", "Forest"] {
        put(&mut g, 0, l);
    }
    let d = made_up(
        &mut g,
        sorcery("Domain Test", vec![], vec![gain(m5(K::Domain(W::You)))]),
    );
    assert_eq!(cast_def(&mut g, d, first), 3);
    let lands = N::Permanents(W::You, W3cAWhat::LAND);
    let d = made_up(
        &mut g,
        sorcery("Two Test", vec![], vec![gain(m5(K::PowerOfTwo(leak(lands))))]),
    );
    assert_eq!(cast_def(&mut g, d, first), 16, "2^4");
    let d = made_up(
        &mut g,
        sorcery("Every Test", vec![], vec![gain(m5(K::PerEvery(3, leak(lands))))]),
    );
    assert_eq!(cast_def(&mut g, d, first), 1, "four lands: one for every three");
}

#[test]
fn history_counts_need_a_tracking_card() {
    // No card with `tracks`: nothing is kept, so the count is 0.
    let mut g = game_with(2, 1);
    let stone = put(&mut g, 0, "Mind Stone");
    act(&mut g, Action::Activate(stone, 0));
    run(&mut g, first);
    let plain = sorcery("Untracked", vec![], vec![gain(m5(K::Sacrificed(W::You)))]);
    let d = made_up(&mut g, plain);
    assert_eq!(cast_def(&mut g, d, first), 0);
}

#[test]
fn sacrificed_creatures_left_and_milled_this_turn() {
    let mut g = game_with(2, 2);
    let counts = vec![Effect::Mill { who: Who::You, n: 3 }, gain(m5(K::Milled(W::You)))];
    let mill = made_up(&mut g, tracking("Mill Test", vec![], counts));
    let sac = made_up(
        &mut g,
        tracking("Sac Test", vec![], vec![gain(m5(K::Sacrificed(W::You)))]),
    );
    let left = made_up(
        &mut g,
        tracking("Left Test", vec![], vec![gain(m5(K::CreaturesLeft(W::You)))]),
    );
    let bounce = made_up(
        &mut g,
        tracking("Bounce Test", vec![Filter::CREATURE], vec![Effect::Bounce(0)]),
    );
    // The history is kept from the moment a tracking card is in the game.
    g.add_card(1, sac, Zone::Library);
    for _ in 0..2 {
        let stone = put(&mut g, 0, "Mind Stone");
        act(&mut g, Action::Activate(stone, 0));
        run(&mut g, first);
    }
    assert_eq!(cast_def(&mut g, sac, first), 2);
    assert_eq!(cast_def(&mut g, mill, first), 3);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    cast_def(&mut g, bounce, prefer(vec![obj(bear)]));
    cast_def(&mut g, bounce, prefer(vec![obj(theirs)]));
    assert_eq!(
        cast_def(&mut g, left, first),
        1,
        "only the creature that left under your control"
    );
}

#[test]
fn opponents_who_lost_life_four_seats() {
    let mut g = game_with(4, 1);
    let hit = |p: usize| Effect::LoseLife {
        who: Who::TargetPlayer(0),
        n: p as i32,
    };
    let ping = made_up(&mut g, sorcery("Ping Test", vec![Filter::PLAYER], vec![hit(1)]));
    let count = made_up(
        &mut g,
        sorcery("Lost Test", vec![], vec![gain(m5(K::LostLife(W::Opponents)))]),
    );
    for p in [2, 3] {
        cast_def(&mut g, ping, prefer(vec![Action::Target(Target::Player(p))]));
    }
    assert_eq!(cast_def(&mut g, count, first), 2);
}

#[test]
fn discarded_this_way_by_kind() {
    let mut g = game_with(2, 1);
    let both = vec![
        Effect::Discard { who: Who::You, n: 2 },
        gain(m5(K::DiscardedThisWay {
            who: W::You,
            nonland: false,
        })),
        gain(m5(K::DiscardedThisWay {
            who: W::You,
            nonland: true,
        })),
    ];
    let d = made_up(&mut g, tracking("Discard Test", vec![], both));
    g.add_card(0, cid("Forest"), Zone::Hand);
    g.add_card(0, cid("Opt"), Zone::Hand);
    assert_eq!(
        cast_def(&mut g, d, first),
        3,
        "two discarded, one of them nonland"
    );
    // A later resolution doesn't see them.
    let later = made_up(
        &mut g,
        tracking(
            "Later Test",
            vec![],
            vec![gain(m5(K::DiscardedThisWay {
                who: W::You,
                nonland: false,
            }))],
        ),
    );
    assert_eq!(cast_def(&mut g, later, first), 0);
}

// ---- branches ----

#[test]
fn bargained_branch() {
    for bargain in [false, true] {
        let mut g = game_with(2, 1);
        let mut d = sorcery(
            "Bargain Test",
            vec![],
            vec![if_(Cond::Bargained, vec![gain_n(5)], vec![gain_n(1)])],
        );
        d.extra_cost = Some(ExtraCost::LpPaBargain);
        let d = made_up(&mut g, d);
        let ring = put(&mut g, 0, "Sol Ring");
        let c = g.add_card(0, d, Zone::Hand);
        act(
            &mut g,
            if bargain {
                Action::CastWith(c, ring)
            } else {
                Action::Cast(c)
            },
        );
        run(&mut g, first);
        assert_eq!(life(&g, 0), if bargain { 45 } else { 41 });
    }
}

#[test]
fn delirium_count_and_all_branches() {
    let mut g = game_with(2, 1);
    let hand = N::Hand(W::You);
    let both = Cond::All(Box::leak(Box::new([
        Cond::Delirium,
        Cond::CountAtLeast(leak(hand), 1),
    ])));
    let d = made_up(
        &mut g,
        sorcery(
            "All Test",
            vec![],
            vec![if_(both, vec![gain_n(3)], vec![gain_n(1)])],
        ),
    );
    assert_eq!(cast_def(&mut g, d, first), 1);
    for n in ["Forest", "Grizzly Bears", "Sol Ring", "Opt"] {
        g.add_card(0, cid(n), Zone::Graveyard);
    }
    assert_eq!(cast_def(&mut g, d, first), 1, "delirium, but no card in hand");
    g.add_card(0, cid("Opt"), Zone::Hand);
    assert_eq!(cast_def(&mut g, d, first), 3);
}

#[test]
fn slot_branches() {
    let mut g = game_with(2, 2);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let flyer = put(&mut g, 1, "Serra Angel");
    let yours = made_up(
        &mut g,
        sorcery(
            "Yours Test",
            vec![Filter::CREATURE],
            vec![if_(Cond::YouControlSlot(0), vec![gain_n(2)], vec![])],
        ),
    );
    assert_eq!(cast_def(&mut g, yours, prefer(vec![obj(mine)])), 2);
    assert_eq!(cast_def(&mut g, yours, prefer(vec![obj(flyer)])), 0);
    let fly = Cond::SlotHasKeywords(0, Keywords::FLYING);
    let flying = made_up(
        &mut g,
        sorcery(
            "Fly Test",
            vec![Filter::CREATURE],
            vec![if_(fly, vec![gain_n(2)], vec![])],
        ),
    );
    assert_eq!(cast_def(&mut g, flying, prefer(vec![obj(flyer)])), 2);
    assert_eq!(cast_def(&mut g, flying, prefer(vec![obj(mine)])), 0);
    let lands = N::Permanents(W::You, W3cAWhat::LAND);
    let small = Cond::SlotManaValueAtMost(0, leak(lands));
    let mv = made_up(
        &mut g,
        sorcery(
            "Mv Test",
            vec![Filter::CREATURE],
            vec![if_(small, vec![gain_n(2)], vec![])],
        ),
    );
    assert_eq!(
        cast_def(&mut g, mv, prefer(vec![obj(flyer)])),
        2,
        "mana value 5, ten lands"
    );
}

// ---- intervening "if" ----

#[test]
fn intervening_if_count_at_least() {
    for cards in [1, 2] {
        let mut g = game_with(2, 1);
        let mut d = CardDef::creature("If Test", "{1}", 1, 1, Keywords::NONE);
        let mut a = Ability::new(vec![], vec![gain_n(5)]);
        a.condition = Some(Condition::W5cMeta5(W5cMeta5If::CountAtLeast(&N::Hand(W::You), 2)));
        d.triggers.push(Trigger {
            when: When::Enters,
            ability: a,
        });
        let d = made_up(&mut g, d);
        for _ in 0..cards {
            g.add_card(0, cid("Opt"), Zone::Hand);
        }
        assert_eq!(cast_def(&mut g, d, first), if cards == 2 { 5 } else { 0 });
    }
}

// ---- look at the top X, Nth ----

#[test]
fn look_at_top_count_take_one_random_bottom() {
    let mut g = game_with(2, 1);
    let cards: Vec<ObjId> = ["Forest", "Swamp", "Opt"]
        .iter()
        .map(|n| g.add_card(0, cid(n), Zone::Library))
        .collect();
    let look = Effect::LaneW5cMeta5(W5cMeta5Effect::LookAtTop {
        count: &N::Fixed(2),
        pick: Pick::Any,
        to: LookTo::Hand,
        rest: LookRest::W5cMeta5BottomRandomTakeOne,
    });
    let d = made_up(&mut g, sorcery("Look Test", vec![], vec![look]));
    let c = g.add_card(0, d, Zone::Hand);
    act(&mut g, Action::Cast(c));
    while !matches!(g.decision, Some(Decision::LookPick { .. })) {
        act(&mut g, Action::PassPriority);
    }
    let l = g.legal_actions();
    assert!(l.contains(&Action::Pick(cards[2])) && l.contains(&Action::Pick(cards[1])));
    assert_eq!(l.len(), 2, "two cards, one must be taken: {l:?}");
    act(&mut g, Action::Pick(cards[2]));
    run(&mut g, first);
    assert_eq!(g.objects[cards[2].0 as usize].zone, Zone::Hand);
    assert_eq!(g.players[0].library[0], cards[1]);
    assert_eq!(*g.players[0].library.last().unwrap(), cards[0]);
}

#[test]
fn nth_resolution_this_turn() {
    let mut g = game_with(2, 1);
    let mut d = CardDef::creature("Nth Test", "{1}", 1, 1, Keywords::NONE);
    let branches: &'static [&'static [Effect]] =
        Box::leak(Box::new([effects(vec![gain_n(1)]), effects(vec![gain_n(2)])]));
    d.activated.push(bolt_core::Activated {
        mana: ManaCost::default(),
        ability: Ability::new(vec![], vec![Effect::LaneW5cMeta5(W5cMeta5Effect::Nth(branches))]),
        ..Default::default()
    });
    let d = made_up(&mut g, d);
    let x = put_def(&mut g, 0, d);
    let mut gained = Vec::new();
    for _ in 0..3 {
        let before = life(&g, 0);
        act(&mut g, Action::Activate(x, 0));
        run(&mut g, first);
        gained.push(life(&g, 0) - before);
    }
    assert_eq!(gained, vec![1, 2, 0]);
}

// ---- target restriction ----

#[test]
fn target_mana_value_at_most_a_count() {
    let mut g = game_with(2, 1);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let memnite = put(&mut g, 1, "Memnite");
    let hand = N::Hand(W::You);
    let f = Filter {
        w5c_meta5: W5cMeta5Target::MvAtMost(leak(hand)),
        ..Filter::CREATURE
    };
    let d = made_up(&mut g, sorcery("Target Test", vec![f], vec![Effect::Destroy(0)]));
    g.add_card(0, cid("Opt"), Zone::Hand);
    let c = g.add_card(0, d, Zone::Hand);
    act(&mut g, Action::Cast(c));
    let l = g.legal_actions();
    assert!(l.contains(&obj(memnite)));
    assert!(!l.contains(&obj(bear)), "mana value 2, one card in hand");
    act(&mut g, obj(memnite));
    run(&mut g, first);
    assert_eq!(g.objects[memnite.0 as usize].zone, Zone::Graveyard);
}

// ---- Ensnaring Bridge ----

#[test]
fn bridge_ext_on_a_made_up_artifact() {
    let mut g = game_with(2, 0);
    let mut d = CardDef::creature("Bridge Test", "{1}", 0, 1, Keywords::NONE);
    d.lp_pb.w5c_meta5.bridge = true;
    let d = made_up(&mut g, d);
    put_def(&mut g, 1, d);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let memnite = put(&mut g, 0, "Memnite");
    g.add_card(1, cid("Opt"), Zone::Hand);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    let l = g.legal_actions();
    assert!(l.contains(&Action::Attack(memnite)));
    assert!(!l.contains(&Action::Attack(bear)));
}
