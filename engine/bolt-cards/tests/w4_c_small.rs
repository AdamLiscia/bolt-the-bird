//! Cards push 4, core lane small: several small mechanics (bolt-core game/w4c_small.rs). Scripts in
//! src/scripts/w4_c_small.rs. Helpers copied from tests/w3_c_h.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::W4cSmallAsk as Ask;
use bolt_core::{
    Ability, Action, CardDef, CommanderOptions, Decision, Effect, Event, Filter, Game, Keywords, LpPbWhy,
    ManaCost, ObjId, Pending, SecretChoice, Step, Target, Trigger, W3cHEffect, W3cHFrom, W3cHKinds,
    W4cSmallEffect, When, Zone,
};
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
    // Empty hands: no discards in cleanup steps, and hand sizes count what a test did.
    for p in 0..n {
        for c in std::mem::take(&mut g.players[p].hand) {
            g.objects[c.0 as usize].zone = Zone::Library;
            g.players[p].library.insert(0, c);
        }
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

/// Seat `q`'s turn `turn`, at its first main phase with priority, answering with `f`. Played through,
/// not `start_turn`, which skips the cleanup step's "until end of turn".
fn turn_with(g: &mut Game, turn: u32, q: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !((g.turn, g.active, g.step) == (turn, q, Step::Main1)
        && g.items.is_empty()
        && g.pending == Pending::Priority(q))
    {
        guard += 1;
        assert!(guard < 5000, "stuck at {:?}", g.pending);
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn turn_of(g: &mut Game, turn: u32, q: usize) {
    turn_with(g, turn, q, first);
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

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn o(g: &Game, id: ObjId) -> &bolt_core::game::Object {
    g.obj(id)
}

fn plus(g: &mut Game, id: ObjId, n: i32) {
    g.objects[id.0 as usize].counters += n;
}

/// Passes to `step` of the active player's turn, answering everything with `f`; no attacks or blocks.
fn drive(g: &mut Game, step: Step, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != step || !matches!(g.pending, Pending::Priority(_)) || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 1000, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Declares the attacks (creature, seat) and resolves what triggers, answering with `f`.
fn attack(g: &mut Game, who: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    for &(c, q) in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

/// `attack`, then the rest of combat with no blocks, to the second main phase.
fn combat(g: &mut Game, who: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    attack(g, who, &mut f);
    drive(g, Step::Main2, f);
}

/// Seat 0's basic lands untap, so that each spell a test casts can be paid for.
fn untap_basics(g: &mut Game) {
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for id in named(g, 0, land) {
            g.objects[id.0 as usize].tapped = false;
        }
    }
}

/// Seat 0 casts `spell` at `t` and everything resolves, answering with `f`.
fn zap(g: &mut Game, spell: &str, t: ObjId, mut f: impl FnMut(&Game) -> Action) {
    untap_basics(g);
    let s = hand(g, 0, spell);
    act(g, Action::Cast(s));
    act(g, Action::Target(obj(t)));
    run(g, &mut f);
}

/// Seat 0 casts `name` from hand; the permanent it became.
fn cast(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    untap_basics(g);
    let c = hand(g, 0, name);
    cast_with(g, c, f);
    c
}

fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

// ---------------------------------------------------------------- lane small

/// The lane's question asked now.
fn why(g: &Game) -> Option<Ask> {
    match g.decision {
        Some(Decision::LpPbAsk {
            why: LpPbWhy::W4cSmall(k),
            ..
        }) => Some(k),
        _ => None,
    }
}

/// Passes priority until the lane asks something.
fn to_ask(g: &mut Game) -> Ask {
    let mut guard = 0;
    loop {
        if let Some(k) = why(g) {
            return k;
        }
        guard += 1;
        assert!(guard < 200, "nothing asked at {:?} {:?}", g.pending, g.decision);
        act(g, Action::PassPriority);
    }
}

/// Puts `names` on top of `p`'s library, the last one on top.
fn on_top(g: &mut Game, p: usize, names: &[&str]) -> Vec<ObjId> {
    names
        .iter()
        .map(|n| g.add_card(p, cid(n), Zone::Library))
        .collect()
}

/// A permanent `p` controls that seat `owner` owns.
fn stolen(g: &mut Game, owner: usize, p: usize, name: &str) -> ObjId {
    let id = put(g, owner, name);
    g.objects[id.0 as usize].controller = p;
    id
}

/// All that every seat sees of a question: who is asked what, the open vote (who, never what),
/// life totals, hand sizes and the number of permanents.
fn public(g: &Game) -> String {
    let vote = g.mpmd.vote.as_ref().map(|v| (v.source, v.voted(), v.waiting()));
    let board: Vec<usize> = (0..g.n_players()).map(|p| g.permanents(p).count()).collect();
    format!(
        "{:?} {:?} {vote:?} {:?} {:?} {board:?}",
        g.pending,
        g.decision,
        life(g),
        hands(g)
    )
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

fn attack_to_ask(g: &mut Game, who: ObjId, seat: usize) -> Ask {
    declare(g, who, seat);
    to_ask(g)
}

fn declare(g: &mut Game, who: ObjId, seat: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    let a = if g.multi_combat {
        Action::AttackPlayer(who, seat)
    } else {
        Action::Attack(who)
    };
    act(g, a);
    act(g, Action::FinishAttacks);
}

#[test]
fn every_lane_w4_c_small_card_is_supported() {
    // Parked: none of the lane's nine. Waiting for a token: the Goblin amass cards (a 0/0 black
    // Goblin Army creature token isn't in GROWN_TOKENS).
    for name in bolt_cards::scripts::W4_C_SMALL_SCRIPTED {
        supported(name);
    }
}

#[test]
fn hooks_stay_off_without_the_lanes_cards() {
    let mut g = game_n(4);
    put(&mut g, 1, "Grizzly Bears");
    let saga = hand(&mut g, 0, "Binding the Old Gods");
    cast_with(&mut g, saga, |g| {
        assert_eq!(why(g), None);
        first(g)
    });
    assert!(!g.w4cs.on);
    assert_eq!(o(&g, saga).lore, 1);
    assert_eq!(g.obj(saga).zone, Zone::Battlefield);
}

// ---- life and toughness ----

#[test]
fn tree_of_redemption_exchanges_your_life_with_its_toughness() {
    let mut g = game_n(4);
    let tree = stolen(&mut g, 2, 0, "Tree of Redemption");
    plus(&mut g, tree, 1);
    act(&mut g, Action::Activate(tree, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![14, 40, 40, 40]);
    assert_eq!(g.toughness(tree), 41); // 40, and the counter
    g.objects[tree.0 as usize].tapped = false;
    act(&mut g, Action::Activate(tree, 0));
    settle(&mut g);
    assert_eq!(life(&g)[0], 41);
    assert_eq!(g.toughness(tree), 15);
}

#[test]
fn tree_of_redemption_gone_exchanges_nothing() {
    let mut g = game_n(2);
    let tree = put(&mut g, 0, "Tree of Redemption");
    let bounce = hand(&mut g, 0, "Unsummon");
    act(&mut g, Action::Activate(tree, 0));
    act(&mut g, Action::Cast(bounce));
    act(&mut g, Action::Target(obj(tree)));
    settle(&mut g);
    assert_eq!(g.obj(tree).zone, Zone::Hand);
    assert_eq!(life(&g), vec![40, 40]);
}

#[test]
fn tree_of_redemption_does_not_exchange_when_you_cant_gain_the_life() {
    let mut g = game_n(4);
    let tree = put(&mut g, 0, "Tree of Redemption");
    put(&mut g, 2, "Archfiend of Despair"); // "Your opponents can't gain life."
    g.players[0].life = 5;
    let mut h = g.clone();
    act(&mut g, Action::Activate(tree, 0));
    settle(&mut g);
    assert_eq!((life(&g)[0], g.toughness(tree)), (5, 13)); // neither side

    // Losing life is still possible.
    h.players[0].life = 20;
    act(&mut h, Action::Activate(tree, 0));
    settle(&mut h);
    assert_eq!((life(&h)[0], h.toughness(tree)), (13, 20));
}

// ---- explore ----

#[test]
fn jenny_explores_with_each_hit_from_her_controllers_library() {
    for bury in [true, false] {
        let mut g = multi(4);
        let jenny = stolen(&mut g, 1, 0, "Jenny, Generated Anomaly");
        let cards = on_top(&mut g, 0, &["Grizzly Bears", "Plains"]);
        let other = g.players[1].library.len();
        combat(&mut g, &[(jenny, 2)], |g| match why(g) {
            Some(k) => {
                assert_eq!(k, Ask::Explored(cards[0]));
                assert_eq!(g.pending, Pending::Decide(0));
                if bury {
                    Action::Yes
                } else {
                    Action::No
                }
            }
            None => first(g),
        });
        assert_eq!(life(&g), vec![40, 40, 36, 40]);
        assert_eq!(g.obj(cards[1]).zone, Zone::Hand); // the land, on the first hit
        assert_eq!(o(&g, jenny).counters, 1);
        let zone = if bury { Zone::Graveyard } else { Zone::Library };
        assert_eq!(g.obj(cards[0]).zone, zone);
        if !bury {
            assert_eq!(g.players[0].library.last(), Some(&cards[0]));
        }
        assert_eq!(g.players[1].library.len(), other);
    }
}

#[test]
fn hakbal_has_each_merfolk_explore_in_the_order_you_choose() {
    let mut g = multi(4);
    let hakbal = put(&mut g, 0, "Hakbal of the Surging Soul");
    let looter = put(&mut g, 0, "Merfolk Looter");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Merfolk Looter");
    let cards = on_top(&mut g, 0, &["Grizzly Bears", "Plains"]);
    assert_eq!(to_ask(&mut g), Ask::ExploreNext);
    assert_eq!(
        g.legal_actions(),
        vec![Action::Pick(hakbal), Action::Pick(looter)]
    );
    act(&mut g, Action::Pick(looter)); // the land
    assert_eq!(g.obj(cards[1]).zone, Zone::Hand);
    assert_eq!(why(&g), Some(Ask::Explored(cards[0]))); // then Hakbal, the only one left
    act(&mut g, Action::Yes);
    let counters: Vec<i32> = [hakbal, looter, bear, theirs]
        .iter()
        .map(|&c| o(&g, c).counters)
        .collect();
    assert_eq!(counters, vec![1, 0, 0, 0]);
    assert_eq!(attack_to_ask(&mut g, hakbal, 2), Ask::PutLand);
    assert_eq!(g.legal_actions(), vec![Action::Pick(cards[1]), Action::No]);
    let mut h = g.clone();
    act(&mut h, Action::No);
    assert_eq!(hands(&h)[0], 2); // kept, and a card drawn
    act(&mut g, Action::Pick(cards[1]));
    assert_eq!(g.obj(cards[1]).zone, Zone::Battlefield);
    assert_eq!(hands(&g)[0], 0);
}

// ---- amass ----

#[test]
fn commence_the_endgame_counts_your_hand_after_drawing() {
    let mut g = game_n(4);
    let spell = hand(&mut g, 0, "Commence the Endgame");
    for _ in 0..3 {
        hand(&mut g, 0, "Grizzly Bears");
        hand(&mut g, 1, "Grizzly Bears");
    }
    cast_with(&mut g, spell, first);
    assert_eq!(hands(&g)[0], 5);
    let army = g
        .creatures(0)
        .find(|&c| g.has_subtype(c, "Army"))
        .expect("an Army");
    assert!(g.has_subtype(army, "Zombie"));
    assert_eq!(o(&g, army).counters, 5);
    assert!(set("CMD").unwrap().defs[cid("Commence the Endgame")].uncounterable);
}

#[test]
fn commence_the_endgame_asks_which_army() {
    let mut g = game_n(4);
    let armies = [put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears")];
    for a in armies {
        g.objects[a.0 as usize].extra_subtypes.push("Army");
    }
    let spell = hand(&mut g, 0, "Commence the Endgame");
    let mut asked = false;
    cast_with(&mut g, spell, |g| {
        if matches!(g.decision, Some(Decision::W3cPAmassArmy { .. })) {
            asked = true;
            return Action::Pick(armies[1]);
        }
        first(g)
    });
    assert!(asked);
    assert_eq!((o(&g, armies[0]).counters, o(&g, armies[1]).counters), (0, 2));
}

#[test]
fn eternal_skylord_gives_only_your_zombie_tokens_flying() {
    let mut g = game_n(4);
    let skylord = hand(&mut g, 0, "Eternal Skylord");
    cast_with(&mut g, skylord, first);
    let army = g
        .creatures(0)
        .find(|&c| g.has_subtype(c, "Army"))
        .expect("an Army");
    assert_eq!(o(&g, army).counters, 2);
    assert!(g.keywords(army).has(Keywords::FLYING));
    assert!(!g.keywords(skylord).has(Keywords::FLYING)); // a Zombie, no token
    g.objects[army.0 as usize].controller = 2;
    assert!(!g.keywords(army).has(Keywords::FLYING));
}

#[test]
fn eternal_skylord_asks_which_army() {
    let mut g = game_n(4);
    let armies = [put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears")];
    for a in armies {
        g.objects[a.0 as usize].extra_subtypes.push("Army");
    }
    let skylord = hand(&mut g, 0, "Eternal Skylord");
    let mut asked = Vec::new();
    cast_with(&mut g, skylord, |g| {
        if matches!(g.decision, Some(Decision::W3cPAmassArmy { .. })) {
            asked.push((g.pending, g.legal_actions()));
            return Action::Pick(armies[1]);
        }
        first(g)
    });
    assert_eq!(
        asked,
        vec![(Pending::Decide(0), armies.map(Action::Pick).to_vec())]
    );
    assert_eq!((o(&g, armies[0]).counters, o(&g, armies[1]).counters), (0, 2));
    assert!(tokens(&g, 0, "Zombie Army").is_empty()); // no new token
}

// ---- choose X modes ----

#[test]
fn doomsday_confluence_chooses_x_modes_as_it_is_cast() {
    let mut g = game_n(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let robot = put(&mut g, 1, "Memnite");
    let theirs = [put(&mut g, 2, "Grizzly Bears"), put(&mut g, 2, "Grizzly Bears")];
    for p in 0..4 {
        hand(&mut g, p, "Grizzly Bears");
    }
    let spell = hand(&mut g, 0, "Doomsday Confluence");
    act(&mut g, Action::CastX(spell, 3));
    for m in [2, 0, 1] {
        assert_eq!(why(&g), Some(Ask::ChooseMode));
        assert_eq!(g.pending, Pending::Decide(0));
        assert_eq!(g.legal_actions(), (0..3).map(Action::Mode).collect::<Vec<_>>());
        act(&mut g, Action::Mode(m));
    }
    assert_eq!(why(&g), None);
    assert_eq!(g.items.len(), 1);
    let mut asked = Vec::new();
    run(&mut g, |g| {
        if why(g) == Some(Ask::Sacrifice) {
            asked.push(g.pending);
            return Action::Pick(theirs[1]);
        }
        first(g)
    });
    assert_eq!(asked, vec![Pending::Decide(2)]); // the only one with a choice
    assert_eq!(g.obj(mine).zone, Zone::Graveyard);
    assert_eq!(g.obj(robot).zone, Zone::Battlefield); // an artifact
    assert_eq!(g.obj(theirs[0]).zone, Zone::Battlefield);
    assert_eq!(g.obj(theirs[1]).zone, Zone::Graveyard);
    assert_eq!(hands(&g), vec![1, 0, 0, 0]);
    let dalek = tokens(&g, 0, "Dalek");
    assert_eq!(dalek.len(), 1);
    assert!(g.types_of(dalek[0]).artifact && g.keywords(dalek[0]).has(Keywords::MENACE));
}

#[test]
fn doomsday_confluence_repeats_a_mode_and_its_copy_has_the_same() {
    let mut g = game_n(4);
    let spell = hand(&mut g, 0, "Doomsday Confluence");
    let copy = hand(&mut g, 0, "Reverberate");
    act(&mut g, Action::CastX(spell, 2));
    act(&mut g, Action::Mode(1));
    act(&mut g, Action::Mode(1));
    untap_basics(&mut g);
    act(&mut g, Action::Cast(copy));
    act(&mut g, Action::Target(obj(spell)));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Dalek").len(), 4);
}

#[test]
fn doomsday_confluence_for_zero_does_nothing() {
    let mut g = game_n(2);
    let spell = hand(&mut g, 0, "Doomsday Confluence");
    act(&mut g, Action::CastX(spell, 0));
    assert_eq!(why(&g), None);
    settle(&mut g);
    assert_eq!(g.obj(spell).zone, Zone::Graveyard);
    assert!(tokens(&g, 0, "Dalek").is_empty());
}

// ---- read ahead ----

/// Casts the Saga and starts it on chapter `n`.
fn read_ahead(g: &mut Game, name: &str, n: u8) -> ObjId {
    let saga = hand(g, 0, name);
    act(g, Action::Cast(saga));
    assert_eq!(to_ask(g), Ask::ReadAhead(saga));
    assert_eq!(g.pending, Pending::Decide(0));
    assert_eq!(g.legal_actions(), (1..=3).map(Action::Mode).collect::<Vec<_>>());
    act(g, Action::Mode(n));
    saga
}

#[test]
fn the_elder_dragon_war_starts_on_its_last_chapter() {
    let mut g = game_n(4);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let saga = read_ahead(&mut g, "The Elder Dragon War", 3);
    assert_eq!(o(&g, saga).lore, 3);
    settle(&mut g);
    let dragon = tokens(&g, 0, "Dragon");
    assert_eq!(dragon.len(), 1);
    assert_eq!((g.power(dragon[0]), g.toughness(dragon[0])), (4, 4));
    assert!(g.keywords(dragon[0]).has(Keywords::FLYING));
    assert_eq!(g.obj(saga).zone, Zone::Graveyard);
    assert_eq!(g.obj(bear).zone, Zone::Battlefield); // chapter I was skipped
    assert_eq!(life(&g), vec![40; 4]);
}

#[test]
fn chapters_skipped_by_reading_ahead_never_trigger() {
    for n in 1..=3 {
        let mut g = game_n(4);
        let bear = put(&mut g, 1, "Grizzly Bears");
        hand(&mut g, 0, "Grizzly Bears");
        let saga = read_ahead(&mut g, "The Elder Dragon War", n);
        assert_eq!(o(&g, saga).lore, n); // all at once
        assert_eq!(g.items.len() + g.triggered.len(), 1, "only chapter {n}");
        let mut discards = 0;
        run(&mut g, |g| {
            discards += usize::from(matches!(g.decision, Some(Decision::DiscardUpToDraw { .. })));
            no_or_first(g)
        });
        assert_eq!(g.obj(bear).zone == Zone::Graveyard, n == 1, "chapter I");
        assert_eq!(life(&g)[1] == 38, n == 1, "chapter I");
        assert_eq!(discards > 0, n == 2, "chapter II");
        assert_eq!(tokens(&g, 0, "Dragon").len(), usize::from(n == 3), "chapter III");
    }
}

/// Comprehensive Rules, November 6, 2026:
/// - 702.155a: "Read ahead is a keyword found on some Saga cards. "Read ahead" means "Chapter abilities
///   of this Saga can't trigger the turn it entered the battlefield unless it has exactly the number of
///   lore counters on it specified in the chapter symbol of that ability." See rule 715, "Saga Cards.""
/// - 702.155b: "Each Saga with read ahead has the intrinsic abilities "As this Saga enters, choose a
///   number between one and this Saga's final chapter number" and "This Saga enters with the chosen
///   number of lore counters on it." See rule 715.3b."
/// - 702.155c: "Multiple instances of read ahead on the same object are redundant."
#[test]
fn read_ahead_covers_the_whole_turn_the_saga_entered() {
    // (Barbara Wright too: a second instance; the Saga entered this turn; "Chapter II" triggers)
    for (barbara, this_turn, second) in [(false, true, false), (true, true, false), (false, false, true)] {
        let mut g = game_n(4);
        if barbara {
            let id = put(&mut g, 0, "Barbara Wright");
            plus(&mut g, id, 5); // she survives chapter I
        }
        hand(&mut g, 0, "Grizzly Bears"); // to discard, for chapter II
        let saga = read_ahead(&mut g, "The Elder Dragon War", 1);
        settle(&mut g);
        assert_eq!(life(&g), vec![40, 38, 38, 38]);
        if !this_turn {
            g.objects[saga.0 as usize].entered_turn = 1;
        }
        // Two lore counters at once: from one to three.
        let any = Filter {
            players: false,
            creatures: false,
            planeswalkers: false,
            any_permanent: true,
            ..Filter::ANY
        };
        let two = Effect::LaneW3cH(W3cHEffect::Put {
            on: W3cHFrom::Slot(0),
            kind: W3cHKinds::One(14),
            n: 2,
        });
        let ability = Ability::new(vec![any], vec![two]);
        let def = made_up(&mut g, CardDef::spell("Test Lore", "{W}", false, ability));
        let spell = g.add_card(0, def, Zone::Hand);
        act(&mut g, Action::Cast(spell));
        act(&mut g, Action::Target(obj(saga)));
        let mut discards = 0;
        run(&mut g, |g| {
            discards += usize::from(matches!(g.decision, Some(Decision::DiscardUpToDraw { .. })));
            no_or_first(g)
        });
        assert_eq!(o(&g, saga).zone, Zone::Graveyard); // finished
        assert_eq!(tokens(&g, 0, "Dragon").len(), 1, "chapter III");
        assert_eq!(discards > 0, second, "chapter II");
        assert_eq!(life(&g), vec![40, 38, 38, 38], "chapter I only once");
    }
}

/// The same with read ahead only from Barbara Wright: Binding the Old Gods goes from one counter to
/// three. The turn it entered chapter II (a Forest from the library) doesn't trigger; later it does.
#[test]
fn barbara_wrights_read_ahead_covers_the_whole_turn_too() {
    for this_turn in [true, false] {
        let mut g = game_n(4);
        put(&mut g, 0, "Barbara Wright");
        let forest = on_top(&mut g, 0, &["Forest"])[0];
        let ring = put(&mut g, 2, "Sol Ring");
        let saga = read_ahead(&mut g, "Binding the Old Gods", 1);
        run(&mut g, pick(vec![obj(ring)]));
        assert_eq!(g.obj(ring).zone, Zone::Graveyard); // chapter I
        if !this_turn {
            g.objects[saga.0 as usize].entered_turn = 1;
        }
        let any = Filter {
            players: false,
            creatures: false,
            planeswalkers: false,
            any_permanent: true,
            ..Filter::ANY
        };
        let two = Effect::LaneW3cH(W3cHEffect::Put {
            on: W3cHFrom::Slot(0),
            kind: W3cHKinds::One(14),
            n: 2,
        });
        let ability = Ability::new(vec![any], vec![two]);
        let def = made_up(&mut g, CardDef::spell("Test Lore", "{W}", false, ability));
        let spell = g.add_card(0, def, Zone::Hand);
        act(&mut g, Action::Cast(spell));
        act(&mut g, Action::Target(obj(saga)));
        run(&mut g, |g| {
            if can(g, Action::Pick(forest)) {
                Action::Pick(forest)
            } else {
                first(g)
            }
        });
        assert_eq!(o(&g, saga).zone, Zone::Graveyard); // finished
        assert_eq!(g.obj(forest).zone == Zone::Battlefield, !this_turn, "chapter II");
    }
}

/// Seat 2 proliferates seat 0's Saga the turn it entered: seat 2 puts the counters, and the chapter
/// ability is seat 0's. With seat 2's Vorinclex it's two counters at once, so chapter II is passed.
#[test]
fn an_opponent_proliferating_a_read_ahead_saga_puts_the_counters() {
    for doubled in [false, true] {
        let mut g = game_n(4);
        hand(&mut g, 0, "Grizzly Bears"); // to discard, for chapter II
        let saga = read_ahead(&mut g, "The Elder Dragon War", 1);
        settle(&mut g);
        for p in [0, 2] {
            put(&mut g, p, "All Will Be One"); // "Whenever you put one or more counters on ..."
        }
        if doubled {
            put(&mut g, 2, "Vorinclex, Monstrous Raider");
        }
        let spell = hand(&mut g, 2, "Steady Progress");
        while g.pending != Pending::Priority(2) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::Cast(spell));
        let (mut put_by, mut discards) = (Vec::new(), 0);
        run(&mut g, |g| match (g.pending, &g.decision) {
            (Pending::ChooseTarget(p), _) => {
                put_by.push(p);
                Action::Target(Target::Player(3))
            }
            (_, Some(Decision::Proliferate { .. })) if can(g, Action::Pick(saga)) => Action::Pick(saga),
            (_, Some(Decision::Proliferate { .. })) => Action::Yes,
            (p, Some(Decision::DiscardUpToDraw { .. })) => {
                assert_eq!(p, Pending::Decide(0));
                discards += 1;
                no_or_first(g)
            }
            _ => first(g),
        });
        assert_eq!(put_by, vec![2], "only the one who put them");
        assert_eq!(life(&g), vec![40, 38, 38, if doubled { 36 } else { 37 }]);
        assert_eq!(discards > 0, !doubled, "chapter II");
        assert_eq!(tokens(&g, 0, "Dragon").len(), usize::from(doubled), "chapter III");
        assert!(tokens(&g, 2, "Dragon").is_empty());
        let zone = if doubled {
            Zone::Graveyard
        } else {
            Zone::Battlefield
        };
        assert_eq!(g.obj(saga).zone, zone);
    }
}

#[test]
fn the_elder_dragon_war_from_the_start_goes_on_as_usual() {
    let mut g = game_n(4);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let saga = read_ahead(&mut g, "The Elder Dragon War", 1);
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 38, 38, 38]);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(o(&g, saga).lore, 1);
    let mut discards = 0;
    turn_with(&mut g, 7, 0, |g| {
        if matches!(g.decision, Some(Decision::DiscardUpToDraw { .. })) {
            discards += 1;
        }
        no_or_first(g)
    });
    assert_eq!(o(&g, saga).lore, 2);
    assert_eq!(discards, 1);
    assert!(tokens(&g, 0, "Dragon").is_empty());
}

#[test]
fn love_song_of_night_and_day_starts_on_any_chapter() {
    let mut g = game_n(4);
    read_ahead(&mut g, "Love Song of Night and Day", 1);
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(hands(&g), vec![2, 0, 2, 0]);

    let mut g = game_n(4);
    let two = [put(&mut g, 0, "Grizzly Bears"), put(&mut g, 3, "Grizzly Bears")];
    read_ahead(&mut g, "Love Song of Night and Day", 3);
    run(&mut g, pick(vec![obj(two[0]), obj(two[1])]));
    assert_eq!(two.map(|c| o(&g, c).counters), [1, 1]);
    assert_eq!(hands(&g), vec![0; 4]);
}

#[test]
fn barbara_wright_gives_only_your_sagas_read_ahead() {
    let mut g = game_n(4);
    put(&mut g, 0, "Barbara Wright");
    let bear = put(&mut g, 2, "Grizzly Bears");
    let saga = read_ahead(&mut g, "Binding the Old Gods", 2);
    settle(&mut g);
    assert_eq!(o(&g, saga).lore, 2);
    assert_eq!(g.obj(bear).zone, Zone::Battlefield);
    assert_eq!(named(&g, 0, "Forest").len(), 5); // none in the library

    // An opponent's Barbara does nothing for you.
    let mut g = game_n(4);
    put(&mut g, 2, "Barbara Wright");
    let saga = hand(&mut g, 0, "Binding the Old Gods");
    cast_with(&mut g, saga, |g| {
        assert_eq!(why(g), None);
        first(g)
    });
    assert_eq!(o(&g, saga).lore, 1);
}

// ---- guesses ----

/// Four seats, seat 0's upkeep on turn 7 with The Toymaker's Trap: the number is asked.
fn trap() -> (Game, ObjId) {
    let mut g = game_n(4);
    let trap = put(&mut g, 0, "The Toymaker's Trap");
    advance(&mut g, |g| why(g).is_some());
    assert_eq!((g.turn, why(&g)), (7, Some(Ask::SecretNumber)));
    assert_eq!(g.pending, Pending::Decide(0));
    (g, trap)
}

fn revealed(events: &[Event]) -> Vec<SecretChoice> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::SecretChoiceRevealed { choice, .. } => Some(*choice),
            _ => None,
        })
        .collect()
}

/// Oracle text: "At the beginning of your upkeep, secretly choose a number between 1 and 5 that hasn't
/// been chosen. If you do, an opponent guesses which number you chose, then you reveal the number you
/// chose. If they guessed wrong, they lose life equal to the number they guessed and you draw a card.
/// If they guessed right, sacrifice this enchantment."
///
/// "That hasn't been chosen" limits only the choice, so a guess may name a number revealed before.
#[test]
fn the_toymakers_trap_wrong_guess_then_right_guess() {
    let (mut g, trap) = trap();
    assert_eq!(g.legal_actions(), (1..=5).map(Action::Mode).collect::<Vec<_>>());
    assert!(revealed(&act(&mut g, Action::Mode(3))).is_empty());
    assert_eq!(why(&g), Some(Ask::WhoGuesses));
    assert_eq!(g.legal_actions(), [1, 2, 3].map(Action::ChoosePlayer).to_vec());
    act(&mut g, Action::ChoosePlayer(2));
    assert_eq!((g.pending, why(&g)), (Pending::Decide(2), Some(Ask::GuessNumber)));
    let before = hands(&g)[0];
    let events = act(&mut g, Action::Mode(5));
    assert_eq!(revealed(&events), vec![SecretChoice::Number(3)]);
    assert_eq!(life(&g), vec![40, 40, 35, 40]); // the number guessed
    assert_eq!(hands(&g)[0], before + 1);
    assert_eq!(g.obj(trap).zone, Zone::Battlefield);

    advance(&mut g, |g| why(g).is_some());
    assert_eq!(g.turn, 11);
    assert_eq!(g.legal_actions(), [1, 2, 4, 5].map(Action::Mode).to_vec()); // 3 has been chosen
    act(&mut g, Action::Mode(1));
    act(&mut g, Action::ChoosePlayer(1));
    let before = hands(&g)[0];
    // The 3 revealed before may be guessed: wrong.
    assert_eq!(g.legal_actions(), (1..=5).map(Action::Mode).collect::<Vec<_>>());
    let mut h = g.clone();
    act(&mut h, Action::Mode(3));
    assert_eq!(life(&h), vec![40, 37, 35, 40]);
    assert_eq!(hands(&h)[0], before + 1);
    assert_eq!(h.obj(trap).zone, Zone::Battlefield);

    act(&mut g, Action::Mode(1));
    assert_eq!(g.obj(trap).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40, 35, 40]);
    assert_eq!(hands(&g)[0], before);
}

#[test]
fn the_toymakers_trap_shows_nobody_the_number() {
    let (g, _) = trap();
    let mut seen: Vec<String> = Vec::new();
    for n in 1..=5 {
        let mut h = g.clone();
        let a = act(&mut h, Action::Mode(n));
        let mut s = format!("{a:?} {}", public(&h));
        let a = act(&mut h, Action::ChoosePlayer(2));
        // Seat 2 is asked now, so its legal actions are the ones `legal_actions` gives.
        s += &format!("{a:?} {} {:?}", public(&h), h.legal_actions());
        seen.push(s);
    }
    assert!(seen.iter().all(|s| *s == seen[0]), "{seen:?}");
}

#[test]
fn a_search_does_not_know_the_toymakers_number() {
    let (mut g, trap) = trap();
    act(&mut g, Action::Mode(3));
    act(&mut g, Action::ChoosePlayer(2));
    // Whether a guess of 3 is right in `viewer`'s imagined games.
    let right = |viewer: usize| -> Vec<bool> {
        (0..60)
            .map(|seed| {
                let mut h = g.clone();
                h.determinize(viewer, seed);
                act(&mut h, Action::Mode(3));
                h.obj(trap).zone == Zone::Graveyard
            })
            .collect()
    };
    assert!(right(0).iter().all(|&r| r)); // whoever chose it knows
    for viewer in 1..4 {
        let r = right(viewer);
        assert!(r.contains(&true) && r.contains(&false), "seat {viewer}");
    }
}

/// CR 800.4g: "If an object requires a player who has left the game to make a choice other than whether
/// to pay a cost, the controller of the object chooses another player to make that choice. If the
/// original choice was to be made by an opponent of the controller of the object, that player chooses
/// another opponent if possible."
#[test]
fn the_toymakers_guesser_leaving_has_another_opponent_guess() {
    let (mut g, trap) = trap();
    act(&mut g, Action::Mode(3));
    act(&mut g, Action::ChoosePlayer(2));
    g.concede(2);
    assert!(!g.is_over());
    assert_eq!((g.pending, why(&g)), (Pending::Decide(0), Some(Ask::WhoGuesses)));
    assert_eq!(g.legal_actions(), [1, 3].map(Action::ChoosePlayer).to_vec());
    assert!(g.mpmd.vote.is_some()); // still secret
    act(&mut g, Action::ChoosePlayer(3));
    assert_eq!((g.pending, why(&g)), (Pending::Decide(3), Some(Ask::GuessNumber)));

    // That one leaves too: only seat 1 is left to guess, so nobody is asked who.
    g.concede(3);
    assert_eq!((g.pending, why(&g)), (Pending::Decide(1), Some(Ask::GuessNumber)));
    let before = hands(&g)[0];
    let events = act(&mut g, Action::Mode(5));
    assert_eq!(revealed(&events), vec![SecretChoice::Number(3)]);
    assert_eq!((g.players[0].life, g.players[1].life), (40, 35));
    assert_eq!(hands(&g)[0], before + 1);
    assert_eq!(g.obj(trap).zone, Zone::Battlefield);
}

/// CR 608.2m: "If an instant spell, sorcery spell, or ability that can legally resolve leaves the stack
/// once it starts to resolve, it will continue to resolve fully."
#[test]
fn a_guess_goes_on_when_whoever_chose_the_secret_leaves() {
    // The game goes on without seat 0, with nothing left of the guess.
    let over = |g: &mut Game| {
        assert!(!g.is_over());
        assert_eq!(why(g), None);
        assert!(g.mpmd.vote.is_none());
        assert!(g.pending.player().is_some_and(|p| p != 0), "{:?}", g.pending);
        act(g, Action::PassPriority);
        assert_eq!(why(g), None);
    };
    for guess in [5, 3] {
        let (mut g, _) = trap();
        act(&mut g, Action::Mode(3));
        act(&mut g, Action::ChoosePlayer(2));
        g.concede(0);
        assert_eq!((g.pending, why(&g)), (Pending::Decide(2), Some(Ask::GuessNumber)));
        let before = hands(&g);
        let events = act(&mut g, Action::Mode(guess));
        assert_eq!(revealed(&events), vec![SecretChoice::Number(3)]);
        let lost = if guess == 3 { 0 } else { 5 };
        assert_eq!(life(&g)[1..], [40, 40 - lost, 40]);
        assert_eq!(hands(&g), before); // nobody draws
        over(&mut g);
    }

    // The Seventh Doctor, seat 1's, under seat 0: guessed wrong, but nobody casts or investigates.
    let (mut g, doctor, cards) = doctor(&["Colossal Dreadmaw"]);
    to_ask(&mut g);
    act(&mut g, Action::Pick(cards[0]));
    g.concede(0);
    assert_eq!(
        (g.pending, why(&g)),
        (Pending::Decide(2), Some(Ask::GuessGreater))
    );
    act(&mut g, Action::No);
    assert_eq!(o(&g, doctor).controller, 1);
    assert!((0..4).all(|p| tokens(&g, p, "Clue").is_empty()));
    assert_eq!(life(&g)[1..], [40, 40, 40]);
    over(&mut g);
}

/// Then the guesser leaves too. CR 800.4h: "If a rule requires a player who has left the game to make a
/// choice, the next player in turn order makes that choice." Here the choice CR 800.4g gives seat 0.
#[test]
fn the_next_player_names_who_guesses_once_the_controller_has_left_too() {
    // Seat 0 leaves while seat 2 is to guess, or while seat 0 is to name another opponent.
    for controller_first in [true, false] {
        let (mut g, _) = trap();
        act(&mut g, Action::Mode(3));
        act(&mut g, Action::ChoosePlayer(2));
        for p in if controller_first { [0, 2] } else { [2, 0] } {
            g.concede(p);
        }
        assert_eq!((g.pending, why(&g)), (Pending::Decide(1), Some(Ask::WhoGuesses)));
        assert_eq!(g.legal_actions(), [1, 3].map(Action::ChoosePlayer).to_vec());
        act(&mut g, Action::ChoosePlayer(3));
        assert_eq!((g.pending, why(&g)), (Pending::Decide(3), Some(Ask::GuessNumber)));
        act(&mut g, Action::Mode(5));
        assert_eq!((g.players[1].life, g.players[3].life), (40, 35));
        assert_eq!(why(&g), None);
        assert!(g.mpmd.vote.is_none());
    }
}

/// Seat 0 leaves before choosing the secret, or while asked about casting the card: nothing is left to
/// guess or cast.
#[test]
fn a_guess_is_over_if_its_controller_leaves_before_or_after_it() {
    let (mut number, _) = trap();
    number.concede(0);
    let (mut card, _, _) = doctor(&["Colossal Dreadmaw"]);
    to_ask(&mut card);
    card.concede(0);
    let (mut cast, _, cards) = doctor(&["Colossal Dreadmaw"]);
    to_ask(&mut cast);
    act(&mut cast, Action::Pick(cards[0]));
    act(&mut cast, Action::No);
    assert_eq!(why(&cast), Some(Ask::CastGuessed));
    cast.concede(0);
    for mut g in [number, card, cast] {
        assert_eq!(why(&g), None);
        assert!(g.mpmd.vote.is_none());
        assert_eq!(life(&g)[1..], [40, 40, 40]);
        act(&mut g, Action::PassPriority);
        assert!(!g.is_over());
    }
}

/// The Seventh Doctor (owned by seat 1) attacks seat 2 with two artifacts and these cards in hand.
fn doctor(names: &[&str]) -> (Game, ObjId, Vec<ObjId>) {
    let mut g = multi(4);
    let doctor = stolen(&mut g, 1, 0, "The Seventh Doctor");
    put(&mut g, 0, "Sol Ring");
    put(&mut g, 0, "Sol Ring");
    let cards = names.iter().map(|n| hand(&mut g, 0, n)).collect();
    declare(&mut g, doctor, 2);
    (g, doctor, cards)
}

fn clues(g: &Game) -> usize {
    tokens(g, 0, "Clue").len()
}

#[test]
fn the_seventh_doctor_wrong_guess_casts_the_card_free() {
    let (mut g, _, cards) = doctor(&["Colossal Dreadmaw", "Opt"]);
    assert_eq!(to_ask(&mut g), Ask::SecretCard);
    assert_eq!(g.pending, Pending::Decide(0));
    act(&mut g, Action::Pick(cards[0]));
    assert_eq!(
        (g.pending, why(&g)),
        (Pending::Decide(2), Some(Ask::GuessGreater))
    );
    act(&mut g, Action::No); // 6 is greater than 2
    assert_eq!((g.pending, why(&g)), (Pending::Decide(0), Some(Ask::CastGuessed)));
    assert_eq!(g.legal_actions(), vec![Action::Yes, Action::No]);
    let mut passed = g.clone();
    act(&mut g, Action::Yes);
    assert_eq!(g.pending, Pending::FreeCast(0));
    assert!(!can(&g, Action::Cast(cards[1])));
    act(&mut g, Action::Cast(cards[0]));
    settle(&mut g);
    assert_eq!(g.obj(cards[0]).zone, Zone::Battlefield);
    assert!(g.permanents(0).all(|x| !g.types_of(x).land || !o(&g, x).tapped));
    assert_eq!(clues(&g), 0);

    // Not cast after all, in the window: investigate.
    act(&mut passed, Action::Yes);
    act(&mut passed, Action::PassPriority);
    assert_eq!(clues(&passed), 1);
    assert_eq!(passed.obj(cards[0]).zone, Zone::Hand);
}

#[test]
fn the_seventh_doctor_right_guess_investigates() {
    let (mut g, _, cards) = doctor(&["Colossal Dreadmaw"]);
    to_ask(&mut g);
    act(&mut g, Action::Pick(cards[0]));
    act(&mut g, Action::Yes);
    assert_eq!(g.legal_actions(), vec![Action::No]);
    act(&mut g, Action::No);
    assert_eq!(clues(&g), 1);
    assert_eq!(g.obj(cards[0]).zone, Zone::Hand);
}

#[test]
fn the_seventh_doctor_with_no_cards_or_only_a_land_investigates() {
    let (mut g, _, _) = doctor(&[]);
    run(&mut g, |g| panic!("asked {:?}", g.decision));
    assert_eq!(clues(&g), 1);

    // A land has mana value 0, so "greater" is wrong, but a land can't be cast.
    let (mut g, _, cards) = doctor(&["Plains"]);
    to_ask(&mut g);
    act(&mut g, Action::Pick(cards[0]));
    act(&mut g, Action::Yes);
    assert_eq!(g.legal_actions(), vec![Action::No]);
    act(&mut g, Action::No);
    assert_eq!(clues(&g), 1);
}

#[test]
fn the_seventh_doctor_dead_still_has_the_attacked_player_guess() {
    let (mut g, doctor, cards) = doctor(&["Colossal Dreadmaw", "Murder"]);
    act(&mut g, Action::Cast(cards[1]));
    act(&mut g, Action::Target(obj(doctor)));
    assert_eq!(to_ask(&mut g), Ask::SecretCard);
    assert_eq!(g.obj(doctor).zone, Zone::Graveyard);
    act(&mut g, Action::Pick(cards[0]));
    assert_eq!(g.pending, Pending::Decide(2));
}

#[test]
fn the_seventh_doctor_shows_nobody_the_card_or_the_answer() {
    let (mut g, _, cards) = doctor(&["Colossal Dreadmaw", "Opt"]);
    to_ask(&mut g);
    let mut seen: Vec<String> = Vec::new();
    // "Not greater": wrong for the Dreadmaw (not cast), right for Opt.
    for card in cards {
        let mut h = g.clone();
        let mut s = format!("{:?} {}", act(&mut h, Action::Pick(card)), public(&h));
        s += &format!("{:?}", h.legal_actions()); // seat 2's
        s += &format!("{:?} {}", act(&mut h, Action::No), public(&h));
        s += &format!("{:?} {}", act(&mut h, Action::No), public(&h));
        seen.push(s);
    }
    assert_eq!(seen[0], seen[1]);
}

#[test]
fn a_search_does_not_know_the_doctors_card() {
    let (mut g, _, cards) = doctor(&["Colossal Dreadmaw", "Opt"]);
    to_ask(&mut g);
    act(&mut g, Action::Pick(cards[0]));
    let mut wrong = g.clone();
    act(&mut wrong, Action::No);
    act(&mut wrong, Action::Yes); // the window is open for the card
    for g in [&g, &wrong] {
        let truth = g.obj(cards[0]).def;
        let known = |viewer: usize| {
            (0..40).all(|seed| {
                let mut h = g.clone();
                h.determinize(viewer, seed);
                h.obj(cards[0]).def == truth
            })
        };
        assert!(known(0));
        assert!((1..4).all(|viewer| !known(viewer)));
    }
}

/// CR 800.4g, as for the Trap.
#[test]
fn the_seventh_doctors_guesser_leaving_has_another_opponent_guess() {
    let (mut g, _, cards) = doctor(&["Colossal Dreadmaw"]);
    to_ask(&mut g);
    act(&mut g, Action::Pick(cards[0]));
    g.concede(2);
    assert_eq!((g.pending, why(&g)), (Pending::Decide(0), Some(Ask::WhoGuesses)));
    assert_eq!(g.legal_actions(), [1, 3].map(Action::ChoosePlayer).to_vec());
    act(&mut g, Action::ChoosePlayer(3));
    assert_eq!(
        (g.pending, why(&g)),
        (Pending::Decide(3), Some(Ask::GuessGreater))
    );
    act(&mut g, Action::No); // wrong
    assert_eq!(g.legal_actions(), vec![Action::Yes, Action::No]);
    act(&mut g, Action::Yes);
    act(&mut g, Action::Cast(cards[0]));
    settle(&mut g);
    assert_eq!(g.obj(cards[0]).zone, Zone::Battlefield);
    assert_eq!(clues(&g), 0);
}

/// CR 508.5: "... If that creature is no longer attacking, the defending player it's referring to is
/// the player that creature was attacking before it was removed from combat ..." They left (CR 800.4g).
#[test]
fn the_defending_player_leaving_first_has_seat_0_name_who_guesses() {
    for multi_combat in [true, false] {
        let mut g = game_n(4);
        g.multi_combat = multi_combat;
        let doctor = put(&mut g, 0, "The Seventh Doctor");
        let card = hand(&mut g, 0, "Colossal Dreadmaw");
        while !matches!(g.pending, Pending::DeclareAttackers(_)) {
            // Without `multi_combat` the one defending player is chosen first.
            let choose = matches!(g.pending, Pending::Decide(_));
            let a = if choose {
                Action::ChoosePlayer(2)
            } else {
                Action::PassPriority
            };
            act(&mut g, a);
        }
        declare(&mut g, doctor, 2);
        assert_eq!(why(&g), None, "the ability is still on the stack");
        g.concede(2);
        assert_eq!(to_ask(&mut g), Ask::SecretCard);
        act(&mut g, Action::Pick(card));
        assert_eq!((g.pending, why(&g)), (Pending::Decide(0), Some(Ask::WhoGuesses)));
        assert_eq!(g.legal_actions(), [1, 3].map(Action::ChoosePlayer).to_vec());
    }
}

/// The Seventh Doctor's window for `name`, guessed wrong, with `other` in hand and a Savannah Lions:
/// the game, the card, and `other`. Two artifacts, so the card's mana value is compared with 2.
fn window(name: &str, other: &str) -> (Game, ObjId, ObjId) {
    let (mut g, _, cards) = doctor(&[name, other]);
    put(&mut g, 0, "Savannah Lions");
    for ring in named(&g, 0, "Sol Ring") {
        g.objects[ring.0 as usize].tapped = true; // so costs are paid with lands
    }
    to_ask(&mut g);
    act(&mut g, Action::Pick(cards[0]));
    let greater = g.def_of(cards[0]).cost.mana_value() > 2;
    act(&mut g, if greater { Action::No } else { Action::Yes });
    act(&mut g, Action::Yes);
    assert_eq!(g.pending, Pending::FreeCast(0));
    (g, cards[0], cards[1])
}

/// What the window offers but passing.
fn offered(g: &Game) -> Vec<Action> {
    let mut v = g.legal_actions();
    v.retain(|&a| a != Action::PassPriority);
    v
}

fn tapped_lands(g: &Game) -> usize {
    g.permanents(0)
        .filter(|&x| g.types_of(x).land && o(g, x).tapped)
        .count()
}

/// CR 118.9a: "Only one alternative cost can be applied to any one spell as it's being cast."
#[test]
fn a_guessed_card_is_not_cast_for_another_alternative_cost() {
    // Evoke by exiling a white card; a white creature sacrificed instead.
    let (g, solitude, _) = window("Solitude", "Swords to Plowshares");
    assert_eq!(offered(&g), vec![Action::Cast(solitude)]);
    let (g, flare, _) = window("Flare of Fortitude", "Opt");
    assert_eq!(offered(&g), vec![Action::Cast(flare)]);
}

/// CR 107.3b: "If a player is casting a spell that has an {X} in its mana cost, the value of X isn't
/// defined by the text of that spell, and an effect lets that player cast that spell while paying
/// neither its mana cost nor an alternative cost that includes X, then the only legal choice for X is
/// 0."
#[test]
fn a_guessed_card_has_x_0() {
    let (g, storm, _) = window("Comet Storm", "Opt");
    assert_eq!(offered(&g), vec![Action::CastX(storm, 0)]);
    let (mut g, command, _) = window("Kozilek's Command", "Opt");
    act(&mut g, Action::CastModal(command, 0));
    assert_eq!(g.legal_actions(), vec![Action::Amount(0)]);
}

/// CR 118.9d: "If an alternative cost is being paid to cast a spell, any additional costs, cost
/// increases, and cost reductions that affect that spell are applied to that alternative cost."
#[test]
fn a_guessed_cards_additional_costs_are_still_paid() {
    // Multikicker {2}, twice.
    let (mut g, chalice, _) = window("Everflowing Chalice", "Opt");
    act(&mut g, Action::CastX(chalice, 2));
    settle(&mut g);
    assert_eq!((o(&g, chalice).kind_counters, tapped_lands(&g)), (2, 4));
    // Squad {2}, twice; not its {3}{U}.
    let (mut g, squad, _) = window("Vanguard Suppressor", "Opt");
    act(&mut g, Action::CastX(squad, 2));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Vanguard Suppressor").len(), 2);
    assert_eq!(tapped_lands(&g), 4);
    // Pay 3 life; not its {2}{B}.
    let (mut g, deluge, _) = window("Toxic Deluge", "Opt");
    act(&mut g, Action::CastX(deluge, 3));
    settle(&mut g);
    assert_eq!((g.players[0].life, tapped_lands(&g)), (37, 0));
    assert!(named(&g, 0, "Savannah Lions").is_empty());
    // Sacrifice a creature.
    let (mut g, rites, _) = window("Village Rites", "Opt");
    let lions = named(&g, 0, "Savannah Lions")[0];
    assert!(!can(&g, Action::Cast(rites)));
    act(&mut g, Action::CastWith(rites, lions));
    settle(&mut g);
    assert_eq!(g.obj(lions).zone, Zone::Graveyard);
    assert_eq!((hands(&g)[0], tapped_lands(&g)), (3, 0)); // Opt and two drawn
}

// ---- counted amass, commanders, sacrificed enchantments, lore counters ----

fn army(g: &Game, p: usize) -> ObjId {
    g.creatures(p)
        .find(|&c| g.has_subtype(c, "Army"))
        .expect("an Army")
}

/// Adds a made-up card to the game's definitions; its index.
fn made_up(g: &mut Game, d: CardDef) -> usize {
    let mut all = g.defs.to_vec();
    all.push(d);
    g.defs = std::sync::Arc::new(all);
    g.defs.len() - 1
}

/// The Zombie Army token's index, standing in for a Goblin Army.
fn army_def(g: &Game) -> usize {
    let is_it = |d: &CardDef| d.token && d.name == "Zombie Army";
    g.defs.iter().position(is_it).expect("the token")
}

fn small(e: W4cSmallEffect) -> Effect {
    Effect::LaneW4cSmall(e)
}

#[test]
fn the_mouth_of_sauron_counts_that_players_instants_and_sorceries() {
    let mut g = game_n(4);
    for name in ["Opt", "Divination", "Grizzly Bears"] {
        graveyard(&mut g, 2, name);
    }
    graveyard(&mut g, 0, "Opt");
    graveyard(&mut g, 1, "Opt");
    on_top(&mut g, 2, &["Plains", "Plains", "Opt"]);
    let mouth = hand(&mut g, 0, "The Mouth of Sauron");
    cast_with(&mut g, mouth, pick(vec![Target::Player(2)]));
    assert_eq!(g.players[2].graveyard.len(), 6);
    let a = army(&g, 0);
    assert_eq!(o(&g, a).counters, 3); // the milled Opt too
    assert!(g.has_subtype(a, "Orc"));
    assert_eq!(g.players[1].graveyard.len(), 1);
}

#[test]
fn sauron_amasses_mills_and_returns_a_creature_as_he_is_cast() {
    let mut g = game_n(4);
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Grizzly Bears");
    on_top(&mut g, 0, &["Plains"; 5]);
    let sauron = hand(&mut g, 0, "Sauron, Lord of the Rings");
    act(&mut g, Action::Cast(sauron));
    assert_eq!(g.items.len(), 2, "the spell and its trigger");
    settle(&mut g);
    assert_eq!(o(&g, army(&g, 0)).counters, 5);
    assert_eq!(g.players[0].graveyard.len(), 5);
    assert_eq!(g.obj(bear).zone, Zone::Battlefield);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.obj(sauron).zone, Zone::Battlefield);
}

/// Four seats: seat 0 has Sauron, and a creature that is `owner`'s commander (if `commander`), under
/// `controller`, is murdered or bounced; its owner answers `answer`. How often each seat was tempted,
/// and where the creature went.
fn commander_gone(
    owner: usize,
    controller: usize,
    commander: bool,
    spell: &str,
    answer: Action,
) -> (Vec<u8>, Zone) {
    let mut g = game_n(4);
    g.commander_choice = true;
    put(&mut g, 0, "Sauron, Lord of the Rings");
    let c = stolen(&mut g, owner, controller, "Grizzly Bears");
    if commander {
        g.commanders[owner] = Some(c);
    }
    zap(
        &mut g,
        spell,
        c,
        |g| if can(g, answer) { answer } else { first(g) },
    );
    ((0..4).map(|p| g.ring_level(p)).collect(), g.obj(c).zone)
}

#[test]
fn the_ring_tempts_saurons_controller_when_an_opponents_commander_dies() {
    let (none, once) = (vec![0; 4], vec![1, 0, 0, 0]);
    let gone = |owner, controller, answer| commander_gone(owner, controller, true, "Murder", answer);
    // An opponent's own, staying in the graveyard or going on to the command zone: it died first.
    assert_eq!(gone(1, 1, Action::No), (once.clone(), Zone::Graveyard));
    assert_eq!(gone(1, 1, Action::Yes), (once.clone(), Zone::Command));
    // Yours, stolen by an opponent: they controlled it.
    assert_eq!(gone(0, 2, Action::No), (once, Zone::Graveyard));
    // Yours under you, and an opponent's that you stole.
    assert_eq!(gone(0, 0, Action::No), (none.clone(), Zone::Graveyard));
    assert_eq!(gone(1, 0, Action::No), (none.clone(), Zone::Graveyard));
    // No commander; and a commander that didn't die.
    let other = commander_gone(1, 1, false, "Murder", Action::No);
    assert_eq!(other, (none.clone(), Zone::Graveyard));
    assert_eq!(commander_gone(1, 1, true, "Unsummon", Action::No).0, none);
}

#[test]
fn narci_sees_your_final_chapters_and_the_saga_sacrificed() {
    let mut g = game_n(4);
    put(&mut g, 0, "Narci, Fable Singer");
    put(&mut g, 2, "Narci, Fable Singer"); // sees nothing of seat 0's
    read_ahead(&mut g, "The Elder Dragon War", 3);
    settle(&mut g);
    assert_eq!(life(&g), vec![44, 36, 36, 36]); // its mana value
    assert_eq!(hands(&g), vec![1, 0, 0, 0]); // the finished Saga was sacrificed

    // An earlier chapter: neither.
    let mut g = game_n(4);
    put(&mut g, 0, "Narci, Fable Singer");
    read_ahead(&mut g, "The Elder Dragon War", 2);
    run(&mut g, no_or_first);
    assert_eq!(life(&g), vec![40; 4]);
    assert_eq!(hands(&g), vec![0; 4]);
}

/// The Saga is destroyed with its final chapter ability on the stack: that still resolves, X is the
/// Saga's mana value as it last existed, and nothing was sacrificed.
#[test]
fn narci_uses_the_last_known_mana_value_of_a_saga_that_is_gone() {
    for copy in [false, true] {
        let mut g = game_n(4);
        put(&mut g, 0, "Narci, Fable Singer");
        let saga = hand(&mut g, 0, "The Elder Dragon War");
        act(&mut g, Action::Cast(saga));
        assert_eq!(to_ask(&mut g), Ask::ReadAhead(saga));
        if copy {
            // The Saga is a copy: the card itself is a Naturalize, with mana value 2.
            g.objects[saga.0 as usize].printed_def = Some(cid("Naturalize"));
        }
        act(&mut g, Action::Mode(3));
        zap(&mut g, "Naturalize", saga, first);
        assert_eq!(g.obj(saga).zone, Zone::Graveyard);
        if copy {
            assert_eq!(g.def_of(saga).name, "Naturalize");
        }
        assert_eq!(tokens(&g, 0, "Dragon").len(), 1);
        assert_eq!(life(&g), vec![44, 36, 36, 36], "copy: {copy}");
        assert_eq!(hands(&g), vec![0; 4]);
    }
}

/// No ruling covers a copy of a final chapter ability. By the Comprehensive Rules (November 6, 2026) it
/// is one too, so Narci triggers for both:
/// - 715.2e: "A Saga's final chapter ability is the chapter ability which has its final chapter number
///   in its chapter symbol."
/// - 707.10b: "A copy of an ability has the same source as the original ability. If the ability refers
///   to its source by name, the copy refers to that same object and not to any other object with the
///   same name. The copy is considered to be the same ability by effects that count how many times that
///   ability has resolved during the turn."
#[test]
fn narci_triggers_for_a_copied_final_chapter_ability_too() {
    let mut g = game_n(4);
    put(&mut g, 0, "Narci, Fable Singer");
    let engine = put(&mut g, 0, "Lithoform Engine");
    let saga = read_ahead(&mut g, "The Elder Dragon War", 3);
    act(&mut g, Action::Activate(engine, 0));
    act(&mut g, Action::Target(obj(saga)));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Dragon").len(), 2);
    assert_eq!(life(&g), vec![48, 32, 32, 32]);
    assert_eq!(hands(&g)[0], 1); // sacrificed once
}

/// CR 603.10a: abilities that trigger when a player sacrifices a permanent look back in time.
#[test]
fn narci_draws_for_a_creature_that_was_an_enchantment_on_the_battlefield() {
    let mut g = game_n(4);
    put(&mut g, 0, "Narci, Fable Singer");
    let bear = put(&mut g, 0, "Grizzly Bears");
    // "Nonland permanents you control ... are enchantments in addition to their other types."
    cast(&mut g, "Secret Arcade // Dusty Parlor", first);
    assert!(g.types_of(bear).enchantment);
    assert_eq!(hands(&g)[0], 0);
    let rites = hand(&mut g, 0, "Village Rites"); // "Draw two cards."
    act(&mut g, Action::CastWith(rites, bear));
    settle(&mut g);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert!(!g.types_of(bear).enchantment);
    assert_eq!(hands(&g)[0], 3);
}

#[test]
fn narci_does_not_draw_for_a_creature_sacrificed() {
    let mut g = game_n(4);
    put(&mut g, 0, "Narci, Fable Singer");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let spell = hand(&mut g, 0, "Doomsday Confluence");
    act(&mut g, Action::CastX(spell, 1));
    act(&mut g, Action::Mode(0));
    run(&mut g, |g| {
        if why(g) == Some(Ask::Sacrifice) {
            Action::Pick(bear)
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(hands(&g)[0], 0);
}

#[test]
fn garnet_removes_a_lore_counter_from_each_saga_you_choose() {
    for all in [false, true] {
        let mut g = multi(4);
        let garnet = put(&mut g, 0, "Garnet, Princess of Alexandria");
        let mine = [
            put(&mut g, 0, "Binding the Old Gods"),
            put(&mut g, 0, "The Elder Dragon War"),
        ];
        let empty = put(&mut g, 0, "Binding the Old Gods");
        let theirs = put(&mut g, 1, "Binding the Old Gods");
        for s in [mine[0], mine[1], theirs] {
            g.objects[s.0 as usize].lore = 2;
        }
        declare(&mut g, garnet, 2);
        assert_eq!(to_ask(&mut g), Ask::RemoveLore);
        let offered = [mine[0], mine[1]].map(Action::Pick);
        assert_eq!(g.legal_actions(), [&offered[..], &[Action::No]].concat());
        act(&mut g, offered[1]);
        assert_eq!(g.legal_actions(), vec![offered[0], Action::No]); // each only once
        act(&mut g, if all { offered[0] } else { Action::No });
        assert_eq!(why(&g), None);
        let lore = [mine[0], mine[1], empty, theirs].map(|s| o(&g, s).lore);
        assert_eq!(lore, if all { [1, 1, 0, 2] } else { [2, 1, 0, 2] });
        assert_eq!(o(&g, garnet).counters, if all { 2 } else { 1 });
    }
}

/// Rhovanion Rampager's two abilities on a made-up creature (its Goblin Army token isn't here yet).
#[test]
fn a_made_up_rampager_grows_by_the_sacrificed_power_and_amasses_its_own() {
    for sacrifice in [true, false] {
        let mut g = multi(4);
        let mut d = CardDef::creature("Test Rampager", "{2}{B}", 3, 2, Keywords::NONE);
        let amass = W4cSmallEffect::AmassSourcePower {
            subtype: "Goblin",
            def: army_def(&g),
        };
        let grow = vec![
            Effect::MaySacrificeAnother,
            small(W4cSmallEffect::CountersForSacrificedPower),
        ];
        for (when, effects) in [(When::Attacks, grow), (When::Dies, vec![small(amass)])] {
            d.triggers.push(Trigger {
                when,
                ability: Ability::new(vec![], effects),
            });
        }
        let def = made_up(&mut g, d);
        let rampager = g.add_card(0, def, Zone::Battlefield);
        g.objects[rampager.0 as usize].since_turn = 0;
        let big = put(&mut g, 0, "Colossal Dreadmaw");
        attack(&mut g, &[(rampager, 2)], |_g| {
            if sacrifice {
                Action::Pick(big)
            } else {
                Action::No
            }
        });
        let n = if sacrifice { 6 } else { 0 };
        assert_eq!(o(&g, rampager).counters, n);
        assert_eq!(g.obj(big).zone == Zone::Graveyard, sacrifice);
        zap(&mut g, "Murder", rampager, first);
        let a = army(&g, 0);
        assert_eq!(o(&g, a).counters, 3 + n); // its power as it last existed
        assert!(g.has_subtype(a, "Goblin"));
    }
}

/// Tidings of War on a made-up sorcery.
#[test]
fn a_made_up_tidings_amasses_more_only_when_cast_from_a_graveyard() {
    let mut g = game_n(4);
    let amass = W4cSmallEffect::AmassMoreFromGraveyard {
        subtype: "Goblin",
        n: 1,
        graveyard: 3,
        def: army_def(&g),
    };
    let ability = Ability::new(vec![], vec![small(amass)]);
    let mut d = CardDef::spell("Test Tidings", "{R}", false, ability);
    d.flashback = ManaCost::parse("{3}{R}");
    let def = made_up(&mut g, d);
    let spell = g.add_card(0, def, Zone::Hand);
    cast_with(&mut g, spell, first);
    let a = army(&g, 0);
    assert_eq!(o(&g, a).counters, 1);
    assert_eq!(g.obj(spell).zone, Zone::Graveyard);

    // From the graveyard: 3, and 1 for a copy, which wasn't cast.
    untap_basics(&mut g);
    let copy = hand(&mut g, 0, "Reverberate");
    act(&mut g, Action::CastFlashback(spell));
    untap_basics(&mut g);
    act(&mut g, Action::Cast(copy));
    act(&mut g, Action::Target(obj(spell)));
    settle(&mut g);
    assert_eq!(o(&g, a).counters, 1 + 3 + 1);
    assert_eq!(g.obj(spell).zone, Zone::Exile);
}
