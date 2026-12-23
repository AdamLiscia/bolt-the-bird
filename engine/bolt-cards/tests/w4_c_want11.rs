//! Cards push 4, engine lane want11 (bolt-core game/w4c_want11.rs). Scripts in src/scripts/w4_c_want11.rs.
//! Helpers from handoff/push4/test_helpers.rs.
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

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn lib(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

/// The top card of `p`'s library.
fn top(g: &Game, p: usize) -> ObjId {
    *g.players[p].library.last().unwrap()
}

fn set_tapped(g: &mut Game, x: ObjId, tapped: bool) {
    g.objects[x.0 as usize].tapped = tapped;
}

/// The first of `want` that's legal, else the first legal action.
fn prefer(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

/// Seat 0 attacks seat `q` with `attackers` (no blocks), to the second main phase; `f` answers
/// triggers and decisions.
fn strike(g: &mut Game, attackers: &[ObjId], q: usize, mut f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    for &a in attackers {
        let attack = if g.n_players() > 2 {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, attack);
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Passes priority around until seat `p` has it (the stack is empty before that).
fn priority_to(g: &mut Game, p: usize) {
    while g.pending != Pending::Priority(p) {
        assert!(matches!(g.pending, Pending::Priority(_)), "{:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

fn activate(g: &mut Game, x: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(x, n));
    run(g, f);
}

/// A card on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count()
}

fn untap_lands(g: &mut Game, p: usize) {
    for x in g.permanents(p).collect::<Vec<_>>() {
        if g.types_of(x).land {
            set_tapped(g, x, false);
        }
    }
}

fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

fn player(q: usize) -> Target {
    Target::Player(q)
}

/// The first turn after turn 3 that's seat 0's.
fn next_of_seat0(g: &Game) -> u32 {
    g.turn + g.n_players() as u32
}

/// The seat an opponent-facing test points at: the only opponent, or seat 2 of four.
fn foe(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// Seat `p` (whose turn it is) attacks seat `q`, with `blocks` as (blocker, attacker), to its second
/// main phase; `f` answers triggers and decisions.
fn battle(
    g: &mut Game,
    p: usize,
    attackers: &[ObjId],
    q: usize,
    blocks: &[(ObjId, ObjId)],
    mut f: impl FnMut(&Game) -> Action,
) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(p));
    for &a in attackers {
        let attack = if g.n_players() > 2 {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, attack);
    }
    act(g, Action::FinishAttacks);
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => blocks
                .iter()
                .map(|&(blocker, attacker)| Action::Block { blocker, attacker })
                .find(|a| can(g, *a))
                .unwrap_or(Action::FinishBlocks),
            _ => f(g),
        };
        act(g, a);
    }
}

#[test]
fn every_lane_w4_c_want11_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_WANT11_SCRIPTED {
        supported(name);
    }
    // Parked: what each card needs.
    // Tippy-Toe, Terrific Partner: [needs:other] one extra Food per event that creates tokens (tokens are made one at a time, and the additions there are count each token)
    // Varragoth, Bloodsky Sire: [needs:keyword-trigger] boast, which is in core lane actcost2; with it the card is a script only
}

// ---- Manabarbs ----

#[test]
fn manabarbs_deals_one_for_each_land_tapped_for_mana_to_the_player_who_tapped_it() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = foe(n);
        put(&mut g, 0, "Manabarbs");
        let spell = hand(&mut g, 0, "Divination");
        act(&mut g, Action::Cast(spell));
        assert_eq!(g.players[0].life, 40, "a triggered ability, on the stack");
        settle(&mut g);
        let mut want = vec![40; n];
        want[0] = 37;
        assert_eq!(life(&g), want, "three lands");
        // An opponent on your turn: only that player.
        let bolt = hand(&mut g, q, "Lightning Bolt");
        priority_to(&mut g, q);
        act(&mut g, Action::Cast(bolt));
        run(&mut g, pick(vec![player(0)]));
        want[0] = 34;
        want[q] = 39;
        assert_eq!(life(&g), want, "{n} seats");
    }
}

#[test]
fn manabarbs_counts_lands_only_whatever_the_mana_was_for() {
    // A rock isn't a land.
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Manabarbs");
    put(&mut g, 0, "Sol Ring");
    let stone = hand(&mut g, 0, "Mind Stone");
    cast_with(&mut g, stone, first);
    assert_eq!((zone(&g, stone), life(&g)), (Zone::Battlefield, vec![40, 40]));

    // A land tapped for a Signet's cost is tapped for mana too (CR 106.12).
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Manabarbs");
    put(&mut g, 0, "Dimir Signet");
    put(&mut g, 0, "Forest");
    let strix = hand(&mut g, 0, "Baleful Strix");
    cast_with(&mut g, strix, first);
    assert_eq!((zone(&g, strix), life(&g)), (Zone::Battlefield, vec![39, 40]));

    // A land's mana ability with a cost of its own: Coffers and the two Swamps that paid for it.
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Manabarbs");
    let coffers = put(&mut g, 0, "Cabal Coffers");
    for _ in 0..2 {
        put(&mut g, 0, "Swamp");
    }
    act(&mut g, Action::Activate(coffers, 0));
    settle(&mut g);
    assert_eq!(life(&g), [37, 40]);

    // Tapped by hand, for mana that stays in the pool.
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Manabarbs");
    let forest = put(&mut g, 0, "Forest");
    g.manual_mana[0] = true;
    act(&mut g, Action::TapForMana(forest, 4));
    settle(&mut g);
    assert_eq!(life(&g), [39, 40]);

    // Without Manabarbs nothing happens.
    let mut g = game2();
    let spell = hand(&mut g, 0, "Divination");
    cast_with(&mut g, spell, first);
    assert_eq!(life(&g), [40, 40]);
}

// ---- March from the Black Gate ----

#[test]
fn march_from_the_black_gate_amasses_on_entering_and_when_an_army_attacks() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = foe(n);
        let march = hand(&mut g, 0, "March from the Black Gate");
        cast_with(&mut g, march, first);
        let army = tokens(&g, 0, "Orc Army");
        assert_eq!(army.len(), 1);
        assert_eq!(pt(&g, army[0]), (1, 1));
        let bears = put(&mut g, 0, "Grizzly Bears");
        let turn = next_of_seat0(&g);
        battle(&mut g, 0, &[bears], q, &[], first);
        assert_eq!(pt(&g, army[0]), (1, 1), "the Bears aren't an Army");
        turn_of(&mut g, turn, 0);
        battle(&mut g, 0, &[army[0]], q, &[], first);
        assert_eq!(pt(&g, army[0]), (2, 2));
        assert_eq!(tokens(&g, 0, "Orc Army").len(), 1);
        assert_eq!(g.players[q].life, 36, "2 and then 2");
    }
}

