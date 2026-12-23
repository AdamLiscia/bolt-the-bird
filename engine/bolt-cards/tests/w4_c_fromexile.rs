//! Cards push 4, core lane fromexile. Scripts in src/scripts/w4_c_fromexile.rs. Helpers copied from
//! tests/w4_c_counters2.rs (core-w4-counters2).
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::LpPbWhy;
use bolt_core::game::MAX_SEATS;
use bolt_core::W4cFromexileAsk;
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

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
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

fn rad(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.t8.rad[p].0).collect()
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

/// The lane's question being asked, and whom.
fn asked(g: &Game) -> Option<(W4cFromexileAsk, usize)> {
    match g.decision {
        Some(Decision::LpPbAsk {
            why: LpPbWhy::W4cFromexilePick(ask),
            player,
            ..
        }) => Some((ask, player)),
        _ => None,
    }
}

/// Passes priority until `done`.
fn pass_until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        act(g, Action::PassPriority);
    }
}

/// Passes until someone declares blockers; what can block what.
fn blocks(g: &mut Game) -> Vec<(ObjId, ObjId)> {
    pass_until(g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Block { blocker, attacker } => Some((blocker, attacker)),
            _ => None,
        })
        .collect()
}

/// (seats, an opponent of seat 0): two players and four.
const TABLES: [(usize, usize); 2] = [(2, 1), (4, 3)];

/// Puts a card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn exiled(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Exile)
}

/// The first of `want` that's legal now, else the first legal action.
fn prefer(g: &Game, want: &[Action]) -> Action {
    let l = g.legal_actions();
    want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
}

fn kill(g: &mut Game, c: ObjId, f: impl FnMut(&Game) -> Action) {
    zap(g, "Murder", c, f);
}

/// Seat 0 casts `card` with `how` and it resolves, up to the window of a free cast.
fn to_window(g: &mut Game, how: Action) {
    act(g, how);
    let mut guard = 0;
    while !matches!(g.pending, Pending::FreeCast(_)) {
        guard += 1;
        assert!(guard < 50, "no window: {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

#[test]
fn the_cards_are_supported() {
    for name in bolt_cards::scripts::W4_C_FROMEXILE_SCRIPTED {
        supported(name);
    }
}

#[test]
fn hit_the_mother_lode_makes_treasures_once_discovering_is_done() {
    for (n, _) in TABLES {
        for take in [false, true] {
            let mut g = game_n(n);
            let bears = library(&mut g, 0, "Grizzly Bears");
            library(&mut g, 0, "Forest");
            let lode = hand(&mut g, 0, "Hit the Mother Lode");
            to_window(&mut g, Action::Cast(lode));
            assert_eq!(zone(&g, bears), Zone::Exile);
            assert!(tokens(&g, 0, "Treasure").is_empty(), "not before it's done");
            act(
                &mut g,
                if take {
                    Action::Cast(bears)
                } else {
                    Action::PassPriority
                },
            );
            let made = tokens(&g, 0, "Treasure");
            assert_eq!(made.len(), 8, "10 less 2");
            assert!(made.iter().all(|&t| o(&g, t).tapped));
            settle(&mut g);
            let there = if take { Zone::Battlefield } else { Zone::Hand };
            assert_eq!(zone(&g, bears), there);
            assert_eq!(tokens(&g, 0, "Treasure").len(), 8);
        }
    }
}

#[test]
fn excise_the_imperfect_has_its_controller_incubate_the_mana_value() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let angel = put(&mut g, q, "Serra Angel");
        zap(&mut g, "Excise the Imperfect", angel, first);
        assert_eq!(zone(&g, angel), Zone::Exile);
        let egg = tokens(&g, q, "Incubator");
        assert_eq!(egg.len(), 1);
        assert_eq!(o(&g, egg[0]).counters, 5);
        assert!(tokens(&g, 0, "Incubator").is_empty());
    }
}

#[test]
fn entrapment_maneuver_counts_the_toughness_of_the_attacker_its_controller_picks() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let maw = put(&mut g, 0, "Colossal Dreadmaw");
        let home = put(&mut g, 0, "Serra Angel");
        attack(&mut g, &[(bears, q), (maw, q)], first);
        // Seat `q` answers the attack.
        let trap = hand(&mut g, q, "Entrapment Maneuver");
        pass_until(&mut g, |g| g.pending == Pending::Priority(q));
        act(&mut g, Action::Cast(trap));
        act(&mut g, Action::Target(Target::Player(0)));
        pass_until(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
        assert_eq!(asked(&g), Some((W4cFromexileAsk::SacrificeAttacker, 0)));
        assert_eq!(g.legal_actions(), vec![Action::Pick(bears), Action::Pick(maw)]);
        act(&mut g, Action::Pick(maw));
        assert_eq!(zone(&g, maw), Zone::Graveyard);
        assert!([bears, home].iter().all(|&c| zone(&g, c) == Zone::Battlefield));
        assert_eq!(tokens(&g, q, "Soldier").len(), 6);
    }
}

#[test]
fn cait_sith_pumps_by_the_exiled_card_and_lets_you_play_it() {
    for (n, _) in TABLES {
        let mut g = game_n(n);
        let cait = put(&mut g, 0, "Cait Sith, Fortune Teller");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let angel = library(&mut g, 0, "Serra Angel");
        // The scry keeps the card.
        drive(&mut g, Step::Main2, |g| {
            prefer(g, &[Action::Target(obj(bears)), Action::No])
        });
        assert_eq!(zone(&g, angel), Zone::Exile);
        assert_eq!((g.power(bears), g.toughness(bears)), (7, 2));
        assert_eq!(g.power(cait), 3);
        assert!(can(&g, Action::Cast(angel)));
        turn_of(&mut g, 3 + n as u32, 0);
        assert!(!can(&g, Action::Cast(angel)), "that turn only");
        assert_eq!(g.power(bears), 2);
    }
}

#[test]
fn jace_mirror_mage_copies_himself_when_kicked_and_pays_for_the_card_he_reveals() {
    for (n, _) in TABLES {
        let mut g = game_n(n);
        let jace = hand(&mut g, 0, "Jace, Mirror Mage");
        act(&mut g, Action::CastKicked(jace));
        settle(&mut g);
        let copy = tokens(&g, 0, "Jace, Mirror Mage");
        assert_eq!(copy.len(), 1, "both stay: the copy isn't legendary");
        assert_eq!((o(&g, jace).loyalty, o(&g, copy[0]).loyalty), (4, 1));
        assert!(!g.types_of(copy[0]).legendary && g.types_of(jace).legendary);
        let bears = library(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Loyalty(jace, 1));
        settle(&mut g);
        assert_eq!((zone(&g, bears), o(&g, jace).loyalty), (Zone::Hand, 2));
        let angel = library(&mut g, 0, "Serra Angel");
        act(&mut g, Action::Loyalty(copy[0], 1));
        settle(&mut g);
        assert_eq!(zone(&g, angel), Zone::Hand);
        assert!(tokens(&g, 0, "Jace, Mirror Mage").is_empty(), "no loyalty left");

        let mut g = game_n(n);
        cast(&mut g, "Jace, Mirror Mage", first);
        assert!(tokens(&g, 0, "Jace, Mirror Mage").is_empty(), "not kicked");
    }
}

#[test]
fn vengeful_rebirth_deals_the_returned_cards_mana_value() {
    for (n, q) in TABLES {
        for (name, damage) in [("Serra Angel", 5), ("Forest", 0)] {
            let mut g = game_n(n);
            let card = graveyard(&mut g, 0, name);
            let before = life(&g);
            let want = vec![obj(card), Target::Player(q)];
            let spell = cast(&mut g, "Vengeful Rebirth", pick(want));
            assert_eq!((zone(&g, card), zone(&g, spell)), (Zone::Hand, Zone::Exile));
            for p in 0..n {
                let hurt = if p == q { damage } else { 0 };
                assert_eq!(g.players[p].life, before[p] - hurt);
            }
        }
    }
}

