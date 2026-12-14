//! Wanted lane D (Spr3adsh33t's Jurassic Park dinosaurs). Helpers copied from
//! tests/unban_1214.rs.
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

fn game4() -> Game {
    game_n(4)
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

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .count()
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

/// The players offered as targets now.
fn player_targets(g: &Game) -> Vec<usize> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Player(q)) => Some(q),
            _ => None,
        })
        .collect()
}

fn decision(g: &Game) -> Decision {
    g.decision
        .clone()
        .unwrap_or_else(|| panic!("no decision: {:?}", g.pending))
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

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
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

/// Taps all of `p`'s lands except `keep` of the land named `name`.
fn only_lands(g: &mut Game, p: usize, name: &str, keep: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    let mut kept = 0;
    for x in lands {
        if g.def_of(x).name == name && kept < keep {
            kept += 1;
            continue;
        }
        g.objects[x.0 as usize].tapped = true;
    }
}

fn pool_can(g: &Game, p: usize, color: usize) -> usize {
    g.players[p].pool.iter().filter(|m| m.colors[color]).count()
}

/// Every target choice offered (as legal actions), answering each with the next of `want` (which
/// must be legal), and anything else with the first legal action.
fn answer_targets(g: &mut Game, want: Vec<Action>) -> Vec<Vec<Action>> {
    let mut offered = Vec::new();
    let mut want = want.into_iter();
    run(g, |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            offered.push(l.clone());
            if let Some(a) = want.next() {
                assert!(l.contains(&a), "{a:?} offered: {l:?}");
                return a;
            }
        }
        l[0]
    });
    offered
}

/// Untaps all of `p`'s lands (a fresh pool for the next cast).
fn untap_lands(g: &mut Game, p: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    for x in lands {
        g.objects[x.0 as usize].tapped = false;
    }
}

/// Puts player `p`'s `attackers` into combat against player `q` (from player `p`'s turn 5).
fn attack(g: &mut Game, p: usize, attackers: &[ObjId], q: usize) {
    g.start_turn(5, p);
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in attackers {
        let a = if g.n_players() == 2 {
            Action::Attack(c)
        } else {
            Action::AttackPlayer(c, q)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

fn to_main2(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main2 && matches!(g.pending, Pending::Priority(_))
    });
}

/// Player `p` casts `card` in their own first main phase of turn 5.
fn cast_on_own_turn(g: &mut Game, p: usize, card: ObjId) {
    g.start_turn(5, p);
    advance(g, |g| {
        g.step == Step::Main1 && matches!(g.pending, Pending::Priority(q) if q == p)
    });
    cast_with(g, card, first);
}

#[test]
fn every_lane_d_card_is_supported() {
    for &name in bolt_cards::scripts::WANTED_D_SCRIPTED {
        supported(name);
    }
}

#[test]
fn zetalpa_is_keywords_only() {
    supported("Zetalpa, Primal Dawn");
    let mut g = game2();
    let z = put(&mut g, 0, "Zetalpa, Primal Dawn");
    let kw = g.keywords(z);
    for k in [
        Keywords::FLYING,
        Keywords::DOUBLE_STRIKE,
        Keywords::VIGILANCE,
        Keywords::TRAMPLE,
        Keywords::INDESTRUCTIBLE,
    ] {
        assert!(kw.has(k), "{k:?}");
    }
}

#[test]
fn apex_altisaur_fights_on_entering_and_again_each_time_it_is_dealt_damage() {
    for n in [2, 4] {
        let mut g = multi(n);
        let mine = put(&mut g, 0, "Grizzly Bears");
        let bears = put(&mut g, 1, "Grizzly Bears");
        let maw = put(&mut g, n - 1, "Colossal Dreadmaw");
        let apex = hand(&mut g, 0, "Apex Altisaur");
        act(&mut g, Action::Cast(apex));
        // The entering fight takes the Bears; the enrage fight (2 damage) takes the Dreadmaw; the
        // next enrage (6 more) has nothing left and is declined or empty.
        let mut offered: Vec<Vec<Action>> = Vec::new();
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            if matches!(g.pending, Pending::ChooseTarget(_)) {
                offered.push(l.clone());
                for t in [obj(bears), obj(maw)] {
                    if l.contains(&Action::Target(t)) {
                        return Action::Target(t);
                    }
                }
                if l.contains(&Action::No) {
                    return Action::No;
                }
            }
            l[0]
        });
        assert!(
            offered[0].contains(&Action::Target(obj(bears))),
            "{n}: {offered:?}"
        );
        assert!(
            offered[0].contains(&Action::Target(obj(maw))),
            "{n}: every opponent's creature"
        );
        assert!(offered[0].contains(&Action::No), "{n}: up to one");
        assert!(
            offered
                .iter()
                .all(|o| !o.contains(&Action::Target(obj(mine))) && !o.contains(&Action::Target(obj(apex)))),
            "{n}: not a creature you control"
        );
        assert_eq!(g.obj(bears).zone, Zone::Graveyard, "{n}");
        assert_eq!(g.obj(maw).zone, Zone::Graveyard, "{n}: the enrage fight");
        assert_eq!(g.obj(mine).zone, Zone::Battlefield, "{n}");
        assert_eq!(g.obj(apex).zone, Zone::Battlefield, "{n}");
        assert_eq!(
            g.obj(apex).damage,
            8,
            "{n}: 2 from the Bears, 6 from the Dreadmaw"
        );
    }
}