// ---- Null Elemental Blast ----

#[test]
fn null_elemental_blast_counters_a_multicolored_spell_or_destroys_a_multicolored_permanent() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = foe(n);
        put(&mut g, 0, "Sol Ring"); // {C}
        let bears = put(&mut g, 0, "Grizzly Bears");
        let strix = put(&mut g, q, "Baleful Strix");
        let blast = hand(&mut g, 0, "Null Elemental Blast");
        assert!(!can(&g, Action::CastModal(blast, 0)), "no spell");
        assert!(can(&g, Action::CastModal(blast, 1)));

        let mut one = g.clone();
        act(&mut one, Action::CastModal(blast, 1));
        let offered = object_targets(&one);
        assert!(
            offered.contains(&strix) && !offered.contains(&bears),
            "{offered:?}"
        );
        run(&mut one, pick(vec![obj(strix)]));
        assert_eq!(zone(&one, strix), Zone::Graveyard);

        // One color isn't enough.
        let mut mono = g.clone();
        let murder = hand(&mut mono, q, "Murder");
        priority_to(&mut mono, q);
        act(&mut mono, Action::Cast(murder));
        act(&mut mono, Action::Target(obj(bears)));
        priority_to(&mut mono, 0);
        assert!(!can(&mono, Action::CastModal(blast, 0)));

        let terminate = hand(&mut g, q, "Terminate");
        priority_to(&mut g, q);
        act(&mut g, Action::Cast(terminate));
        act(&mut g, Action::Target(obj(bears)));
        priority_to(&mut g, 0);
        act(&mut g, Action::CastModal(blast, 0));
        run(&mut g, pick(vec![obj(terminate)]));
        assert_eq!(
            (zone(&g, terminate), zone(&g, bears)),
            (Zone::Graveyard, Zone::Battlefield)
        );
    }
}

// ---- Nyxborn Hydra ----

#[test]
fn nyxborn_hydra_cast_as_a_creature_enters_with_x_counters() {
    let mut g = game2();
    let hydra = hand(&mut g, 0, "Nyxborn Hydra");
    act(&mut g, Action::CastX(hydra, 3));
    settle(&mut g);
    assert_eq!((pt(&g, hydra), tapped_lands(&g, 0)), ((3, 4), 4));
    let kw = g.keywords(hydra);
    assert!(kw.has(Keywords::REACH) && kw.has(Keywords::TRAMPLE) && g.types_of(hydra).creature);
}

#[test]
fn nyxborn_hydra_bestowed_asks_for_x_and_grows_with_its_counters() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let hydra = hand(&mut g, 0, "Nyxborn Hydra");
    act(&mut g, Action::CastAlternative(hydra));
    assert!(
        matches!(g.decision, Some(Decision::ChooseCastX { .. })),
        "{:?}",
        g.decision
    );
    assert!(can(&g, Action::Amount(0)) && can(&g, Action::Amount(5)));
    run(
        &mut g,
        prefer(vec![Action::Amount(4), Action::Target(obj(bears))]),
    );
    assert_eq!(g.obj(hydra).attached_to.map(|a| a.0), Some(bears));
    assert!(!g.types_of(hydra).creature, "an Aura");
    assert_eq!(tapped_lands(&g, 0), 6, "{{4}}{{G}}{{G}}");
    assert_eq!(pt(&g, bears), (6, 6));
    let kw = g.keywords(bears);
    assert!(kw.has(Keywords::REACH) && kw.has(Keywords::TRAMPLE));
    // Read as it is now.
    g.objects[hydra.0 as usize].counters = 1;
    assert_eq!(pt(&g, bears), (3, 3));
    // CR 702.103f: unattached, it's a creature again.
    untap_lands(&mut g, 0);
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, pick(vec![obj(bears)]));
    assert_eq!(zone(&g, hydra), Zone::Battlefield);
    assert!(g.types_of(hydra).creature);
    assert_eq!(pt(&g, hydra), (1, 2));
}

#[test]
fn a_bestow_cost_without_x_still_asks_nothing() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let eidolon = hand(&mut g, 0, "Ghostblade Eidolon");
    act(&mut g, Action::CastAlternative(eidolon));
    assert_eq!(g.pending, Pending::ChooseTarget(0));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!((pt(&g, bears), tapped_lands(&g, 0)), ((3, 3), 6));
}

// ---- One Ring to Rule Them All ----

#[test]
fn one_ring_to_rule_them_all_goes_through_its_three_chapters() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = foe(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let ring = hand(&mut g, 0, "One Ring to Rule Them All");
        let before: Vec<usize> = (0..n).map(|p| lib(&g, p)).collect();
        cast_with(&mut g, ring, first);
        assert_eq!(g.ring_bearer(0), Some(bears));
        for p in 0..n {
            assert_eq!(before[p] - lib(&g, p), 2, "seat {p} mills the bearer's power");
        }
        let lion = put(&mut g, 0, "Savannah Lions");
        let grizzly = put(&mut g, q, "Alpine Grizzly");
        let legend = put(&mut g, q, "Sundial, Dawn Tyrant");
        let turn = next_of_seat0(&g);
        turn_of(&mut g, turn, 0);
        assert_eq!([lion, grizzly].map(|x| zone(&g, x)), [Zone::Graveyard; 2]);
        assert_eq!(zone(&g, legend), Zone::Battlefield);
        assert_eq!(
            zone(&g, bears),
            Zone::Battlefield,
            "your Ring-bearer is legendary"
        );
        graveyard(&mut g, q, "Llanowar Elves");
        graveyard(&mut g, q, "Divination");
        graveyard(&mut g, 0, "Llanowar Elves");
        let turn = next_of_seat0(&g);
        turn_of(&mut g, turn, 0);
        let mut want = vec![40; n];
        want[q] = 38;
        assert_eq!(
            life(&g),
            want,
            "the Grizzly and the Elves in that player's own graveyard"
        );
        assert_eq!(zone(&g, ring), Zone::Graveyard, "sacrificed after III");
    }
}

#[test]
fn one_ring_to_rule_them_all_mills_nothing_without_a_ring_bearer() {
    let mut g = game2();
    let ring = hand(&mut g, 0, "One Ring to Rule Them All");
    let before = [lib(&g, 0), lib(&g, 1)];
    cast_with(&mut g, ring, first);
    assert_eq!([lib(&g, 0), lib(&g, 1)], before);
    assert_eq!(g.ring_level(0), 1);
}