#[test]
fn grishnakh_steals_what_the_amassed_army_can_match() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let bears = put(&mut g, q, "Grizzly Bears");
        let maw = put(&mut g, q, "Colossal Dreadmaw");
        let own = put(&mut g, 0, "Llanowar Elves");
        let legend = put(&mut g, q, "Rhys the Redeemed");
        g.objects[bears.0 as usize].tapped = true;
        let mut offered = Vec::new();
        cast(&mut g, "Grishnákh, Brash Instigator", |g| {
            offered = object_targets(g);
            first(g)
        });
        assert_eq!(offered, vec![bears], "not {maw:?}, {own:?} or {legend:?}");
        let army = tokens(&g, 0, "Orc Army");
        assert_eq!((army.len(), g.power(army[0])), (1, 2));
        assert_eq!((o(&g, bears).controller, o(&g, bears).tapped), (0, false));
        turn_of(&mut g, 4, 1);
        assert_eq!(o(&g, bears).controller, q);
    }
}

#[test]
fn drachnyen_gives_the_exiled_cards_power() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let maw = put(&mut g, q, "Colossal Dreadmaw");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let sword = cast(&mut g, "Drach'Nyen", pick(vec![obj(maw)]));
        assert_eq!((zone(&g, maw), g.power(bears)), (Zone::Exile, 2));
        untap_basics(&mut g);
        activate(&mut g, sword, 0, pick(vec![obj(bears)]));
        assert_eq!((g.power(bears), g.toughness(bears)), (8, 2));

        // Nothing exiled: nothing more.
        let mut g = game_n(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let sword = cast(&mut g, "Drach'Nyen", no_or_first);
        assert_eq!(zone(&g, bears), Zone::Battlefield);
        untap_basics(&mut g);
        activate(&mut g, sword, 0, pick(vec![obj(bears)]));
        assert_eq!(g.power(bears), 2);
    }
}

#[test]
fn daxos_gains_the_mana_value_and_casts_the_card() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let daxos = put(&mut g, 0, "Daxos of Meletis");
        let (bears, maw) = (
            put(&mut g, q, "Grizzly Bears"),
            put(&mut g, q, "Colossal Dreadmaw"),
        );
        let angel = library(&mut g, q, "Serra Angel");
        let before = life(&g);
        attack(&mut g, &[(daxos, q)], first);
        let b = blocks(&mut g);
        assert!(
            b.contains(&(bears, daxos)) && !b.contains(&(maw, daxos)),
            "power 3 or greater"
        );
        drive(&mut g, Step::Main2, first);
        assert_eq!(zone(&g, angel), Zone::Exile);
        assert_eq!(g.players[0].life, before[0] + 5);
        only_basics(&mut g, 0, "Mountain"); // mana as though it were of any color
        assert!(can(&g, Action::Cast(angel)));
        act(&mut g, Action::Cast(angel));
        settle(&mut g);
        assert_eq!((zone(&g, angel), o(&g, angel).controller), (Zone::Battlefield, 0));
    }
}

/// Only `p`'s lands named `name` are untapped.
fn only_basics(g: &mut Game, p: usize, name: &str) {
    for id in g.permanents(p).collect::<Vec<_>>() {
        if g.types_of(id).land {
            let other = g.def_of(id).name != name;
            g.objects[id.0 as usize].tapped = other;
        }
    }
}

#[test]
fn colfenors_urn_returns_three_tough_creatures() {
    for (n, _) in TABLES {
        let mut g = game_n(n);
        let urn = put(&mut g, 0, "Colfenor's Urn");
        let maws: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Colossal Dreadmaw")).collect();
        let bears = put(&mut g, 0, "Grizzly Bears");
        kill(&mut g, bears, yes_or_first);
        assert_eq!(zone(&g, bears), Zone::Graveyard, "toughness 2");
        for (i, &c) in maws.iter().enumerate() {
            assert_eq!(zone(&g, urn), Zone::Battlefield, "{i} exiled");
            kill(&mut g, c, yes_or_first);
            assert_eq!(zone(&g, c), Zone::Exile);
        }
        drive(&mut g, Step::End, yes_or_first);
        assert_eq!(zone(&g, urn), Zone::Graveyard);
        assert!(maws.iter().all(|&c| zone(&g, c) == Zone::Battlefield));
    }
}

#[test]
fn colfenors_urn_waits_for_a_third_card_and_exiles_only_if_you_want() {
    for (n, _) in TABLES {
        let mut g = game_n(n);
        let urn = put(&mut g, 0, "Colfenor's Urn");
        let maws: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Colossal Dreadmaw")).collect();
        kill(&mut g, maws[0], yes_or_first);
        kill(&mut g, maws[1], yes_or_first);
        kill(&mut g, maws[2], no_or_first);
        assert_eq!(zone(&g, maws[2]), Zone::Graveyard);
        drive(&mut g, Step::End, first);
        assert_eq!(zone(&g, urn), Zone::Battlefield);
        assert_eq!(zone(&g, maws[0]), Zone::Exile);
    }
}

#[test]
fn vault_13_returns_two_and_puts_the_rest_on_the_bottom() {
    for (n, _) in TABLES {
        let mut g = game_n(n);
        let theirs: Vec<ObjId> = (0..n).map(|p| put(&mut g, p, "Serra Angel")).collect();
        let want = theirs.iter().map(|&c| obj(c)).collect();
        let vault = cast(&mut g, "Vault 13: Dweller's Journey", pick(want));
        assert!(theirs.iter().all(|&c| zone(&g, c) == Zone::Exile));
        let back = [theirs[0], theirs[1]];
        let mut cards = theirs;
        if n == 2 {
            cards.push(with_vault(&mut g, vault, 1, "Grizzly Bears")); // a third one
        }
        let before = g.players[0].life;
        let round = n as u32;
        turn_of(&mut g, 3 + round, 0);
        assert_eq!(g.players[0].life, before + 2);
        turn_with(&mut g, 3 + 2 * round, 0, |g| {
            prefer(g, &[Action::Pick(back[0]), Action::Pick(back[1])])
        });
        assert_eq!(zone(&g, vault), Zone::Graveyard);
        for &c in &cards {
            let p = o(&g, c).owner;
            if back.contains(&c) {
                assert_eq!((zone(&g, c), o(&g, c).controller), (Zone::Battlefield, p));
            } else {
                assert_eq!(g.players[p].library.first(), Some(&c), "the bottom");
            }
        }
    }
}

#[test]
fn vault_13_returns_everything_if_it_leaves() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let angel = put(&mut g, q, "Serra Angel");
        let vault = cast(&mut g, "Vault 13: Dweller's Journey", |g| {
            prefer(g, &[Action::Target(obj(angel)), Action::No])
        });
        assert_eq!(zone(&g, angel), Zone::Exile);
        zap(&mut g, "Disenchant", vault, first);
        assert_eq!((zone(&g, angel), o(&g, angel).controller), (Zone::Battlefield, q));
    }
}

