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
    Action, CommanderOptions, Decision, Event, Game, Keywords, LpPbWhy, ObjId, Pending, SecretChoice, Step,
    Target, Zone,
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
    assert!(g.keywords(army).contains(Keywords::FLYING));
    assert!(!g.keywords(skylord).contains(Keywords::FLYING)); // a Zombie, no token
    g.objects[army.0 as usize].controller = 2;
    assert!(!g.keywords(army).contains(Keywords::FLYING));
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
    assert!(g.types_of(dalek[0]).artifact && g.keywords(dalek[0]).contains(Keywords::MENACE));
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
    assert!(g.keywords(dragon[0]).contains(Keywords::FLYING));
    assert_eq!(g.obj(saga).zone, Zone::Graveyard);
    assert_eq!(g.obj(bear).zone, Zone::Battlefield); // chapter I was skipped
    assert_eq!(life(&g), vec![40; 4]);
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

#[test]
fn the_toymakers_guesser_leaving_ends_the_guess() {
    let (mut g, trap) = trap();
    act(&mut g, Action::Mode(3));
    act(&mut g, Action::ChoosePlayer(2));
    g.concede(2);
    assert!(!g.is_over());
    assert_eq!(why(&g), None);
    assert!(g.mpmd.vote.is_none());
    assert_eq!(g.obj(trap).zone, Zone::Battlefield);
    assert_eq!((g.players[1].life, g.players[3].life), (40, 40));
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

#[test]
fn the_seventh_doctors_guesser_leaving_means_no_wrong_guess() {
    let (mut g, _, cards) = doctor(&["Colossal Dreadmaw"]);
    to_ask(&mut g);
    act(&mut g, Action::Pick(cards[0]));
    g.concede(2);
    assert_eq!((g.pending, why(&g)), (Pending::Decide(0), Some(Ask::CastGuessed)));
    assert!(g.mpmd.vote.is_none());
    assert_eq!(g.legal_actions(), vec![Action::No]);
    act(&mut g, Action::No);
    assert_eq!(clues(&g), 1);
}