// ---- Paladin Class ----

#[test]
fn paladin_class_taxes_opponents_on_your_turn_only() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = foe(n);
        put(&mut g, 0, "Paladin Class");
        let mine = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, mine, pick(vec![player(q)]));
        assert_eq!(tapped_lands(&g, 0), 1, "not your own");
        let theirs = hand(&mut g, q, "Lightning Bolt");
        priority_to(&mut g, q);
        act(&mut g, Action::Cast(theirs));
        run(&mut g, pick(vec![player(0)]));
        assert_eq!(tapped_lands(&g, q), 2, "{{1}} more");
        let again = hand(&mut g, q, "Lightning Bolt");
        let turn = 3 + q as u32;
        turn_of(&mut g, turn, q);
        cast_with(&mut g, again, pick(vec![player(0)]));
        assert_eq!(tapped_lands(&g, q), 1, "their own turn");
    }
}

#[test]
fn paladin_class_levels_up_and_gives_an_attacker_double_strike() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = foe(n);
        let class = hand(&mut g, 0, "Paladin Class");
        cast_with(&mut g, class, first);
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Grizzly Bears");
        let c = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, q, "Grizzly Bears");
        assert_eq!(pt(&g, a), (2, 2));
        assert!(!can(&g, Action::Activate(class, 1)), "level 2 first");
        activate(&mut g, class, 0, first);
        assert_eq!((pt(&g, a), pt(&g, theirs)), ((3, 3), (2, 2)));
        activate(&mut g, class, 1, first);
        assert_eq!(g.class_level(class), 3);
        let mut offered = Vec::new();
        battle(&mut g, 0, &[a, b], q, &[], |g| {
            offered.extend(object_targets(g));
            pick(vec![obj(b)])(g)
        });
        assert!(offered.contains(&a) && offered.contains(&b) && !offered.contains(&c));
        assert_eq!(g.players[q].life, 40 - 3 - 2 * 4, "{n} seats: one other attacker");
        assert_eq!(pt(&g, b), (4, 4));
    }
}

// ---- Party Thrasher ----

#[test]
fn party_thrasher_discards_exiles_two_and_lets_you_play_the_chosen_one_with_convoke() {
    let mut g = game_with(2, 0);
    let thrasher = put(&mut g, 0, "Party Thrasher");
    let shock = hand(&mut g, 0, "Shock");
    advance(&mut g, |g| (g.turn, g.step) == (5, Step::Draw));
    let divination = on_top(&mut g, 0, "Divination");
    let bolt = on_top(&mut g, 0, "Lightning Bolt");
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(0)));
    assert_eq!(g.step, Step::Main1);
    assert!(can(&g, Action::Yes) && can(&g, Action::No));

    let mut no = g.clone();
    let h = hand_len(&no, 0);
    act(&mut no, Action::No);
    run(&mut no, first);
    assert_eq!((hand_len(&no, 0), zone(&no, bolt)), (h, Zone::Library));

    let h = hand_len(&g, 0);
    let mut asked = Vec::new();
    act(&mut g, Action::Yes);
    run(&mut g, |g| {
        let p = picks(g);
        if p.contains(&bolt) {
            asked = p;
            return Action::Pick(bolt);
        }
        let plains = g.players[0].hand[0];
        prefer(vec![Action::Discard(plains), Action::Pick(plains)])(g)
    });
    assert_eq!(hand_len(&g, 0), h - 1, "a card discarded");
    asked.sort_by_key(|x| x.0);
    assert_eq!(asked, vec![divination, bolt]);
    assert_eq!([bolt, divination].map(|x| zone(&g, x)), [Zone::Exile; 2]);
    // No lands: the red Thrasher pays {R} for the exiled Bolt, not for the Shock in hand.
    assert!(can(&g, Action::Cast(bolt)) && !can(&g, Action::Cast(divination)));
    assert!(zone(&g, shock) != Zone::Hand || !can(&g, Action::Cast(shock)));
    act(&mut g, Action::Cast(bolt));
    run(&mut g, pick(vec![player(1)]));
    assert_eq!(g.players[1].life, 37);
    assert!(g.obj(thrasher).tapped, "convoked");
}

#[test]
fn party_thrashers_card_is_playable_this_turn_only() {
    let mut g = game2();
    put(&mut g, 0, "Party Thrasher");
    advance(&mut g, |g| (g.turn, g.step) == (5, Step::Draw));
    on_top(&mut g, 0, "Divination");
    let bolt = on_top(&mut g, 0, "Lightning Bolt");
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(0)));
    act(&mut g, Action::Yes);
    run(&mut g, prefer(vec![Action::Pick(bolt)]));
    assert!(can(&g, Action::Cast(bolt)));
    advance(&mut g, |g| g.turn == 6 && g.pending == Pending::Priority(0));
    assert!(!can(&g, Action::Cast(bolt)));
    assert_eq!(zone(&g, bolt), Zone::Exile);
}

// ---- Proft's Eidetic Memory ----

#[test]
fn profts_eidetic_memory_counts_the_cards_drawn_this_turn_less_one() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    turn_of(&mut g, 5, 0); // one card drawn
    let h = hand_len(&g, 0);
    let memory = hand(&mut g, 0, "Proft's Eidetic Memory");
    cast_with(&mut g, memory, first);
    assert_eq!(hand_len(&g, 0), h + 1, "it draws a card");
    let spell = hand(&mut g, 0, "Divination");
    cast_with(&mut g, spell, first);
    let full = hand_len(&g, 0);
    assert!(full > 7);
    advance(&mut g, |g| g.step == Step::BeginCombat && g.items.is_empty());
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.obj(bears).counters, 3, "four drawn");
    // No maximum hand size, and one card drawn next turn isn't more than one.
    turn_of(&mut g, 7, 0);
    assert_eq!(hand_len(&g, 0), full + 1);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.obj(bears).counters, 3);
}

// ---- Rakdos Joins Up ----