#[test]
fn calix_exiles_until_your_enchantment_leaves_and_returns_enchantments() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let angel = put(&mut g, q, "Serra Angel");
        let ward = put(&mut g, 0, "Propaganda");
        let calix = cast(&mut g, "Calix, Destiny's Hand", first);
        act(&mut g, Action::Loyalty(calix, 1));
        run(&mut g, pick(vec![obj(angel), obj(ward)]));
        assert_eq!((zone(&g, angel), o(&g, calix).loyalty), (Zone::Exile, 1));
        zap(&mut g, "Disenchant", ward, first);
        assert_eq!((zone(&g, angel), o(&g, angel).controller), (Zone::Battlefield, q));

        turn_of(&mut g, 3 + n as u32, 0);
        g.objects[calix.0 as usize].loyalty = 7;
        act(&mut g, Action::Loyalty(calix, 2));
        settle(&mut g);
        assert_eq!(zone(&g, ward), Zone::Battlefield);
    }
}

#[test]
fn calix_finds_an_enchantment() {
    for (n, _) in TABLES {
        let mut g = game_n(n);
        let ward = library(&mut g, 0, "Propaganda");
        let calix = cast(&mut g, "Calix, Destiny's Hand", first);
        act(&mut g, Action::Loyalty(calix, 0));
        run(&mut g, |g| prefer(g, &[Action::Pick(ward)]));
        assert_eq!((zone(&g, ward), o(&g, calix).loyalty), (Zone::Hand, 5));
    }
}

#[test]
fn lucius_returns_when_the_chosen_creature_leaves() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let lucius = put(&mut g, 0, "Lucius the Eternal");
        let bears = put(&mut g, q, "Grizzly Bears");
        let other = put(&mut g, q, "Serra Angel");
        kill(&mut g, lucius, pick(vec![obj(bears)]));
        assert_eq!(zone(&g, lucius), Zone::Exile);
        kill(&mut g, other, first);
        assert_eq!(zone(&g, lucius), Zone::Exile, "not that one");
        kill(&mut g, bears, first);
        assert_eq!(
            (zone(&g, lucius), o(&g, lucius).controller),
            (Zone::Battlefield, 0)
        );
    }
    // Nothing to choose: he stays in the graveyard.
    for (n, _) in TABLES {
        let mut g = game_n(n);
        let lucius = put(&mut g, 0, "Lucius the Eternal");
        kill(&mut g, lucius, first);
        assert_eq!(zone(&g, lucius), Zone::Graveyard);
    }
}

#[test]
fn glorious_protector_holds_creatures_until_it_leaves() {
    for (n, _) in TABLES {
        let mut g = game_n(n);
        let (bears, elves) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Llanowar Elves"));
        let angel = put(&mut g, 0, "Serra Angel");
        let mut offered = Vec::new();
        let guard = cast(&mut g, "Glorious Protector", |g| {
            if offered.is_empty() {
                offered = g.legal_actions();
            }
            prefer(g, &[Action::Pick(bears), Action::No])
        });
        assert_eq!(
            offered,
            vec![Action::Pick(bears), Action::Pick(elves), Action::No]
        );
        assert_eq!(
            [bears, elves, angel].map(|c| zone(&g, c)),
            [Zone::Exile, Zone::Battlefield, Zone::Battlefield]
        );
        kill(&mut g, guard, first);
        assert_eq!(zone(&g, bears), Zone::Battlefield);
    }
}

#[test]
fn bell_borcas_power_is_the_greatest_mana_value_exiled_this_turn() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let bell = put(&mut g, 0, "Bell Borca, Spectral Sergeant");
        assert_eq!((g.power(bell), g.toughness(bell)), (0, 5));
        let (maw, bears) = (
            put(&mut g, q, "Colossal Dreadmaw"),
            put(&mut g, q, "Grizzly Bears"),
        );
        zap(&mut g, "Swords to Plowshares", maw, first);
        assert_eq!(g.power(bell), 6);
        zap(&mut g, "Swords to Plowshares", bears, first);
        assert_eq!(g.power(bell), 6, "the greatest");
        turn_of(&mut g, 4, 1);
        assert_eq!(g.power(bell), 0, "this turn");
        let angel = library(&mut g, 0, "Serra Angel");
        turn_of(&mut g, 3 + n as u32, 0);
        assert_eq!((zone(&g, angel), g.power(bell)), (Zone::Exile, 5));
        assert!(can(&g, Action::Cast(angel)));
    }
}

#[test]
fn wall_of_mourning_hides_a_card_for_each_opponent_and_coven_gives_one_back() {
    for (n, _) in TABLES {
        let mut g = game_n(n);
        let angels: Vec<ObjId> = (0..n - 1).map(|_| library(&mut g, 0, "Serra Angel")).collect();
        cast(&mut g, "Wall of Mourning", first);
        assert!(angels.iter().all(|&c| zone(&g, c) == Zone::Exile));
        for viewer in 0..n {
            let hidden: Vec<ObjId> = g.hidden_face_down(viewer).iter().map(|e| e.0).collect();
            assert!(
                angels.iter().all(|c| hidden.contains(c)),
                "seat {viewer} can't look"
            );
        }
        drive(&mut g, Step::End, first);
        assert!(angels.iter().all(|&c| zone(&g, c) == Zone::Exile), "no coven");
        turn_of(&mut g, 3 + n as u32, 0);
        put(&mut g, 0, "Grizzly Bears");
        put(&mut g, 0, "Colossal Dreadmaw");
        drive(&mut g, Step::End, first);
        let back = angels.iter().filter(|&&c| zone(&g, c) == Zone::Hand).count();
        assert_eq!(back, 1);
    }
}

#[test]
fn cosima_sails_counts_lands_and_returns() {
    for (n, _) in TABLES {
        let mut g = game_n(n);
        let cosima = put(&mut g, 0, "Cosima, God of the Voyage");
        let round = n as u32;
        turn_with(&mut g, 3 + round, 0, yes_or_first);
        assert_eq!(zone(&g, cosima), Zone::Exile);
        let land = hand(&mut g, 0, "Forest");
        act(&mut g, Action::PlayLand(land));
        pass_until(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
        assert_eq!(asked(&g), Some((W4cFromexileAsk::VoyageCounter, 0)));
        act(&mut g, Action::Yes);
        assert_eq!(zone(&g, cosima), Zone::Exile);
        turn_of(&mut g, 3 + 2 * round, 0);
        let land = hand(&mut g, 0, "Forest");
        act(&mut g, Action::PlayLand(land));
        let before = g.players[0].hand.len();
        run(&mut g, no_or_first);
        assert_eq!((zone(&g, cosima), o(&g, cosima).counters), (Zone::Battlefield, 1));
        assert_eq!(g.players[0].hand.len(), before + 1);
    }
}

#[test]
fn the_omenkeel_exiles_cards_and_plays_their_lands() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let boat = hand(&mut g, 0, "Cosima, God of the Voyage");
        act(&mut g, Action::CastModal(boat, 1));
        settle(&mut g);
        assert_eq!(g.def_of(boat).name, "The Omenkeel");
        g.objects[boat.0 as usize].since_turn = 0;
        let bears = library(&mut g, q, "Grizzly Bears");
        let forest = library(&mut g, q, "Forest");
        put(&mut g, 0, "Grizzly Bears");
        let crew = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::Activate(x, _) | Action::ActivateWith(x, _, _) if *x == boat))
            .expect("crew");
        act(&mut g, crew);
        settle(&mut g);
        combat(&mut g, &[(boat, q)], first);
        assert_eq!([bears, forest].map(|c| zone(&g, c)), [Zone::Exile; 2]);
        assert!(can(&g, Action::PlayLand(forest)));
        assert!(!can(&g, Action::Cast(bears)), "lands only");
        act(&mut g, Action::PlayLand(forest));
        assert_eq!(
            (zone(&g, forest), o(&g, forest).controller),
            (Zone::Battlefield, 0)
        );
    }
}