#[test]
fn apex_altisaur_fight_is_the_players_choice() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let apex = hand(&mut g, 0, "Apex Altisaur");
    act(&mut g, Action::Cast(apex));
    run(&mut g, no_or_first);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield, "declined");
    assert_eq!(g.obj(apex).damage, 0, "no fight, no enrage");
}

#[test]
fn burning_suns_avatar_hits_an_opponent_and_up_to_one_creature() {
    let mut g = game4();
    let bears = put(&mut g, 2, "Grizzly Bears");
    let avatar = hand(&mut g, 0, "Burning Sun's Avatar");
    act(&mut g, Action::Cast(avatar));
    let mut players = Vec::new();
    let mut step = 0;
    run(&mut g, |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            step += 1;
            if step == 1 {
                players = player_targets(g);
                return Action::Target(Target::Player(2));
            }
            return Action::Target(obj(bears));
        }
        first(g)
    });
    assert_eq!(players, vec![1, 2, 3], "an opponent, never you");
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
}

#[test]
fn burning_suns_avatar_creature_target_is_optional() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let avatar = hand(&mut g, 0, "Burning Sun's Avatar");
    act(&mut g, Action::Cast(avatar));
    let offered = answer_targets(&mut g, vec![Action::Target(Target::Player(1)), Action::No]);
    assert!(!offered[0].contains(&Action::No), "the opponent is required");
    assert_eq!(life(&g), vec![40, 37]);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(bears).damage, 0);
}

#[test]
fn curious_altisaur_draws_for_each_dinosaur_dealing_combat_damage_to_a_player() {
    for n in [2, 4] {
        let mut g = multi(n);
        let _altisaur = put(&mut g, 0, "Curious Altisaur");
        let maw = put(&mut g, 0, "Colossal Dreadmaw");
        let giga = put(&mut g, 0, "Gigantosaurus");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let q = n - 1;
        attack(&mut g, 0, &[maw, giga, bears], q);
        let hand0 = g.players[0].hand.len();
        to_main2(&mut g);
        assert_eq!(life(&g)[q], 40 - 6 - 10 - 2, "{n}");
        assert_eq!(
            g.players[0].hand.len(),
            hand0 + 2,
            "{n}: a card per Dinosaur, none for the Bears"
        );
    }
}