#[test]
fn rakdos_joins_up_returns_a_creature_and_answers_a_legends_death() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = foe(n);
        let dead = graveyard(&mut g, 0, "Grizzly Bears");
        let theirs = graveyard(&mut g, q, "Alpine Grizzly");
        let rakdos = hand(&mut g, 0, "Rakdos Joins Up");
        act(&mut g, Action::Cast(rakdos));
        run(&mut g, |g| {
            assert!(!object_targets(g).contains(&theirs));
            pick(vec![obj(dead)])(g)
        });
        assert_eq!((zone(&g, dead), pt(&g, dead)), (Zone::Battlefield, (4, 4)));
        // Not a legend.
        untap_lands(&mut g, 0);
        let murder = hand(&mut g, 0, "Murder");
        cast_with(&mut g, murder, pick(vec![obj(dead)]));
        assert_eq!(life(&g), vec![40; n]);
        // A legend, with its power as it last was; an opponent's doesn't count.
        let foes = put(&mut g, q, "Sundial, Dawn Tyrant");
        untap_lands(&mut g, 0);
        let murder = hand(&mut g, 0, "Murder");
        cast_with(&mut g, murder, pick(vec![obj(foes)]));
        assert_eq!(life(&g), vec![40; n]);
        let legend = put(&mut g, 0, "Sundial, Dawn Tyrant");
        g.objects[legend.0 as usize].counters = 2;
        untap_lands(&mut g, 0);
        let murder = hand(&mut g, 0, "Murder");
        cast_with(&mut g, murder, pick(vec![obj(legend), player(q)]));
        let mut want = vec![40; n];
        want[q] = 35;
        assert_eq!(life(&g), want, "{n} seats");
    }
}

#[test]
fn rakdos_joins_up_sees_a_ring_bearer_die_as_a_legend() {
    let mut g = game2();
    put(&mut g, 0, "Rakdos Joins Up");
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.ring_tempts(0);
    assert!(g.types_of(bears).legendary);
    untap_lands(&mut g, 0);
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, pick(vec![obj(bears), player(1)]));
    assert_eq!(life(&g), [40, 38]);
}

// ---- Renata, Called to the Hunt ----

#[test]
fn renatas_power_is_your_devotion_and_your_other_creatures_enter_bigger() {
    let mut g = game2();
    let renata = hand(&mut g, 0, "Renata, Called to the Hunt");
    cast_with(&mut g, renata, first);
    assert_eq!(pt(&g, renata), (2, 3), "no counter for herself");
    untap_lands(&mut g, 0);
    let warrior = hand(&mut g, 0, "Elvish Warrior");
    cast_with(&mut g, warrior, first);
    assert_eq!((pt(&g, warrior), pt(&g, renata)), ((3, 4), (4, 3)));
    turn_of(&mut g, 4, 1);
    let theirs = hand(&mut g, 1, "Grizzly Bears");
    cast_with(&mut g, theirs, first);
    assert_eq!(pt(&g, theirs), (2, 2));
}

// ---- Sapling Nursery ----

#[test]
fn sapling_nursery_has_affinity_for_forests_and_makes_treefolk() {
    let mut g = game2();
    let nursery = hand(&mut g, 0, "Sapling Nursery");
    cast_with(&mut g, nursery, first);
    assert_eq!(tapped_lands(&g, 0), 3, "{{6}}{{G}}{{G}} less five Forests");
    let land = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    let made = tokens(&g, 0, "Treefolk");
    assert_eq!(made.len(), 1);
    let tree = made[0];
    assert_eq!(
        (pt(&g, tree), g.colors_of(tree)),
        ((3, 4), [false, false, false, false, true])
    );
    assert!(g.keywords(tree).has(Keywords::REACH));
    let bears = put(&mut g, 0, "Grizzly Bears");
    let plains = named(&g, 0, "Plains")[0];
    let theirs = named(&g, 1, "Forest")[0];
    untap_lands(&mut g, 0);
    activate(&mut g, nursery, 0, first);
    assert_eq!(zone(&g, nursery), Zone::Exile);
    let hard = |g: &Game, x: ObjId| g.keywords(x).has(Keywords::INDESTRUCTIBLE);
    assert!(hard(&g, tree) && hard(&g, land));
    assert!(!hard(&g, bears) && !hard(&g, plains) && !hard(&g, theirs));
    turn_of(&mut g, 4, 1);
    assert!(!hard(&g, tree), "until end of turn");
}

// ---- Spider-Sense ----

#[test]
fn spider_sense_web_slings_for_a_tapped_creature_and_counters_an_instant() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Island");
    put(&mut g, 1, "Mountain");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    set_tapped(&mut g, bears, true);
    set_tapped(&mut g, theirs, true);
    let sense = hand(&mut g, 0, "Spider-Sense");
    assert!(!can(&g, Action::CastWith(sense, bears)), "nothing to counter");
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    priority_to(&mut g, 1);
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(player(0)));
    priority_to(&mut g, 0);
    assert!(!can(&g, Action::Cast(sense)), "{{1}}{{U}}");
    assert!(can(&g, Action::CastWith(sense, bears)));
    assert!(!can(&g, Action::CastWith(sense, lions)), "untapped");
    assert!(!can(&g, Action::CastWith(sense, theirs)));
    act(&mut g, Action::CastWith(sense, bears));
    run(&mut g, pick(vec![obj(bolt)]));
    assert_eq!((zone(&g, bears), zone(&g, bolt)), (Zone::Hand, Zone::Graveyard));
    assert_eq!((life(&g), tapped_lands(&g, 0)), (vec![40, 40], 1));
}

#[test]
fn spider_sense_counters_a_triggered_ability_but_no_creature_spell_or_activated_ability() {
    let mut g = game2();
    let sense = hand(&mut g, 0, "Spider-Sense");
    let elf = hand(&mut g, 0, "Elvish Visionary");
    act(&mut g, Action::Cast(elf));
    assert!(!can(&g, Action::Cast(sense)), "a creature spell");
    while zone(&g, elf) != Zone::Battlefield {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.items.len(), 1, "its trigger");
    priority_to(&mut g, 0);
    let h = hand_len(&g, 0);
    act(&mut g, Action::Cast(sense));
    run(&mut g, pick(vec![obj(elf)]));
    assert_eq!(hand_len(&g, 0), h - 1, "no card drawn");

    let mut g = game2();
    let sense = hand(&mut g, 0, "Spider-Sense");
    let stone = put(&mut g, 0, "Mind Stone");
    act(&mut g, Action::Activate(stone, 0));
    assert_eq!(g.items.len(), 1);
    assert!(!can(&g, Action::Cast(sense)), "an activated ability");
}

// ---- Spiteful Banditry ----