#[test]
fn valki_takes_a_creature_card_from_each_hand_and_becomes_it() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let bears = hand(&mut g, q, "Grizzly Bears");
        let angel = hand(&mut g, q, "Serra Angel");
        let bolt = hand(&mut g, q, "Lightning Bolt");
        let lone = (n > 2).then(|| hand(&mut g, 1, "Llanowar Elves"));
        let mut offered = Vec::new();
        let valki = cast(&mut g, "Valki, God of Lies", |g| {
            offered = g.legal_actions();
            prefer(g, &[Action::Pick(angel)])
        });
        assert_eq!(offered, vec![Action::Pick(bears), Action::Pick(angel)]);
        assert_eq!(
            [bears, angel, bolt].map(|c| zone(&g, c)),
            [Zone::Hand, Zone::Exile, Zone::Hand]
        );
        if let Some(c) = lone {
            assert_eq!(zone(&g, c), Zone::Exile, "one for each opponent");
        }
        untap_basics(&mut g);
        for (x, name) in [(3, "Valki, God of Lies"), (5, "Serra Angel")] {
            act(
                &mut g,
                Action::ActivateX {
                    id: valki,
                    n: 0,
                    victim: None,
                    x,
                },
            );
            settle(&mut g);
            assert_eq!(g.def_of(valki).name, name);
        }
        assert_eq!(g.power(valki), 4);
        kill(&mut g, valki, first);
        assert_eq!(zone(&g, angel), Zone::Hand);
    }
}

#[test]
fn tibalt_plays_what_he_exiled_with_any_mana() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let bears = library(&mut g, q, "Grizzly Bears");
        let mine = library(&mut g, 0, "Serra Angel");
        let tibalt = hand(&mut g, 0, "Valki, God of Lies");
        act(&mut g, Action::CastModal(tibalt, 1));
        settle(&mut g);
        assert_eq!(g.def_of(tibalt).name, "Tibalt, Cosmic Impostor");
        act(&mut g, Action::Loyalty(tibalt, 0));
        settle(&mut g);
        assert_eq!([bears, mine].map(|c| zone(&g, c)), [Zone::Exile; 2]);
        assert_eq!(o(&g, tibalt).loyalty, 7);
        // The emblem works without him.
        let rid = put(&mut g, q, "Colossal Dreadmaw");
        turn_of(&mut g, 3 + n as u32, 0);
        act(&mut g, Action::Loyalty(tibalt, 1));
        run(&mut g, pick(vec![obj(rid)]));
        g.objects[tibalt.0 as usize].loyalty = 0;
        only_basics(&mut g, 0, "Swamp");
        let list = [bears, mine];
        assert!(list.iter().all(|&c| can(&g, Action::Cast(c))));
        act(&mut g, Action::Cast(bears));
        settle(&mut g);
        assert_eq!((zone(&g, bears), o(&g, bears).controller), (Zone::Battlefield, 0));
        assert_eq!(zone(&g, tibalt), Zone::Graveyard);
        for name in ["Swamp", "Mountain", "Plains", "Island", "Forest"] {
            for id in named(&g, 0, name) {
                g.objects[id.0 as usize].tapped = false;
            }
        }
        assert!(can(&g, Action::Cast(rid)), "exiled with him too");
    }
}

#[test]
fn ulamogs_nullifier_processes_two_cards_to_counter() {
    for (n, q) in TABLES {
        for yes in [true, false] {
            let mut g = game_n(n);
            let own = exiled(&mut g, 0, "Forest");
            let (a, b) = (exiled(&mut g, q, "Forest"), exiled(&mut g, 1, "Island"));
            let maw = hand(&mut g, 0, "Colossal Dreadmaw");
            act(&mut g, Action::Cast(maw));
            let null = hand(&mut g, 0, "Ulamog's Nullifier");
            act(&mut g, Action::Cast(null));
            let mut offered = Vec::new();
            run(&mut g, |g| {
                if asked(g).is_some() && offered.is_empty() {
                    offered = g.legal_actions();
                }
                if yes {
                    prefer(g, &[Action::Target(obj(maw)), Action::Pick(a), Action::Pick(b)])
                } else {
                    no_or_first(g)
                }
            });
            assert!(!offered.contains(&Action::Pick(own)));
            let (cards, spell) = if yes {
                (Zone::Graveyard, Zone::Graveyard)
            } else {
                (Zone::Exile, Zone::Battlefield)
            };
            assert_eq!([a, b, own].map(|c| zone(&g, c)), [cards, cards, Zone::Exile]);
            assert_eq!(zone(&g, maw), spell);
        }
        // One card isn't enough.
        let mut g = game_n(n);
        let a = exiled(&mut g, q, "Forest");
        let maw = hand(&mut g, 0, "Colossal Dreadmaw");
        act(&mut g, Action::Cast(maw));
        let null = hand(&mut g, 0, "Ulamog's Nullifier");
        act(&mut g, Action::Cast(null));
        settle(&mut g);
        assert_eq!((zone(&g, a), zone(&g, maw)), (Zone::Exile, Zone::Battlefield));
    }
}

#[test]
fn void_attendant_pays_with_an_opponents_exiled_card() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let attendant = put(&mut g, 0, "Void Attendant");
        let own = exiled(&mut g, 0, "Forest");
        let pay = |c: ObjId| Action::ActivateWith(attendant, 0, c);
        assert!(!can(&g, pay(own)));
        let theirs = exiled(&mut g, q, "Forest");
        assert!(can(&g, pay(theirs)) && !can(&g, pay(own)));
        act(&mut g, pay(theirs));
        assert_eq!(zone(&g, theirs), Zone::Graveyard, "a cost");
        assert!(tokens(&g, 0, "Eldrazi Scion").is_empty());
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Eldrazi Scion").len(), 1);
        assert!(!can(&g, pay(theirs)));
    }
}

/// CR 406.4: a face-down card is chosen by its pile, at random.
#[test]
fn a_face_down_card_is_chosen_by_its_pile() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let attendant = put(&mut g, 0, "Void Attendant");
        let pile: Vec<ObjId> = (0..3).map(|_| exiled(&mut g, q, "Forest")).collect();
        for &c in &pile {
            let zcc = o(&g, c).zcc;
            g.face_down_exiled.push((c, zcc));
        }
        let ways = g
            .legal_actions()
            .into_iter()
            .filter(|a| matches!(a, Action::ActivateWith(x, _, _) if *x == attendant))
            .collect::<Vec<_>>();
        assert_eq!(ways.len(), 1, "one pile");
        act(&mut g, ways[0]);
        let gone = pile.iter().filter(|&&c| zone(&g, c) == Zone::Graveyard).count();
        assert_eq!(gone, 1);
    }
}

#[test]
fn time_reaper_puts_their_exiled_card_on_the_bottom() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let reaper = put(&mut g, 0, "Time Reaper");
        let theirs = exiled(&mut g, q, "Forest");
        let hidden = exiled(&mut g, q, "Island");
        let zcc = o(&g, hidden).zcc;
        g.face_down_exiled.push((hidden, zcc));
        exiled(&mut g, 0, "Swamp");
        if n > 2 {
            exiled(&mut g, 1, "Swamp"); // not the damaged player's
        }
        let before = g.players[0].life;
        let mut offered = Vec::new();
        combat(&mut g, &[(reaper, q)], |g| {
            offered = object_targets(g);
            first(g)
        });
        assert_eq!(offered, vec![theirs]);
        assert_eq!(g.players[q].library.first(), Some(&theirs));
        assert_eq!(g.players[0].life, before + 3);
    }
}