#[test]
fn goring_ceratops_gives_other_creatures_double_strike_when_it_attacks() {
    for n in [2, 4] {
        let mut g = multi(n);
        let goring = put(&mut g, 0, "Goring Ceratops");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let elves = put(&mut g, 0, "Llanowar Elves");
        let theirs = put(&mut g, 1, "Llanowar Elves");
        attack(&mut g, 0, &[goring, bears], n - 1);
        to_main2(&mut g);
        assert_eq!(life(&g)[n - 1], 40 - 6 - 4, "{n}: both deal double-strike damage");
        assert!(
            g.keywords(elves).has(Keywords::DOUBLE_STRIKE),
            "{n}: every other creature you control"
        );
        assert!(
            !g.keywords(theirs).has(Keywords::DOUBLE_STRIKE),
            "{n}: not an opponent's"
        );
    }
}

#[test]
fn kinjallis_sunwing_taps_only_opponents_entering_creatures() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Kinjalli's Sunwing");
        let mine = hand(&mut g, 0, "Grizzly Bears");
        cast_with(&mut g, mine, first);
        assert_eq!(g.obj(mine).zone, Zone::Battlefield, "{n}");
        assert!(!g.obj(mine).tapped, "{n}: yours enter untapped");
        let q = n - 1;
        let theirs = hand(&mut g, q, "Grizzly Bears");
        cast_on_own_turn(&mut g, q, theirs);
        assert_eq!(g.obj(theirs).zone, Zone::Battlefield, "{n}");
        assert!(g.obj(theirs).tapped, "{n}: an opponent's enters tapped");
    }
}

#[test]
fn thrashing_brontodon_sacrifices_to_destroy_an_artifact_or_enchantment() {
    let mut g = game2();
    let bronto = put(&mut g, 0, "Thrashing Brontodon");
    let ring = put(&mut g, 1, "Sol Ring");
    let bears = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(bronto, 0));
    let offered = answer_targets(&mut g, vec![Action::Target(obj(ring))]);
    assert!(
        !offered[0].contains(&Action::Target(obj(bears))),
        "not a creature"
    );
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.obj(bronto).zone, Zone::Graveyard, "sacrificed as a cost");
}

#[test]
fn verdant_suns_avatar_gains_each_entering_creatures_toughness_itself_included() {
    let mut g = game2();
    let avatar = hand(&mut g, 0, "Verdant Sun's Avatar");
    let life0 = life(&g)[0];
    cast_with(&mut g, avatar, first);
    assert_eq!(life(&g)[0], life0 + 5, "its own toughness");
    untap_lands(&mut g, 0);
    let maw = hand(&mut g, 0, "Colossal Dreadmaw");
    cast_with(&mut g, maw, first);
    assert_eq!(life(&g)[0], life0 + 5 + 6, "another creature you control");
    let theirs = hand(&mut g, 1, "Grizzly Bears");
    cast_on_own_turn(&mut g, 1, theirs);
    assert_eq!(g.obj(theirs).zone, Zone::Battlefield);
    assert_eq!(life(&g)[0], life0 + 11, "not an opponent's creature");
}

#[test]
fn wakening_suns_avatar_cast_from_hand_destroys_all_non_dinosaurs() {
    let mut g = game4();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let maw = put(&mut g, 0, "Colossal Dreadmaw");
    let elves = put(&mut g, 1, "Llanowar Elves");
    let giga = put(&mut g, 3, "Gigantosaurus");
    let avatar = hand(&mut g, 0, "Wakening Sun's Avatar");
    cast_with(&mut g, avatar, first);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard, "yours too");
    assert_eq!(g.obj(elves).zone, Zone::Graveyard);
    assert_eq!(g.obj(maw).zone, Zone::Battlefield);
    assert_eq!(g.obj(giga).zone, Zone::Battlefield);
    assert_eq!(g.obj(avatar).zone, Zone::Battlefield);
}