#[test]
fn spiteful_banditry_deals_x_and_makes_one_treasure_a_turn() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = foe(n);
        let mine = put(&mut g, 0, "Grizzly Bears");
        let a = put(&mut g, q, "Grizzly Bears");
        let b = put(&mut g, n - 1, "Savannah Lions");
        let big = put(&mut g, q, "Alpine Grizzly");
        g.objects[big.0 as usize].counters = 1;
        let banditry = hand(&mut g, 0, "Spiteful Banditry");
        act(&mut g, Action::CastX(banditry, 2));
        settle(&mut g);
        assert_eq!([mine, a, b].map(|x| zone(&g, x)), [Zone::Graveyard; 3]);
        assert_eq!((zone(&g, big), life(&g)), (Zone::Battlefield, vec![40; n]));
        assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
        untap_lands(&mut g, 0);
        let murder = hand(&mut g, 0, "Murder");
        cast_with(&mut g, murder, pick(vec![obj(big)]));
        assert_eq!(tokens(&g, 0, "Treasure").len(), 1, "once each turn");
        let turn = next_of_seat0(&g);
        turn_of(&mut g, turn, 0);
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, q, "Grizzly Bears");
        untap_lands(&mut g, 0);
        let murder = hand(&mut g, 0, "Murder");
        cast_with(&mut g, murder, pick(vec![obj(mine)]));
        assert_eq!(tokens(&g, 0, "Treasure").len(), 1, "your own creature");
        untap_lands(&mut g, 0);
        let murder = hand(&mut g, 0, "Murder");
        cast_with(&mut g, murder, pick(vec![obj(theirs)]));
        assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
    }
}

#[test]
fn spiteful_banditry_keeps_its_x_after_it_leaves() {
    // CR 107.3m: the trigger's X is the X the spell was cast with.
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let banditry = hand(&mut g, 0, "Spiteful Banditry");
    act(&mut g, Action::CastX(banditry, 2));
    while zone(&g, banditry) != Zone::Battlefield {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.items.len(), 1);
    g.move_card(banditry, Zone::Graveyard);
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    // Put onto the battlefield without being cast: X is 0.
    let other = put(&mut g, 1, "Savannah Lions");
    g.move_card(banditry, Zone::Battlefield);
    settle(&mut g);
    assert_eq!(zone(&g, other), Zone::Battlefield);
}

// ---- Starnheim Courser ----

#[test]
fn starnheim_courser_makes_your_artifacts_and_enchantments_cheaper() {
    let mut g = game2();
    let courser = put(&mut g, 0, "Starnheim Courser");
    assert!(g.keywords(courser).has(Keywords::FLYING));
    let stone = hand(&mut g, 0, "Mind Stone");
    cast_with(&mut g, stone, first);
    assert_eq!(tapped_lands(&g, 0), 1);
    let pacifism = hand(&mut g, 0, "Pacifism");
    cast_with(&mut g, pacifism, first);
    assert_eq!(tapped_lands(&g, 0), 2);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    set_tapped(&mut g, stone, true);
    cast_with(&mut g, bears, first);
    assert_eq!(tapped_lands(&g, 0), 4, "not a creature");
    turn_of(&mut g, 4, 1);
    let theirs = hand(&mut g, 1, "Mind Stone");
    cast_with(&mut g, theirs, first);
    assert_eq!(tapped_lands(&g, 1), 2);
}

// ---- Stinkweed Imp ----

#[test]
fn stinkweed_imp_destroys_the_creature_it_damaged_in_combat() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = foe(n);
        let big = put(&mut g, 0, "Colossal Dreadmaw");
        let imp = put(&mut g, q, "Stinkweed Imp");
        battle(&mut g, 0, &[big], q, &[(imp, big)], first);
        assert_eq!([big, imp].map(|x| zone(&g, x)), [Zone::Graveyard; 2]);
        // Damage to a player destroys nothing.
        let mut g = multi(n);
        let imp = put(&mut g, 0, "Stinkweed Imp");
        let bears = put(&mut g, q, "Grizzly Bears");
        battle(&mut g, 0, &[imp], q, &[], first);
        assert_eq!((g.players[q].life, zone(&g, bears)), (39, Zone::Battlefield));
    }
}

#[test]
fn stinkweed_imp_dredges_five() {
    let mut g = game2();
    let imp = graveyard(&mut g, 0, "Stinkweed Imp");
    let before = lib(&g, 0);
    let spell = hand(&mut g, 0, "Divination");
    act(&mut g, Action::Cast(spell));
    let mut asked = 0;
    run(&mut g, |g| {
        assert!(
            matches!(g.decision, Some(Decision::Dredge { .. })),
            "{:?}",
            g.decision
        );
        asked += 1;
        prefer(vec![Action::Pick(imp), Action::Yes])(g)
    });
    assert_eq!((asked, zone(&g, imp)), (1, Zone::Hand));
    assert_eq!(before - lib(&g, 0), 6, "five milled, then a card drawn");
}

// ---- The Key to the Vault ----

#[test]
fn the_key_to_the_vault_exiles_a_nonland_card_and_casts_it_free() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = foe(n);
        let key = put(&mut g, 0, "The Key to the Vault");
        let bears = put(&mut g, 0, "Grizzly Bears");
        activate(&mut g, key, 0, pick(vec![obj(bears)]));
        assert_eq!(
            (g.obj(key).attached_to.map(|a| a.0), tapped_lands(&g, 0)),
            (Some(bears), 3)
        );
        let deep = on_top(&mut g, 0, "Divination");
        let land = on_top(&mut g, 0, "Mountain");
        let bolt = on_top(&mut g, 0, "Lightning Bolt");
        let mut no = g.clone();
        let mut asked = Vec::new();
        battle(&mut g, 0, &[bears], q, &[], |g| {
            if picks(g).contains(&bolt) {
                asked = picks(g);
            }
            prefer(vec![
                Action::Pick(bolt),
                Action::Cast(bolt),
                Action::Target(player(q)),
            ])(g)
        });
        assert_eq!(asked, vec![bolt], "a nonland card of the top two");
        assert_eq!((g.players[q].life, zone(&g, bolt)), (40 - 2 - 3, Zone::Graveyard));
        assert_eq!(tapped_lands(&g, 0), 3, "without paying");
        assert_eq!(g.players[0].library[0], land, "the rest on the bottom");
        assert_eq!(top(&g, 0), deep);

        // None exiled: both on the bottom.
        battle(&mut no, 0, &[bears], q, &[], no_or_first);
        assert_eq!(no.players[q].life, 38);
        let bottom = &no.players[0].library[..2];
        assert!(bottom.contains(&land) && bottom.contains(&bolt));
    }
}