/// Which of `cards` are the same card in every guess `viewer` makes at what's hidden.
fn known_to(g: &Game, viewer: usize, cards: &[ObjId]) -> Vec<ObjId> {
    let mut known = cards.to_vec();
    for seed in 0..40 {
        let mut guess = g.clone();
        guess.determinize(viewer, seed);
        known.retain(|&c| guess.def_of(c).name == g.def_of(c).name);
    }
    known
}

/// CR 701.20a, 402.3: revealed cards are known to every player for as long as they stay in the hand.
#[test]
fn the_hands_valki_revealed_stay_known() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let bolt = hand(&mut g, q, "Lightning Bolt");
        let angel = hand(&mut g, q, "Serra Angel");
        let elves = hand(&mut g, q, "Llanowar Elves");
        assert!(known_to(&g, 0, &[bolt, angel, elves]).is_empty());
        cast(&mut g, "Valki, God of Lies", |g| {
            prefer(g, &[Action::Pick(elves)])
        });
        let later = hand(&mut g, q, "Colossal Dreadmaw");
        for viewer in (0..n).filter(|&v| v != q) {
            assert_eq!(known_to(&g, viewer, &[bolt, angel, later]), vec![bolt, angel]);
        }
        assert_eq!(g.w4fe_revealed(), vec![bolt, angel]);
    }
}

/// CR 610.3c: nothing is exiled once Valki has left, but the hands are revealed all the same.
#[test]
fn valki_reveals_hands_even_if_he_has_left() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let held: Vec<ObjId> = (1..n).map(|p| hand(&mut g, p, "Serra Angel")).collect();
        let more = hand(&mut g, q, "Grizzly Bears");
        let mine = hand(&mut g, 0, "Grizzly Bears");
        let valki = hand(&mut g, 0, "Valki, God of Lies");
        act(&mut g, Action::Cast(valki));
        pass_until(&mut g, |g| {
            zone(g, valki) == Zone::Battlefield && !g.items.is_empty()
        });
        kill(&mut g, valki, first);
        assert_eq!(zone(&g, valki), Zone::Graveyard);
        for &c in held.iter().chain([&more]) {
            assert_eq!(zone(&g, c), Zone::Hand);
            assert!(g.w4fe_revealed().contains(&c));
        }
        assert!(!g.w4fe_revealed().contains(&mine));
    }
}

#[test]
fn tibalts_last_ability_exiles_all_graveyards_for_three_red() {
    for (n, _) in TABLES {
        // With loyalty to spare, and with his last: then he's in a graveyard himself (CR 704.5i).
        for loyalty in [9, 8] {
            let mut g = game_n(n);
            let tibalt = hand(&mut g, 0, "Valki, God of Lies");
            act(&mut g, Action::CastModal(tibalt, 1));
            settle(&mut g);
            let dead: Vec<ObjId> = (0..n).map(|p| graveyard(&mut g, p, "Grizzly Bears")).collect();
            g.objects[tibalt.0 as usize].loyalty = loyalty;
            act(&mut g, Action::Loyalty(tibalt, 2));
            settle(&mut g);
            assert!(dead.iter().all(|&c| zone(&g, c) == Zone::Exile));
            assert!((0..n).all(|p| g.players[p].graveyard.is_empty()));
            let pool = &g.players[0].pool;
            assert_eq!(pool.len(), 3);
            assert!(pool
                .iter()
                .all(|m| m.colors == [false, false, false, true, false]));
            // Only red mana: any color will do for what he exiled.
            only_basics(&mut g, 0, "Mountain");
            assert!(dead.iter().all(|&c| can(&g, Action::Cast(c))));
            if loyalty == 8 {
                assert_eq!(zone(&g, tibalt), Zone::Exile);
                assert!(can(&g, Action::Cast(tibalt)), "his front face too");
            } else {
                assert_eq!((zone(&g, tibalt), o(&g, tibalt).loyalty), (Zone::Battlefield, 1));
            }
            let theirs = dead[n - 1];
            act(&mut g, Action::Cast(theirs));
            settle(&mut g);
            assert_eq!(
                (zone(&g, theirs), o(&g, theirs).controller),
                (Zone::Battlefield, 0)
            );
        }
    }
}

/// CR 701.47a: with several Armies, their controller chooses the one that gets the counters.
#[test]
fn amassing_with_several_armies_asks_which() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let outcast = put(&mut g, 0, "Changeling Outcast"); // 1/1, every creature type
        let entity = put(&mut g, 0, "Mirror Entity");
        plus(&mut g, entity, 5);
        let theirs = put(&mut g, q, "Changeling Outcast");
        let bears = put(&mut g, q, "Grizzly Bears");
        plus(&mut g, bears, 1);
        put(&mut g, q, "Serra Angel");
        let (mut armies, mut offered) = (Vec::new(), Vec::new());
        cast(&mut g, "Grishnákh, Brash Instigator", |g| {
            if asked(g) == Some((W4cFromexileAsk::AmassOnto, 0)) {
                armies = g.legal_actions();
                return Action::Pick(outcast);
            }
            offered = object_targets(g);
            prefer(g, &[Action::Target(obj(bears))])
        });
        assert_eq!(armies, vec![Action::Pick(outcast), Action::Pick(entity)]);
        assert!(tokens(&g, 0, "Orc Army").is_empty(), "there's an Army already");
        assert_eq!((g.power(outcast), g.power(entity)), (3, 6));
        // The one that got them is what the target is measured by: the 4/4 Angel is too big.
        assert_eq!(offered, vec![theirs, bears]);
        assert_eq!(o(&g, bears).controller, 0);
    }
}

/// CR 303.4f: the Aura's owner chooses what it enters attached to; with nothing to enchant it stays
/// in exile (CR 303.4g).
#[test]
fn vault_13_returns_an_aura_attached_by_its_owner() {
    for (n, q) in TABLES {
        for enchantable in [true, false] {
            let mut g = game_n(n);
            let bears = put(&mut g, q, "Grizzly Bears");
            let elves = put(&mut g, 0, "Llanowar Elves");
            let aura = put(&mut g, q, "Ethereal Armor");
            g.objects[aura.0 as usize].attached_to = Some((bears, o(&g, bears).zcc));
            let angel = put(&mut g, 0, "Serra Angel");
            assert_eq!(g.power(bears), 3);
            cast(
                &mut g,
                "Vault 13: Dweller's Journey",
                pick(vec![obj(angel), obj(aura)]),
            );
            assert_eq!([angel, aura].map(|c| zone(&g, c)), [Zone::Exile; 2]);
            if !enchantable {
                kill(&mut g, bears, first);
                kill(&mut g, elves, first);
            }
            let mut hosts = Vec::new();
            turn_with(&mut g, 3 + 2 * n as u32, 0, |g| {
                if let Some((W4cFromexileAsk::AuraHost, p)) = asked(g) {
                    hosts.push((p, g.legal_actions()));
                    return Action::Pick(elves);
                }
                first(g)
            });
            assert_eq!(zone(&g, angel), Zone::Battlefield);
            if enchantable {
                // The Angel enters at the same time: the Aura can't enter attached to it.
                assert_eq!(hosts, vec![(q, vec![Action::Pick(bears), Action::Pick(elves)])]);
                assert_eq!((zone(&g, aura), o(&g, aura).controller), (Zone::Battlefield, q));
                assert_eq!(o(&g, aura).attached_to, Some((elves, o(&g, elves).zcc)));
                assert_eq!((g.power(bears), g.power(elves)), (2, 2));
            } else {
                assert!(hosts.is_empty());
                assert_eq!(zone(&g, aura), Zone::Exile);
            }
        }
    }
}