#[test]
fn the_key_to_the_vaults_card_stays_exiled_if_you_dont_cast_it() {
    let mut g = game2();
    let key = put(&mut g, 0, "The Key to the Vault");
    let bears = put(&mut g, 0, "Grizzly Bears");
    activate(&mut g, key, 0, pick(vec![obj(bears)]));
    let bolt = on_top(&mut g, 0, "Lightning Bolt");
    battle(&mut g, 0, &[bears], 1, &[], |g| {
        prefer(vec![Action::Pick(bolt), Action::PassPriority])(g)
    });
    assert_eq!((zone(&g, bolt), g.players[1].life), (Zone::Exile, 38));
    assert!(!can(&g, Action::Cast(bolt)), "only as the ability resolves");
}

// ---- Unable to Scream ----

#[test]
fn unable_to_scream_makes_a_toy_artifact_with_its_other_types() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let aura = hand(&mut g, 0, "Unable to Scream");
    cast_with(&mut g, aura, pick(vec![obj(angel)]));
    assert_eq!(pt(&g, angel), (0, 2));
    assert!(!g.keywords(angel).has(Keywords::FLYING));
    let t = g.types_of(angel);
    assert!(t.artifact && t.creature && !t.enchantment);
    assert!(g.has_subtype(angel, "Toy") && g.has_subtype(angel, "Angel"));
    g.move_card(aura, Zone::Graveyard);
    assert_eq!(pt(&g, angel), (4, 4));
    assert!(!g.types_of(angel).artifact && !g.has_subtype(angel, "Toy"));
}

#[test]
fn unable_to_scream_keeps_a_face_down_creature_face_down() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let hidden = on_top(&mut g, 1, "Grizzly Bears");
    let shift = hand(&mut g, 0, "Reality Shift");
    cast_with(&mut g, shift, pick(vec![obj(angel)]));
    assert!(g.obj(hidden).face_down && zone(&g, hidden) == Zone::Battlefield);
    let mut free = g.clone();
    priority_to(&mut free, 1);
    assert!(can(&free, Action::Activate(hidden, 0)), "for its mana cost");
    let aura = hand(&mut g, 0, "Unable to Scream");
    cast_with(&mut g, aura, pick(vec![obj(hidden)]));
    assert_eq!(pt(&g, hidden), (0, 2));
    let mut held = g.clone();
    priority_to(&mut held, 1);
    assert!(!can(&held, Action::Activate(hidden, 0)));
    g.move_card(aura, Zone::Graveyard);
    priority_to(&mut g, 1);
    assert!(can(&g, Action::Activate(hidden, 0)));
}

// ---- Valakut Exploration ----

#[test]
fn valakut_exploration_burns_for_the_cards_still_exiled() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Valakut Exploration");
        let divination = on_top(&mut g, 0, "Divination");
        let land = hand(&mut g, 0, "Mountain");
        act(&mut g, Action::PlayLand(land));
        settle(&mut g);
        assert_eq!(zone(&g, divination), Zone::Exile);
        assert!(can(&g, Action::Cast(divination)));

        let mut played = g.clone();
        cast_with(&mut played, divination, first);
        advance(&mut played, |g| g.turn == 4);
        assert_eq!(life(&played), vec![40; n], "none left");

        advance(&mut g, |g| g.turn == 4);
        assert_eq!(zone(&g, divination), Zone::Graveyard);
        let mut want = vec![39; n];
        want[0] = 40;
        assert_eq!(life(&g), want, "each opponent");
    }
}

#[test]
fn valakut_exploration_counts_every_card_and_does_nothing_without_one() {
    let mut g = game2();
    put(&mut g, 0, "Valakut Exploration");
    let a = on_top(&mut g, 0, "Divination");
    let b = on_top(&mut g, 0, "Grizzly Bears");
    let growth = hand(&mut g, 0, "Rampant Growth");
    let land = hand(&mut g, 0, "Mountain");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Library, Zone::Exile));
    cast_with(&mut g, growth, |g| {
        let found = picks(g);
        found.first().map_or(first(g), |&x| Action::Pick(x))
    });
    assert_eq!(g.obj(b).zone, Zone::Exile);
    let exiled = 2; // the Bears and the top card after the shuffle
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(life(&g), [40, 40 - exiled]);
    advance(&mut g, |g| g.turn == 6);
    assert_eq!(life(&g), [40, 40 - exiled], "no card exiled, no trigger");
}

// ---- Wild Magic Surge ----

#[test]
fn wild_magic_surge_replaces_the_permanent_with_one_of_its_types() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = foe(n);
        let mine = put(&mut g, 0, "Grizzly Bears");
        let angel = put(&mut g, q, "Serra Angel");
        let found = on_top(&mut g, q, "Alpine Grizzly");
        let enchantment = on_top(&mut g, q, "Exploration");
        let instant = on_top(&mut g, q, "Lightning Bolt");
        let before = lib(&g, q);
        let surge = hand(&mut g, 0, "Wild Magic Surge");
        act(&mut g, Action::Cast(surge));
        let offered = object_targets(&g);
        assert!(offered.contains(&angel) && !offered.contains(&mine));
        run(&mut g, pick(vec![obj(angel)]));
        assert_eq!(
            (zone(&g, angel), zone(&g, found)),
            (Zone::Graveyard, Zone::Battlefield)
        );
        assert_eq!(g.obj(found).controller, q);
        assert_eq!(lib(&g, q), before - 1);
        let bottom = &g.players[q].library[..2];
        assert!(bottom.contains(&enchantment) && bottom.contains(&instant));
    }
}

#[test]
fn wild_magic_surge_lets_the_controller_choose_what_a_found_aura_enchants() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Savannah Lions");
    let target = put(&mut g, 1, "Exploration");
    let pacifism = on_top(&mut g, 1, "Pacifism");
    let surge = hand(&mut g, 0, "Wild Magic Surge");
    let mut asked = false;
    act(&mut g, Action::Cast(surge));
    run(&mut g, |g| {
        if picks(g).contains(&mine) {
            assert_eq!(g.pending, Pending::Decide(1), "its controller chooses");
            assert!(picks(g).contains(&theirs));
            asked = true;
            return Action::Pick(mine);
        }
        pick(vec![obj(target)])(g)
    });
    assert!(asked);
    assert_eq!(
        (
            g.obj(pacifism).attached_to.map(|a| a.0),
            g.obj(pacifism).controller
        ),
        (Some(mine), 1)
    );

    // CR 303.4g: nothing to enchant, so it stays where it is, and nothing further is revealed.
    let mut g = game2();
    let target = put(&mut g, 1, "Exploration");
    let pacifism = on_top(&mut g, 1, "Pacifism");
    let surge = hand(&mut g, 0, "Wild Magic Surge");
    cast_with(&mut g, surge, pick(vec![obj(target)]));
    assert_eq!(
        (zone(&g, target), zone(&g, pacifism)),
        (Zone::Graveyard, Zone::Library)
    );
}

// ---- Witch-king of Angmar ----

#[test]
fn witch_king_makes_each_opponent_sacrifice_a_creature_that_hit_you() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = foe(n);
        let king = put(&mut g, 0, "Witch-king of Angmar");
        let bears = put(&mut g, q, "Grizzly Bears");
        let grizzly = put(&mut g, q, "Alpine Grizzly");
        let home = put(&mut g, q, "Savannah Lions");
        let other = put(&mut g, n - 1, "Memnite");
        let turn = 3 + q as u32;
        turn_of(&mut g, turn, q);
        let mut asked = Vec::new();
        battle(&mut g, q, &[bears, grizzly], 0, &[], |g| {
            if picks(g).contains(&bears) {
                assert_eq!(g.pending, Pending::Decide(q), "their choice");
                asked = picks(g);
            }
            prefer(vec![Action::Pick(grizzly)])(g)
        });
        asked.sort_by_key(|x| x.0);
        assert_eq!(asked, vec![bears, grizzly], "not the creature that stayed home");
        assert_eq!(
            (zone(&g, grizzly), zone(&g, bears)),
            (Zone::Graveyard, Zone::Battlefield)
        );
        assert_eq!([home, other].map(|x| zone(&g, x)), [Zone::Battlefield; 2]);
        assert_eq!(g.players[0].life, 34);
        assert_eq!(
            (g.ring_level(0), g.ring_bearer(0)),
            (1, Some(king)),
            "once for the damage"
        );
    }
}

#[test]
fn witch_king_discards_a_card_for_indestructible_and_taps() {
    let mut g = game2();
    let king = put(&mut g, 0, "Witch-king of Angmar");
    assert!(g.keywords(king).has(Keywords::FLYING));
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(king, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h - 1);
    assert!(g.obj(king).tapped && g.keywords(king).has(Keywords::INDESTRUCTIBLE));
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(king).has(Keywords::INDESTRUCTIBLE));
}

// ---- After the review of 60991afd ----

/// Names of the cards `ids`.
fn names(g: &Game, ids: &[ObjId]) -> Vec<String> {
    ids.iter().map(|&x| g.def_of(x).name.clone()).collect()
}

#[test]
fn the_key_to_the_vaults_looked_at_cards_stay_known_to_who_looks() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = foe(n);
        let key = put(&mut g, 0, "The Key to the Vault");
        let grizzly = put(&mut g, 0, "Alpine Grizzly");
        activate(&mut g, key, 0, pick(vec![obj(grizzly)]));
        for _ in 0..60 {
            on_top(&mut g, 0, "Divination"); // so a redealt land would often be one
        }
        let looked = ["Mountain", "Lightning Bolt", "Island", "Swamp"].map(|c| on_top(&mut g, 0, c));
        let mut seen = 0;
        battle(&mut g, 0, &[grizzly], q, &[], |g| {
            if picks(g).contains(&looked[1]) {
                seen += 1;
                for seed in 0..12 {
                    let mut h = g.clone();
                    h.determinize(0, seed);
                    assert_eq!(names(&h, &looked), names(g, &looked), "seed {seed}");
                    assert_eq!(h.legal_actions(), g.legal_actions(), "seed {seed}");
                }
            }
            no_or_first(g)
        });
        assert_eq!(seen, 1, "{n} seats");
    }
}

#[test]
fn wild_magic_surges_revealed_aura_stays_known_to_everyone() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = foe(n);
        let mine = put(&mut g, 0, "Grizzly Bears");
        put(&mut g, q, "Savannah Lions");
        let target = put(&mut g, q, "Exploration");
        let pacifism = on_top(&mut g, q, "Pacifism");
        let surge = hand(&mut g, 0, "Wild Magic Surge");
        let mut seen = 0;
        act(&mut g, Action::Cast(surge));
        run(&mut g, |g| {
            if !picks(g).contains(&mine) {
                return pick(vec![obj(target)])(g);
            }
            seen += 1;
            for viewer in 0..n {
                for seed in 0..12 {
                    let mut h = g.clone();
                    h.determinize(viewer, seed);
                    assert_eq!(h.def_of(pacifism).name, "Pacifism", "seat {viewer}, seed {seed}");
                    act(&mut h, Action::Pick(mine));
                    assert_eq!(h.obj(pacifism).attached_to.map(|a| a.0), Some(mine));
                }
            }
            Action::Pick(mine)
        });
        assert_eq!(seen, 1, "{n} seats");
    }
}

/// Party Thrasher's ability exiled `card` and Divination, and you chose `card`, in a game where you
/// have no lands but `creatures`.
fn thrashed(n: usize, card: &str, creatures: &[&str]) -> (Game, ObjId, Vec<ObjId>) {
    let mut g = game_with(n, 0);
    let thrasher = put(&mut g, 0, "Party Thrasher");
    let mut mine = vec![thrasher];
    mine.extend(creatures.iter().map(|c| put(&mut g, 0, c)));
    let turn = next_of_seat0(&g);
    advance(&mut g, |g| (g.turn, g.step) == (turn, Step::Draw));
    on_top(&mut g, 0, "Divination");
    let card = on_top(&mut g, 0, card);
    advance(&mut g, |g| {
        matches!(g.pending, Pending::Decide(0)) && can(g, Action::Yes)
    });
    act(&mut g, Action::Yes);
    run(&mut g, prefer(vec![Action::Pick(card)]));
    assert_eq!(zone(&g, card), Zone::Exile);
    (g, card, mine)
}

#[test]
fn party_thrasher_gives_creature_spells_no_convoke() {
    for n in [2, 4] {
        // The red Thrasher could pay {R} for the Goblin, if it were a noncreature spell.
        let (g, lackey, _) = thrashed(n, "Goblin Lackey", &[]);
        assert!(!can(&g, Action::Cast(lackey)));
        let (g, bolt, _) = thrashed(n, "Lightning Bolt", &[]);
        assert!(can(&g, Action::Cast(bolt)));
    }
}