/// CR 401.4: the owner of several cards put on the bottom of a library arranges them.
#[test]
fn vault_13_lets_the_owner_order_the_bottom() {
    for (n, q) in TABLES {
        for swap in [false, true] {
            let mut g = game_n(n);
            let back = [0, q].map(|p| put(&mut g, p, "Serra Angel"));
            let vault = cast(
                &mut g,
                "Vault 13: Dweller's Journey",
                pick(back.iter().map(|&c| obj(c)).collect()),
            );
            // Two more cards exiled with it, both seat q's.
            let rest = ["Grizzly Bears", "Llanowar Elves"].map(|c| with_vault(&mut g, vault, q, c));
            let mut order = rest;
            if swap {
                order.reverse();
            }
            let mut asks = Vec::new();
            turn_with(&mut g, 3 + 2 * n as u32, 0, |g| match asked(g) {
                Some((W4cFromexileAsk::BottomOrder, p)) => {
                    asks.push((p, g.legal_actions()));
                    Action::Pick(order[0])
                }
                _ => prefer(g, &back.map(Action::Pick)),
            });
            assert!(back.iter().all(|&c| zone(&g, c) == Zone::Battlefield));
            assert_eq!(asks, vec![(q, rest.map(Action::Pick).to_vec())]);
            // The last one picked is the bottom card.
            assert_eq!(g.players[q].library[..2], [order[1], order[0]]);
        }
    }
}

/// CR 614.11b: when the draw is replaced, nothing is revealed and Jace keeps his loyalty.
#[test]
fn jace_reveals_nothing_if_the_draw_is_replaced() {
    for (n, _) in TABLES {
        // Life from the Loam: dredge it, or draw after all.
        for dredge in [true, false] {
            let mut g = game_n(n);
            let jace = cast(&mut g, "Jace, Mirror Mage", first);
            let loam = graveyard(&mut g, 0, "Life from the Loam");
            let bears = library(&mut g, 0, "Grizzly Bears");
            act(&mut g, Action::Loyalty(jace, 1));
            run(&mut g, |g| {
                if dredge {
                    prefer(g, &[Action::Pick(loam)])
                } else {
                    no_or_first(g)
                }
            });
            if dredge {
                assert_eq!([loam, bears].map(|c| zone(&g, c)), [Zone::Hand, Zone::Graveyard]);
                assert_eq!(o(&g, jace).loyalty, 4);
                assert!(g.w4fe_revealed().is_empty());
            } else {
                assert_eq!([loam, bears].map(|c| zone(&g, c)), [Zone::Graveyard, Zone::Hand]);
                assert_eq!(o(&g, jace).loyalty, 2);
                assert_eq!(g.w4fe_revealed(), vec![bears]);
                assert_eq!(known_to(&g, 1, &[bears]), vec![bears]);
            }
        }
        // Two cards instead of one.
        let mut g = game_n(n);
        let jace = cast(&mut g, "Jace, Mirror Mage", first);
        put(&mut g, 0, "Teferi's Ageless Insight");
        let drawn = [0, 1].map(|_| library(&mut g, 0, "Serra Angel"));
        act(&mut g, Action::Loyalty(jace, 1));
        settle(&mut g);
        assert_eq!(drawn.map(|c| zone(&g, c)), [Zone::Hand; 2]);
        assert_eq!(o(&g, jace).loyalty, 4);
        assert!(g.w4fe_revealed().is_empty());
        // Jace is gone: the card is revealed all the same.
        let mut g = game_n(n);
        let jace = cast(&mut g, "Jace, Mirror Mage", first);
        let bears = library(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Loyalty(jace, 1));
        zap(&mut g, "Hero's Downfall", jace, first);
        assert_eq!([jace, bears].map(|c| zone(&g, c)), [Zone::Graveyard, Zone::Hand]);
        assert_eq!(g.w4fe_revealed(), vec![bears]);
    }
}

/// Cards that go through this lane's hooks do the same with and without a lane card in the game.
#[test]
fn other_cards_are_unchanged() {
    for (n, q) in TABLES {
        for lane in [false, true] {
            let mut g = multi(n);
            if lane {
                put(&mut g, q, "Void Attendant");
                put(&mut g, q, "Drach'Nyen");
            }
            assert_eq!(g.w4fe.on, lane);
            let bears = put(&mut g, q, "Grizzly Bears");
            let runner = put(&mut g, 0, "Llanowar Elves");
            assert_eq!((g.power(bears), g.power(runner)), (2, 1));
            attack(&mut g, &[(runner, q)], first);
            assert!(blocks(&mut g).contains(&(bears, runner)));
            act(&mut g, Action::FinishBlocks);
            drive(&mut g, Step::Main2, first);
            assert_eq!(g.players[q].life, 39);
            zap(&mut g, "Swords to Plowshares", bears, first);
            assert_eq!((zone(&g, bears), g.players[q].life), (Zone::Exile, 41));
            kill(&mut g, runner, first);
            assert_eq!(zone(&g, runner), Zone::Graveyard);
        }
    }
}

/// Goes on until the lane asks `ask`, answering everything before that with `f`; whom it asks.
fn to_ask(g: &mut Game, ask: W4cFromexileAsk, mut f: impl FnMut(&Game) -> Action) -> usize {
    for _ in 0..3000 {
        if let Some((_, p)) = asked(g).filter(|a| a.0 == ask) {
            return p;
        }
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    panic!("{ask:?} is never asked");
}

/// One more card exiled with `vault`.
fn with_vault(g: &mut Game, vault: ObjId, p: usize, name: &str) -> ObjId {
    let c = exiled(g, p, name);
    let zcc = o(g, vault).zcc;
    let z = o(g, c).zcc;
    g.links.push((vault, zcc, c));
    g.w4fe.exiled.push((vault, zcc, c, z));
    c
}

/// CR 800.4a: a player who leaves while they order the bottom of their library takes only their own
/// cards along; the others still go to the bottom of theirs.
#[test]
fn vault_13_goes_on_if_a_player_leaves_while_ordering_the_bottom() {
    for (n, _) in TABLES {
        let mut g = game_n(n);
        let last = n - 1;
        let back = [0, last].map(|p| put(&mut g, p, "Serra Angel"));
        let vault = cast(
            &mut g,
            "Vault 13: Dweller's Journey",
            pick(back.iter().map(|&c| obj(c)).collect()),
        );
        let theirs = ["Grizzly Bears", "Llanowar Elves"].map(|c| with_vault(&mut g, vault, 1, c));
        let more =
            (n > 2).then(|| ["Grizzly Bears", "Llanowar Elves"].map(|c| with_vault(&mut g, vault, 2, c)));
        let who = to_ask(&mut g, W4cFromexileAsk::BottomOrder, |g| {
            prefer(g, &back.map(Action::Pick))
        });
        assert_eq!(who, 1);
        g.concede(1);
        let Some(more) = more else {
            assert!(g.is_over());
            continue;
        };
        assert_eq!(theirs.map(|c| zone(&g, c)), [Zone::Left; 2]);
        assert_eq!(asked(&g), Some((W4cFromexileAsk::BottomOrder, 2)));
        assert_eq!(g.legal_actions(), more.map(Action::Pick).to_vec());
        act(&mut g, Action::Pick(more[1]));
        assert_eq!(g.players[2].library[..2], more);
        settle(&mut g);
        assert_eq!(g.pending, Pending::Priority(0));
        assert_eq!(zone(&g, vault), Zone::Graveyard);
        assert!(back.iter().all(|&c| zone(&g, c) == Zone::Battlefield));
    }
}

/// The same for the owner of a returning Aura: the other cards return all the same.
#[test]
fn vault_13_goes_on_if_the_auras_owner_leaves() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let aura = put(&mut g, q, "Ethereal Armor");
        g.objects[aura.0 as usize].attached_to = Some((bears, o(&g, bears).zcc));
        let angel = put(&mut g, 0, "Serra Angel");
        let vault = cast(
            &mut g,
            "Vault 13: Dweller's Journey",
            pick(vec![obj(angel), obj(aura)]),
        );
        let p = if n > 2 { 1 } else { 0 };
        let elves = with_vault(&mut g, vault, p, "Llanowar Elves");
        let who = to_ask(&mut g, W4cFromexileAsk::AuraHost, |g| {
            prefer(g, &[Action::Pick(angel), Action::Pick(aura)])
        });
        assert_eq!(who, q);
        g.concede(q);
        if n == 2 {
            assert!(g.is_over());
            continue;
        }
        assert_eq!(asked(&g), None);
        assert_eq!(zone(&g, aura), Zone::Left);
        assert_eq!((zone(&g, angel), o(&g, angel).controller), (Zone::Battlefield, 0));
        assert_eq!(g.players[p].library.first(), Some(&elves));
    }
}

/// Cards that leave with their owner while Vault 13's controller picks can't be picked any more.
#[test]
fn vault_13_returns_what_is_left_if_a_player_leaves_meanwhile() {
    for picked in [false, true] {
        let mut g = game_n(4);
        let angel = put(&mut g, 0, "Serra Angel");
        let maw = put(&mut g, 3, "Colossal Dreadmaw");
        let vault = cast(
            &mut g,
            "Vault 13: Dweller's Journey",
            pick(vec![obj(angel), obj(maw)]),
        );
        let bears = with_vault(&mut g, vault, 3, "Grizzly Bears");
        let who = to_ask(&mut g, W4cFromexileAsk::ReturnToBattlefield, first);
        assert_eq!((who, g.legal_actions().len()), (0, 3));
        if picked {
            act(&mut g, Action::Pick(angel));
        }
        g.concede(3);
        if !picked {
            assert_eq!(g.legal_actions(), vec![Action::Pick(angel)]);
            act(&mut g, Action::Pick(angel));
        }
        assert_eq!(asked(&g), None);
        assert_eq!(zone(&g, angel), Zone::Battlefield);
        assert_eq!([maw, bears].map(|c| zone(&g, c)), [Zone::Left; 2]);
    }
}

/// Valki goes on to the next hand; two cards can't be processed any more once one of them is gone.
#[test]
fn other_choices_go_on_without_the_cards_of_a_player_who_leaves() {
    let mut g = game_n(4);
    let theirs = ["Grizzly Bears", "Serra Angel"].map(|c| hand(&mut g, 1, c));
    let elves = hand(&mut g, 3, "Llanowar Elves");
    let valki = hand(&mut g, 0, "Valki, God of Lies");
    act(&mut g, Action::Cast(valki));
    assert_eq!(to_ask(&mut g, W4cFromexileAsk::ExileFromHand, first), 0);
    assert_eq!(g.legal_actions(), theirs.map(Action::Pick).to_vec());
    g.concede(1);
    assert_eq!(asked(&g), None);
    assert_eq!(zone(&g, elves), Zone::Exile);

    let mut g = game_n(4);
    let (gone, stays) = (exiled(&mut g, 3, "Forest"), exiled(&mut g, 1, "Island"));
    let maw = hand(&mut g, 0, "Colossal Dreadmaw");
    act(&mut g, Action::Cast(maw));
    let null = hand(&mut g, 0, "Ulamog's Nullifier");
    act(&mut g, Action::Cast(null));
    let maw_first = |g: &Game| prefer(g, &[Action::Target(obj(maw))]);
    assert_eq!(to_ask(&mut g, W4cFromexileAsk::Process, maw_first), 0);
    act(&mut g, Action::Pick(stays));
    g.concede(3);
    assert_eq!(asked(&g), None);
    settle(&mut g);
    assert_eq!([gone, stays].map(|c| zone(&g, c)), [Zone::Left, Zone::Exile]);
    assert_eq!(zone(&g, maw), Zone::Battlefield, "not countered");
}

/// CR 607.2a: Vault 13 returns only what it exiled itself. What Calix exiled until it leaves comes back
/// when it does.
#[test]
fn vault_13_leaves_what_calix_exiled_to_calix() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let back = [0, q].map(|p| put(&mut g, p, "Serra Angel"));
        let vault = cast(
            &mut g,
            "Vault 13: Dweller's Journey",
            pick(back.iter().map(|&c| obj(c)).collect()),
        );
        let maw = put(&mut g, q, "Colossal Dreadmaw");
        let calix = cast(&mut g, "Calix, Destiny's Hand", first);
        act(&mut g, Action::Loyalty(calix, 1));
        run(&mut g, pick(vec![obj(maw), obj(vault)]));
        assert_eq!(zone(&g, maw), Zone::Exile);
        let mut asks = 0;
        turn_with(&mut g, 3 + 2 * n as u32, 0, |g| {
            asks += u32::from(asked(g).is_some());
            prefer(g, &back.map(Action::Pick))
        });
        assert_eq!(asks, 0, "just two cards: both return");
        assert!(back.iter().all(|&c| zone(&g, c) == Zone::Battlefield));
        assert_eq!(zone(&g, vault), Zone::Graveyard);
        assert_eq!((zone(&g, maw), o(&g, maw).controller), (Zone::Battlefield, q));
    }
}

/// CR 303.4f: an Aura that enchants a player returns too, attached to the player its owner chooses. It
/// doesn't target, so hexproof doesn't matter.
#[test]
fn vault_13_returns_an_aura_that_enchants_a_player() {
    for (n, q) in TABLES {
        for (name, everyone) in [("Paradox Haze", true), ("Tenuous Truce", false)] {
            let mut g = game_n(n);
            put(&mut g, 0, "Crystal Barricade"); // you have hexproof
            let haze = put(&mut g, q, name);
            g.objects[haze.0 as usize].enchanted_player = Some(0);
            let angel = put(&mut g, 0, "Serra Angel");
            cast(
                &mut g,
                "Vault 13: Dweller's Journey",
                pick(vec![obj(angel), obj(haze)]),
            );
            assert_eq!([angel, haze].map(|c| zone(&g, c)), [Zone::Exile; 2]);
            let who = to_ask(&mut g, W4cFromexileAsk::AuraHost, first);
            assert_eq!(who, q);
            let players = (0..n).filter(|&p| everyone || p != q);
            assert_eq!(
                g.legal_actions(),
                players.map(Action::ChoosePlayer).collect::<Vec<_>>()
            );
            act(&mut g, Action::ChoosePlayer(0));
            assert_eq!([angel, haze].map(|c| zone(&g, c)), [Zone::Battlefield; 2]);
            settle(&mut g);
            assert_eq!((zone(&g, haze), o(&g, haze).controller), (Zone::Battlefield, q));
            assert_eq!(o(&g, haze).enchanted_player, Some(0));
        }
    }
}