#[test]
fn party_thrasher_a_creature_card_cast_bestowed_from_exile_has_convoke() {
    // CR 702.103b: as it's cast bestowed it becomes an Aura enchantment, not a creature spell.
    for n in [2, 4] {
        let (mut g, hydra, mine) = thrashed(n, "Nyxborn Hydra", &["Grizzly Bears", "Alpine Grizzly"]);
        assert!(!can(&g, Action::CastX(hydra, 0)), "a creature spell");
        assert!(can(&g, Action::CastAlternative(hydra)));
        act(&mut g, Action::CastAlternative(hydra));
        // {G}{G} from the two green creatures, {1} from the Thrasher.
        assert_eq!(g.legal_actions(), vec![Action::Amount(0), Action::Amount(1)]);
        act(&mut g, Action::Amount(1));
        run(&mut g, pick(vec![obj(mine[1])]));
        assert_eq!(g.obj(hydra).attached_to.map(|a| a.0), Some(mine[1]));
        assert_eq!(pt(&g, mine[1]), (3, 3));
        assert!(mine.iter().all(|&x| g.obj(x).tapped), "convoked");
    }
}

#[test]
fn party_thrasher_a_prepared_spell_is_cast_from_exile_with_convoke() {
    // CR 723.3c: the copy of a prepare spell is in exile and is cast from there; it's a sorcery,
    // whatever the card is.
    for n in [2, 4] {
        let mut g = game_with(n, 0);
        let emeritus = put(&mut g, 0, "Emeritus of Abundance // Regrowth");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let shock = graveyard(&mut g, 0, "Shock");
        g.become_prepared(emeritus);
        assert!(!can(&g, Action::CastOmen(emeritus)), "without the Thrasher");
        let thrasher = put(&mut g, 0, "Party Thrasher");
        assert!(can(&g, Action::CastOmen(emeritus)));
        act(&mut g, Action::CastOmen(emeritus));
        let mut asked = false;
        run(&mut g, |g| {
            asked |= matches!(g.decision, Some(Decision::W3cPConvoke { .. }));
            prefer(vec![
                Action::Target(obj(shock)),
                Action::Pick(bears),
                Action::Pick(thrasher),
            ])(g)
        });
        assert!(asked, "which creatures is the player's choice");
        assert_eq!(zone(&g, shock), Zone::Hand);
        assert_eq!(
            [bears, thrasher, emeritus].map(|x| g.obj(x).tapped),
            [true, true, false]
        );
    }
}

/// Four seats: seat 2 hit seat 0, who has Witch-king of Angmar, with two creatures of its own and two
/// that seat 3 controls again as the trigger waits. (The game, Witch-king, seat 2's, seat 3's.)
fn two_opponents_hit_you() -> (Game, ObjId, [ObjId; 2], [ObjId; 2]) {
    let mut g = multi(4);
    let king = put(&mut g, 0, "Witch-king of Angmar");
    let own = ["Grizzly Bears", "Alpine Grizzly"].map(|c| put(&mut g, 2, c));
    let lent = ["Savannah Lions", "Memnite"].map(|c| put(&mut g, 3, c));
    turn_of(&mut g, 5, 2);
    for x in lent {
        g.objects[x.0 as usize].controller = 2;
    }
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(2));
    for x in own.into_iter().chain(lent) {
        act(&mut g, Action::AttackPlayer(x, 0));
    }
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.players[0].life < 40 && !g.items.is_empty());
    for x in lent {
        g.objects[x.0 as usize].controller = 3;
    }
    assert_eq!(g.players[0].life, 40 - 2 - 4 - 2 - 1);
    while !matches!(g.pending, Pending::Decide(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!((g.pending, picks(&g)), (Pending::Decide(2), own.to_vec()));
    (g, king, own, lent)
}

#[test]
fn witch_king_asks_each_opponent_then_all_is_sacrificed_together() {
    let (mut g, king, own, lent) = two_opponents_hit_you();
    act(&mut g, Action::Pick(own[0]));
    assert_eq!((g.pending, picks(&g)), (Pending::Decide(3), lent.to_vec()));
    assert_eq!(zone(&g, own[0]), Zone::Battlefield, "CR 101.4: at the same time");
    act(&mut g, Action::Pick(lent[1]));
    settle(&mut g);
    let graveyard: Vec<ObjId> = own
        .into_iter()
        .chain(lent)
        .filter(|&x| zone(&g, x) == Zone::Graveyard)
        .collect();
    assert_eq!(graveyard, vec![own[0], lent[1]]);
    assert_eq!((g.ring_level(0), g.ring_bearer(0)), (1, Some(king)));
}

#[test]
fn witch_kings_round_goes_on_when_the_player_asked_concedes() {
    // The first player asked: the next one still chooses.
    let (mut g, king, _, lent) = two_opponents_hit_you();
    g.concede(2);
    assert_eq!((g.pending, picks(&g)), (Pending::Decide(3), lent.to_vec()));
    act(&mut g, Action::Pick(lent[0]));
    settle(&mut g);
    assert_eq!(lent.map(|x| zone(&g, x)), [Zone::Graveyard, Zone::Battlefield]);
    assert_eq!((g.ring_level(0), g.ring_bearer(0)), (1, Some(king)));

    // The last player asked: what the others chose is still sacrificed.
    let (mut g, king, own, _) = two_opponents_hit_you();
    act(&mut g, Action::Pick(own[1]));
    assert_eq!(g.pending, Pending::Decide(3));
    g.concede(3);
    settle(&mut g);
    assert_eq!(own.map(|x| zone(&g, x)), [Zone::Battlefield, Zone::Graveyard]);
    assert_eq!((g.ring_level(0), g.ring_bearer(0)), (1, Some(king)));
}

/// `card` cast with X = 2, copied with Lithoform Engine's last ability, both resolved.
fn copied_with_x_2(g: &mut Game, card: &str) {
    let engine = put(g, 0, "Lithoform Engine");
    let spell = hand(g, 0, card);
    act(g, Action::CastX(spell, 2));
    act(g, Action::Activate(engine, 2));
    run(g, pick(vec![obj(spell)]));
    assert_eq!(named(g, 0, card).len(), 2);
}

#[test]
#[ignore = "needs want7"]
fn spiteful_banditry_from_a_copied_spell_keeps_its_x() {
    // CR 707.10: a copy of a spell copies "the value of X"; CR 107.3m.
    for n in [2, 4] {
        let mut g = multi(n);
        let angel = put(&mut g, foe(n), "Serra Angel");
        copied_with_x_2(&mut g, "Spiteful Banditry");
        assert_eq!(zone(&g, angel), Zone::Graveyard, "2 damage from each");
    }
}

#[test]
#[ignore = "needs want7"]
fn nyxborn_hydra_from_a_copied_spell_enters_with_x_counters() {
    for n in [2, 4] {
        let mut g = multi(n);
        copied_with_x_2(&mut g, "Nyxborn Hydra");
        for hydra in named(&g, 0, "Nyxborn Hydra") {
            assert_eq!(g.obj(hydra).counters, 2);
        }
    }
}