/// CR 800.4a: a player who leaves while they could cast the discovered card gets no Treasures, and the
/// window closes: the next one is the next player's own.
#[test]
fn hit_the_mother_lode_makes_nothing_for_a_player_who_left() {
    for (n, _) in TABLES {
        let mut g = game_n(n);
        let bears = library(&mut g, 0, "Grizzly Bears");
        let lode = hand(&mut g, 0, "Hit the Mother Lode");
        to_window(&mut g, Action::Cast(lode));
        g.concede(0);
        if n == 2 {
            assert!(g.is_over());
            continue;
        }
        assert_eq!(zone(&g, bears), Zone::Left);
        assert!(g.free_casts.is_empty());
        turn_of(&mut g, 4, 1);
        // An ordinary spell opens no window.
        let elves = hand(&mut g, 1, "Llanowar Elves");
        act(&mut g, Action::Cast(elves));
        settle(&mut g);
        assert_eq!(zone(&g, elves), Zone::Battlefield);
        let maw = library(&mut g, 1, "Colossal Dreadmaw");
        let lode = hand(&mut g, 1, "Hit the Mother Lode");
        to_window(&mut g, Action::Cast(lode));
        assert_eq!(g.pending, Pending::FreeCast(1));
        act(&mut g, Action::PassPriority);
        settle(&mut g);
        assert_eq!(zone(&g, maw), Zone::Hand);
        assert_eq!(tokens(&g, 1, "Treasure").len(), 4);
        assert!((0..n)
            .filter(|&p| p != 1)
            .all(|p| tokens(&g, p, "Treasure").is_empty()));
    }
}

/// CR 800.4d: a stolen Lucius's promise is over once the player it was made to has left. Someone else's
/// leaving is only the chosen creature leaving the battlefield.
#[test]
fn lucius_stays_in_exile_for_a_player_who_left() {
    for (n, q) in TABLES {
        for leaves in [false, true] {
            let mut g = game_n(n);
            let lucius = put(&mut g, 0, "Lucius the Eternal");
            g.objects[lucius.0 as usize].controller = q;
            let bears = put(&mut g, if n > 2 { 1 } else { 0 }, "Grizzly Bears");
            kill(&mut g, lucius, pick(vec![obj(bears)]));
            assert_eq!(zone(&g, lucius), Zone::Exile);
            if leaves {
                g.concede(q);
                if n == 2 {
                    assert!(g.is_over());
                    continue;
                }
            }
            kill(&mut g, bears, first);
            let there = if leaves { Zone::Exile } else { Zone::Battlefield };
            assert_eq!((zone(&g, lucius), o(&g, lucius).controller), (there, 0));
        }
    }
    let mut g = game_n(4);
    let lucius = put(&mut g, 0, "Lucius the Eternal");
    let bears = put(&mut g, 3, "Grizzly Bears");
    kill(&mut g, lucius, pick(vec![obj(bears)]));
    g.concede(3);
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Left);
    assert_eq!(
        (zone(&g, lucius), o(&g, lucius).controller),
        (Zone::Battlefield, 0)
    );
}

/// "As it's put into exile": what the card is there, however soon it's back as something else; 0 face
/// down (CR 406.3).
#[test]
fn bell_borca_notes_the_card_as_it_is_exiled() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let bell = put(&mut g, 0, "Bell Borca, Spectral Sergeant");
        let maw = put(&mut g, q, "Colossal Dreadmaw");
        let like_maw = |g: &Game| prefer(g, &[Action::Pick(maw)]);
        let copy = cast(&mut g, "Clever Impersonator", like_maw);
        assert_eq!(g.def_of(copy).name, "Colossal Dreadmaw");
        zap(&mut g, "Cloudshift", copy, like_maw);
        assert_eq!(g.def_of(copy).name, "Colossal Dreadmaw");
        assert_eq!(g.power(bell), 4, "Clever Impersonator's");

        let mut g = game_n(n);
        let bell = put(&mut g, 0, "Bell Borca, Spectral Sergeant");
        library(&mut g, 0, "Serra Angel");
        cast(&mut g, "Wall of Mourning", first);
        assert_eq!(g.power(bell), 0, "face down");
    }
}

/// CR 603.10a: what it was as it left the battlefield. A crewed Vehicle was a creature, a God without
/// the devotion wasn't.
#[test]
fn colfenors_urn_looks_at_what_was_a_creature() {
    for (n, _) in TABLES {
        for crewed in [true, false] {
            let mut g = game_n(n);
            put(&mut g, 0, "Colfenor's Urn");
            let ship = put(&mut g, 0, "Skysovereign, Consul Flagship");
            if crewed {
                put(&mut g, 0, "Colossal Dreadmaw");
                let crew = g
                    .legal_actions()
                    .into_iter()
                    .find(
                        |a| matches!(a, Action::Activate(x, _) | Action::ActivateWith(x, _, _) if *x == ship),
                    )
                    .expect("crew");
                act(&mut g, crew);
                run(&mut g, first);
            }
            assert_eq!((g.types_of(ship).creature, g.toughness(ship)), (crewed, 5));
            zap(&mut g, "Disenchant", ship, yes_or_first);
            let there = if crewed { Zone::Exile } else { Zone::Graveyard };
            assert_eq!(zone(&g, ship), there);
        }
        // The legend rule puts one of two Gods into the graveyard.
        let mut g = game_n(n);
        put(&mut g, 0, "Colfenor's Urn");
        let gods = [0, 1].map(|_| put(&mut g, 0, "Klothys, God of Destiny"));
        assert!(!g.types_of(gods[0]).creature);
        cast(&mut g, "Llanowar Elves", yes_or_first);
        let mut there = gods.map(|c| zone(&g, c));
        there.sort_by_key(|&z| z == Zone::Graveyard);
        assert_eq!(there, [Zone::Battlefield, Zone::Graveyard]);
    }
}

/// CR 603.10a: the Urn sees the creatures that leave together with it, whichever the engine moves first.
#[test]
fn colfenors_urn_sees_what_dies_with_it() {
    for (n, _) in TABLES {
        for urn_first in [true, false] {
            let mut g = game_n(n);
            let mut names = ["Colfenor's Urn", "Colossal Dreadmaw"];
            if !urn_first {
                names.reverse();
            }
            let both = names.map(|c| put(&mut g, 0, c));
            let bears = put(&mut g, 0, "Grizzly Bears");
            let (urn, maw) = if urn_first {
                (both[0], both[1])
            } else {
                (both[1], both[0])
            };
            cast(&mut g, "Akroma's Vengeance", yes_or_first);
            assert_eq!(
                [urn, maw, bears].map(|c| zone(&g, c)),
                [Zone::Graveyard, Zone::Exile, Zone::Graveyard]
            );
        }
    }
}

#[test]
fn glorious_protector_can_be_foretold() {
    for (n, _) in TABLES {
        let mut g = game_n(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let angel = hand(&mut g, 0, "Glorious Protector");
        let foretell = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::Activate(x, _) if *x == angel))
            .expect("foretell");
        act(&mut g, foretell);
        assert_eq!(zone(&g, angel), Zone::Exile);
        assert!((1..n).all(|q| g.hidden_face_down(q).iter().any(|e| e.0 == angel)));
        assert!(!can(&g, Action::Cast(angel)), "not this turn");
        turn_of(&mut g, 3 + n as u32, 0);
        // {2}{W}: three lands are enough, two aren't.
        only_basics(&mut g, 0, "Plains");
        let plains = named(&g, 0, "Plains");
        for &land in &plains[2..] {
            g.objects[land.0 as usize].tapped = true;
        }
        assert!(!can(&g, Action::Cast(angel)));
        g.objects[plains[2].0 as usize].tapped = false;
        act(&mut g, Action::Cast(angel));
        run(&mut g, |g| prefer(g, &[Action::Pick(bears)]));
        assert_eq!(
            [angel, bears].map(|c| zone(&g, c)),
            [Zone::Battlefield, Zone::Exile]
        );
    }
}

#[test]
fn devoid_cards_have_no_color() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let attendant = put(&mut g, 0, "Void Attendant");
        let null = hand(&mut g, q, "Ulamog's Nullifier");
        let elves = put(&mut g, 0, "Llanowar Elves");
        assert_eq!([attendant, null].map(|c| g.colors_of(c)), [[false; 5]; 2]);
        assert_ne!(g.colors_of(elves), [false; 5]);
    }
}
