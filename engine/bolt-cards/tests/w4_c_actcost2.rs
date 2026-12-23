//! Cards push 4, core lane actcost2: more cards with unusual activation costs.
//! Scripts in src/scripts/w4_c_actcost2.rs; the engine piece is bolt-core/src/game/w4c_actcost2.rs.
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
use common::act;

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

fn ob(g: &Game, id: ObjId) -> &bolt_core::game::Object {
    &g.objects[id.0 as usize]
}

/// Gives these answers in order, each as soon as it's legal; the first legal one meanwhile.
fn seq(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    let mut want: std::collections::VecDeque<Action> = want.into();
    move |g: &Game| {
        let l = g.legal_actions();
        match want.front() {
            Some(a) if l.contains(a) => want.pop_front().unwrap(),
            _ => l[0],
        }
    }
}

/// Activates ability `n` of `id`, naming `first` if the cost has objects, answers, and resolves it.
fn use_ability(g: &mut Game, id: ObjId, n: usize, first: Option<ObjId>, answers: Vec<Action>) {
    act(
        g,
        match first {
            Some(x) => Action::ActivateWith(id, n, x),
            None => Action::Activate(id, n),
        },
    );
    run(g, seq(answers));
}

/// What's offered to pay the first part of ability `n` of `id`.
fn offered(g: &Game, id: ObjId, n: usize) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::ActivateWith(i, k, x) if (i, k) == (id, n) => Some(x),
            _ => None,
        })
        .collect()
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn at(g: &Game, id: ObjId) -> Zone {
    ob(g, id).zone
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

/// Seat 0 attacks seat `q` with these creatures; stops with the attack triggers waiting.
fn attack(g: &mut Game, q: usize, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    for &a in attackers {
        act(
            g,
            if g.n_players() > 2 {
                Action::AttackPlayer(a, q)
            } else {
                Action::Attack(a)
            },
        );
    }
    act(g, Action::FinishAttacks);
}

/// Seat 0 with priority on someone else's turn.
fn others_turn(g: &mut Game) {
    advance(g, |g| g.active != 0 && g.pending == Pending::Priority(0));
}

/// The Xs ability `n` of `id` can be activated with now.
fn xs(g: &Game, id: ObjId, n: usize) -> Vec<u8> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::ActivateX { id: i, n: k, x, .. } if (i, k) == (id, n) => Some(x),
            _ => None,
        })
        .collect()
}

/// Activates ability `n` of `id` with this X; what the cost takes is asked next.
fn start_x(g: &mut Game, id: ObjId, n: usize, x: u8) {
    let victim = None;
    act(g, Action::ActivateX { id, n, victim, x });
}

/// The objects offered by the question being asked.
fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

fn sorted(mut v: Vec<ObjId>) -> Vec<ObjId> {
    v.sort_by_key(|x| x.0);
    v
}

fn target(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

const SEAT2: Action = Action::Target(Target::Player(2));

#[test]
fn every_lane_w4_c_actcost2_card_is_supported() {
    // Sunken Palace: [needs:other] "when you spend this mana to cast a spell or activate an ability, copy
    // that spell or ability": floating mana with a rider is lane mana's piece (a new `W4cManaRider`), and
    // its riders see only spells so far. The cost itself is a part with n: 7.
    // Thopter Foundry: [needs:token=1/1 blue Thopter artifact creature with flying] lane tokens has it as
    // "thopter_1_1_blue_artifact_flying"; the cost is `What { nontoken: true, ..What::ARTIFACT }`.
    // Metalwork Colossus: [needs:cost] lane reduce (core-w4-reduce): "costs {X} less to cast, where X is
    // the total mana value of noncreature artifacts you control". Its own cost is a part with n: 2.
    // Halo Fountain: [needs:token=1/1 green and white Citizen] lane tokens (core-w4-tokens). Its costs are
    // `Verb::Untap` parts, n: 1, 2 and 15.
    // Glass-Cast Heart: [needs:token=1/1 white and black Vampire with lifelink] lane tokens. Its costs are
    // a Blood part (n: 1 and 13) and `sacrifice_self`.
    // Moxite Refinery: [needs:counters] lane counters2 (core-w4-counters2): "Remove X counters from an
    // artifact or creature you control", X chosen on activation and the kinds chosen by the player.
    for &name in bolt_cards::scripts::W4_C_ACTCOST2_SCRIPTED {
        supported(name);
    }
}

#[test]
fn hostile_desert_exiles_a_land_card_to_become_a_creature() {
    let mut g = game2();
    let desert = put(&mut g, 0, "Hostile Desert");
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 1, "Forest");
    assert!(
        offered(&g, desert, 0).is_empty(),
        "no land card in your graveyard"
    );
    let forest = graveyard(&mut g, 0, "Forest");
    assert_eq!(offered(&g, desert, 0), vec![forest]);
    use_ability(&mut g, desert, 0, Some(forest), vec![]);
    assert_eq!(at(&g, forest), Zone::Exile);
    assert_eq!(pt(&g, desert), (3, 4));
    let t = g.types_of(desert);
    assert!(t.land && t.creature && g.has_subtype(desert, "Elemental"));
    turn_of(&mut g, 4, 1);
    assert!(!g.types_of(desert).creature, "until end of turn");
}

#[test]
fn knight_of_the_last_breath_takes_nontoken_creatures() {
    let mut g = game2();
    let knight = put(&mut g, 0, "Knight of the Last Breath");
    assert!(offered(&g, knight, 0).is_empty(), "another creature");
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Grizzly Bears");
    assert_eq!(offered(&g, knight, 0), vec![bears]);
    use_ability(&mut g, knight, 0, Some(bears), vec![]);
    assert_eq!(at(&g, bears), Zone::Graveyard);
    let spirits = tokens(&g, 0, "Spirit");
    assert_eq!(spirits.len(), 1);
    assert_eq!(pt(&g, spirits[0]), (1, 1));
    assert!(g.keywords(spirits[0]).has(Keywords::FLYING));
    assert_eq!(g.colors_of(spirits[0]), [true, false, true, false, false]);
    assert!(offered(&g, knight, 0).is_empty(), "the Spirit is a token");
    // Afterlife 3 (CR 702.135a).
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, seq(vec![target(knight)]));
    assert_eq!(at(&g, knight), Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Spirit").len(), 4);
}

#[test]
fn spark_reaper_takes_a_creature_or_a_planeswalker() {
    let mut g = game2();
    let reaper = put(&mut g, 0, "Spark Reaper");
    let jace = put(&mut g, 0, "Jace Beleren");
    g.objects[jace.0 as usize].loyalty = 3;
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Sol Ring");
    assert_eq!(sorted(offered(&g, reaper, 0)), vec![reaper, jace, bears]);
    let (cards, before) = (hand_len(&g, 0), life(&g)[0]);
    use_ability(&mut g, reaper, 0, Some(jace), vec![]);
    assert_eq!(at(&g, jace), Zone::Graveyard);
    assert_eq!((hand_len(&g, 0), life(&g)[0]), (cards + 1, before + 1));
    // It may take itself.
    use_ability(&mut g, reaper, 0, Some(reaper), vec![]);
    assert_eq!(at(&g, reaper), Zone::Graveyard);
    assert_eq!((hand_len(&g, 0), life(&g)[0]), (cards + 2, before + 2));
}

#[test]
fn reclamation_specialist_needs_both_card_types() {
    let mut g = game2();
    let borg = put(&mut g, 0, "Reclamation Specialist");
    put(&mut g, 0, "Sol Ring");
    put(&mut g, 0, "Grizzly Bears");
    let memnite = put(&mut g, 0, "Memnite");
    assert_eq!(
        sorted(offered(&g, borg, 0)),
        vec![borg, memnite],
        "not the Ring or the Bears"
    );
    let cards = hand_len(&g, 0);
    use_ability(&mut g, borg, 0, Some(memnite), vec![]);
    assert_eq!(at(&g, memnite), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), cards + 1);
}

#[test]
fn lys_alana_scarblade_counts_your_elves_only() {
    let mut g = multi(4);
    let elf = put(&mut g, 0, "Lys Alana Scarblade");
    put(&mut g, 0, "Llanowar Elves");
    put(&mut g, 2, "Llanowar Elves");
    put(&mut g, 3, "Elvish Mystic");
    let angel = put(&mut g, 2, "Serra Angel");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    assert!(offered(&g, elf, 0).is_empty(), "the Bears aren't an Elf card");
    let mystic = hand(&mut g, 0, "Elvish Mystic");
    assert_eq!(offered(&g, elf, 0), vec![mystic]);
    use_ability(&mut g, elf, 0, Some(mystic), vec![target(angel)]);
    assert_eq!((at(&g, mystic), at(&g, bears)), (Zone::Graveyard, Zone::Hand));
    assert!(ob(&g, elf).tapped);
    assert_eq!(pt(&g, angel), (2, 2), "two Elves of seat 0's");
}

#[test]
fn night_soil_wants_both_cards_from_one_graveyard() {
    let mut g = multi(4);
    let soil = put(&mut g, 0, "Night Soil");
    let mine = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs: Vec<ObjId> = (0..2).map(|_| graveyard(&mut g, 2, "Serra Angel")).collect();
    graveyard(&mut g, 2, "Forest");
    graveyard(&mut g, 3, "Grizzly Bears");
    assert_eq!(
        sorted(offered(&g, soil, 0)),
        theirs,
        "only seat 2's graveyard has two creature cards"
    );
    let own = graveyard(&mut g, 0, "Elvish Mystic");
    assert_eq!(
        sorted(offered(&g, soil, 0)),
        sorted(vec![mine, own, theirs[0], theirs[1]])
    );
    act(&mut g, Action::ActivateWith(soil, 0, theirs[0]));
    assert_eq!(picks(&g), vec![theirs[1]], "the second from the same graveyard");
    run(&mut g, seq(vec![Action::Pick(theirs[1])]));
    for x in theirs {
        assert_eq!(at(&g, x), Zone::Exile);
    }
    assert_eq!((at(&g, mine), at(&g, own)), (Zone::Graveyard, Zone::Graveyard));
    let saproling = tokens(&g, 0, "Saproling");
    assert_eq!(saproling.len(), 1);
    assert_eq!(pt(&g, saproling[0]), (1, 1));
    assert_eq!(g.colors_of(saproling[0]), [false, false, false, false, true]);
}

#[test]
fn ensign_harry_kim_grows_from_stronger_creatures() {
    let mut g = game2();
    let kim = put(&mut g, 0, "Ensign Harry Kim, Operations");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(pt(&g, kim), (2, 3), "2 is greater than 1");
    let second = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, second, first);
    assert_eq!(pt(&g, kim), (2, 3), "2 isn't greater than 2");
    let theirs = hand(&mut g, 1, "Serra Angel");
    turn_of(&mut g, 4, 1);
    cast_with(&mut g, theirs, first);
    assert_eq!(at(&g, theirs), Zone::Battlefield);
    assert_eq!(pt(&g, kim), (2, 3), "an opponent's creature");
}

#[test]
fn ensign_harry_kim_takes_counters_from_among_creatures() {
    let mut g = game2();
    let kim = put(&mut g, 0, "Ensign Harry Kim, Operations");
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[kim.0 as usize].counters = 1;
    assert!(offered(&g, kim, 0).is_empty(), "one counter in all");
    g.objects[bears.0 as usize].counters = 2;
    assert_eq!(sorted(offered(&g, kim, 0)), vec![kim, bears]);
    let cards = hand_len(&g, 0);
    act(&mut g, Action::ActivateWith(kim, 0, bears));
    assert_eq!(
        sorted(picks(&g)),
        vec![kim, bears],
        "the same creature again, or another"
    );
    run(&mut g, seq(vec![Action::Pick(kim)]));
    assert_eq!((ob(&g, kim).counters, ob(&g, bears).counters), (0, 1));
    assert_eq!(hand_len(&g, 0), cards + 1);
}

/// The creature dies before the trigger resolves: its last known power counts (CR 608.2h).
#[test]
fn ensign_harry_kim_uses_last_known_power() {
    let mut g = game2();
    let kim = put(&mut g, 0, "Ensign Harry Kim, Operations");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bears));
    advance(&mut g, |g| {
        at(g, bears) == Zone::Battlefield && g.items.len() == 1 && g.pending == Pending::Priority(0)
    });
    act(&mut g, Action::Cast(bolt));
    run(&mut g, seq(vec![target(bears)]));
    assert_eq!(at(&g, bears), Zone::Graveyard);
    assert_eq!(pt(&g, kim), (2, 3));
}

#[test]
fn ion_storm_takes_plus_or_charge_counters() {
    let mut g = multi(4);
    let storm = put(&mut g, 0, "Ion Storm");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let chalice = put(&mut g, 0, "Everflowing Chalice");
    let tome = put(&mut g, 0, "Mazemind Tome"); // page counters
    let theirs = put(&mut g, 2, "Everflowing Chalice");
    for x in [chalice, tome, theirs] {
        g.objects[x.0 as usize].kind_counters = 1;
    }
    g.objects[bears.0 as usize].stun = 1;
    assert_eq!(
        offered(&g, storm, 0),
        vec![chalice],
        "no stun or page counter, and nobody else's"
    );
    g.objects[bears.0 as usize].counters = 1;
    assert_eq!(sorted(offered(&g, storm, 0)), vec![bears, chalice]);
    let before = life(&g);
    use_ability(&mut g, storm, 0, Some(bears), vec![SEAT2]);
    assert_eq!((ob(&g, bears).counters, ob(&g, bears).stun), (0, 1));
    assert_eq!(life(&g), vec![before[0], before[1], before[2] - 2, before[3]]);
    // A permanent with both: the player says which.
    g.objects[chalice.0 as usize].counters = 1;
    act(&mut g, Action::ActivateWith(storm, 0, chalice));
    assert_eq!(g.legal_actions(), vec![Action::Mode(0), Action::Mode(9)]);
    run(&mut g, seq(vec![Action::Mode(9), SEAT2]));
    assert_eq!((ob(&g, chalice).counters, ob(&g, chalice).kind_counters), (1, 0));
    assert_eq!(life(&g)[2], before[2] - 4);
}

/// Lane H's "remove a counter from another creature" still takes every kind.
#[test]
fn hexavus_still_takes_any_counter() {
    let mut g = game2();
    let hexavus = put(&mut g, 0, "Hexavus");
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Ion Storm");
    g.objects[bears.0 as usize].stun = 1;
    assert_eq!(offered(&g, hexavus, 1), vec![bears]);
}

/// Lane C's "whenever another nontoken creature enters" still sees weaker creatures.
#[test]
fn bramble_sovereign_still_sees_every_creature() {
    let mut g = game2();
    put(&mut g, 0, "Bramble Sovereign"); // 4/4
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, yes_or_first);
    assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 1);
}

#[test]
fn only_charge_counters_are_charge_counters() {
    let other = bolt_core::w4c_actcost2_other_kind;
    for text in [
        "",
        "Counter target spell.",
        "{T}, Remove a charge counter from this artifact: Draw a card.",
        "Put a +1/+1 counter on target creature. It gains flying.",
        "Put a stun counter on it.\nProliferate.",
        "Remove a counter from a creature you control: Draw a card.",
    ] {
        assert!(!other(text), "{text}");
    }
    for text in [
        "Put a page counter on it. If there are four or more page counters on it, exile it.",
        "This land enters with three depletion counters on it.",
        "Remove an oil counter: Draw a card.",
    ] {
        assert!(other(text), "{text}");
    }
}

#[test]
fn lazotep_quarry_copies_a_card_with_mana_value_x() {
    let mut g = game2();
    let quarry = put(&mut g, 0, "Lazotep Quarry");
    let desert = put(&mut g, 0, "Hostile Desert");
    assert!(xs(&g, quarry, 1).is_empty(), "no target");
    let angel = graveyard(&mut g, 0, "Serra Angel");
    graveyard(&mut g, 1, "Grizzly Bears");
    assert_eq!(xs(&g, quarry, 1), vec![5], "X is the card's mana value");
    start_x(&mut g, quarry, 1, 5);
    assert_eq!(sorted(picks(&g)), vec![quarry, desert], "it's a Desert too");
    run(&mut g, seq(vec![Action::Pick(desert), target(angel)]));
    assert_eq!((at(&g, desert), at(&g, angel)), (Zone::Graveyard, Zone::Exile));
    assert!(ob(&g, quarry).tapped);
    let lands = g
        .permanents(0)
        .filter(|&x| ob(&g, x).tapped && g.types_of(x).basic)
        .count();
    assert!(
        lands >= 6,
        "{{X}}{{2}} is seven mana, at most one of it from the Desert"
    );
    let copies = tokens(&g, 0, "Serra Angel");
    assert_eq!(copies.len(), 1);
    let c = copies[0];
    assert_eq!(pt(&g, c), (4, 4));
    assert_eq!(g.colors_of(c), [false, false, true, false, false]);
    assert!(g.has_subtype(c, "Zombie") && !g.has_subtype(c, "Angel"));
    assert!(g.keywords(c).has(Keywords::FLYING));
}

#[test]
fn lazotep_quarry_offers_only_payable_xs() {
    // Five basic lands: X is at most 3.
    let mut g = game_with(2, 1);
    let quarry = put(&mut g, 0, "Lazotep Quarry");
    graveyard(&mut g, 0, "Serra Angel");
    graveyard(&mut g, 0, "Grizzly Bears");
    assert_eq!(xs(&g, quarry, 1), vec![2]);
    // The mana ability takes a creature and doesn't use the stack.
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(offered(&g, quarry, 0), vec![bears]);
    act(&mut g, Action::ActivateWith(quarry, 0, bears));
    assert!(g.items.is_empty() && ob(&g, quarry).tapped);
    assert_eq!(at(&g, bears), Zone::Graveyard);
    assert_eq!(g.players[0].pool.len(), 1);
}

#[test]
fn aryel_taps_x_knights() {
    let mut g = multi(4);
    let aryel = put(&mut g, 0, "Aryel, Knight of Windgrace");
    let knights: Vec<ObjId> = ["Leonin Skyhunter", "Puresteel Paladin"]
        .iter()
        .map(|n| put(&mut g, 0, n))
        .collect();
    let theirs = put(&mut g, 2, "Knight of the White Orchid");
    let angel = put(&mut g, 2, "Serra Angel");
    let turn = g.turn;
    g.objects[knights[0].0 as usize].since_turn = turn; // summoning sick: it isn't its own {T}
    assert_eq!(
        xs(&g, aryel, 1),
        vec![2],
        "nothing has power 1 or less, and there are two other Knights"
    );
    start_x(&mut g, aryel, 1, 2);
    assert_eq!(sorted(picks(&g)), knights, "not Aryel, tapped by the same cost");
    act(&mut g, Action::Pick(knights[0]));
    act(&mut g, Action::Pick(knights[1]));
    assert_eq!(g.pending, Pending::ChooseTarget(0));
    assert!(!object_targets(&g).contains(&angel), "power 4 is more than 2");
    run(&mut g, seq(vec![target(theirs)]));
    assert_eq!(at(&g, theirs), Zone::Graveyard);
    assert!([aryel, knights[0], knights[1]].iter().all(|&x| ob(&g, x).tapped));
}

#[test]
fn aryel_makes_knights_and_x_can_be_zero() {
    let mut g = game2();
    let aryel = put(&mut g, 0, "Aryel, Knight of Windgrace");
    act(&mut g, Action::Activate(aryel, 0));
    settle(&mut g);
    let token = tokens(&g, 0, "Knight");
    assert_eq!(token.len(), 1);
    assert_eq!(pt(&g, token[0]), (2, 2));
    assert!(g.keywords(token[0]).has(Keywords::VIGILANCE));

    let mut g = game2();
    let aryel = put(&mut g, 0, "Aryel, Knight of Windgrace");
    assert!(xs(&g, aryel, 1).is_empty(), "no creature with power 0");
    let thopter = put(&mut g, 1, "Ornithopter"); // 0/2
    assert_eq!(xs(&g, aryel, 1), vec![0], "no other Knight to tap");
    start_x(&mut g, aryel, 1, 0);
    run(&mut g, seq(vec![target(thopter)]));
    assert_eq!(at(&g, thopter), Zone::Graveyard);
    assert!(ob(&g, aryel).tapped);
}

#[test]
fn champion_of_stray_souls_trades_x_for_x() {
    let mut g = game2();
    let champion = put(&mut g, 0, "Champion of Stray Souls");
    let fodder: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Memnite")).collect();
    let cards = vec![
        graveyard(&mut g, 0, "Serra Angel"),
        graveyard(&mut g, 0, "Grizzly Bears"),
    ];
    graveyard(&mut g, 1, "Serra Angel");
    assert_eq!(xs(&g, champion, 0), vec![0, 1, 2], "two cards to target");
    start_x(&mut g, champion, 0, 2);
    assert_eq!(sorted(picks(&g)), fodder, "not itself");
    act(&mut g, Action::Pick(fodder[0]));
    act(&mut g, Action::Pick(fodder[1]));
    assert_eq!(g.pending, Pending::ChooseTarget(0));
    assert_eq!(
        at(&g, fodder[0]),
        Zone::Battlefield,
        "targets come before the costs (CR 601.2c)"
    );
    assert_eq!(sorted(object_targets(&g)), cards);
    run(&mut g, seq(vec![target(cards[0]), target(cards[1])]));
    assert!(cards.iter().all(|&c| at(&g, c) == Zone::Battlefield));
    let zones: Vec<Zone> = fodder.iter().map(|&x| at(&g, x)).collect();
    assert_eq!(zones, [Zone::Graveyard, Zone::Graveyard, Zone::Battlefield]);
    assert!(ob(&g, champion).tapped);

    let mut g = game2();
    let champion = graveyard(&mut g, 0, "Champion of Stray Souls");
    act(&mut g, Action::Activate(champion, 1));
    settle(&mut g);
    assert_eq!(
        g.players[0].library.last(),
        Some(&champion),
        "on top of the library"
    );
}

#[test]
fn springjack_pasture_turns_goats_into_mana_and_life() {
    let mut g = game2();
    let pasture = put(&mut g, 0, "Springjack Pasture");
    let goats = [
        put(&mut g, 0, "Oft-Nabbed Goat"),
        put(&mut g, 0, "Pathbreaker Ibex"),
    ];
    put(&mut g, 0, "Grizzly Bears");
    assert_eq!(xs(&g, pasture, 1), vec![0, 1, 2]);
    let before = life(&g)[0];
    start_x(&mut g, pasture, 1, 2);
    let mut answer = seq(vec![Action::Pick(goats[0]), Action::Pick(goats[1])]);
    while matches!(g.pending, Pending::Decide(_)) {
        assert!(g.items.is_empty(), "a mana ability (CR 605.1a)");
        let a = answer(&g);
        act(&mut g, a);
    }
    assert!(goats.iter().all(|&x| at(&g, x) == Zone::Graveyard));
    assert_eq!(g.players[0].pool.len(), 2, "two mana of one color");
    assert_eq!(g.players[0].pool[0], g.players[0].pool[1]);
    assert_eq!(life(&g)[0], before + 2);

    let mut g = game2();
    let pasture = put(&mut g, 0, "Springjack Pasture");
    act(&mut g, Action::Activate(pasture, 0));
    settle(&mut g);
    let goat = tokens(&g, 0, "Goat");
    assert_eq!(goat.len(), 1);
    assert_eq!(pt(&g, goat[0]), (0, 1));
}

#[test]
fn ludevic_becomes_a_copy_of_a_card_exiled_with_him() {
    let mut g = game2();
    let ludevic = put(&mut g, 0, "Ludevic, Necrogenius");
    assert!(xs(&g, ludevic, 0).is_empty(), "X can't be 0");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let angel = graveyard(&mut g, 0, "Serra Angel");
    graveyard(&mut g, 0, "Forest");
    assert_eq!(xs(&g, ludevic, 0), vec![1, 2]);
    start_x(&mut g, ludevic, 0, 2);
    act(&mut g, Action::Pick(bears));
    act(&mut g, Action::Pick(angel));
    assert_eq!((at(&g, angel), at(&g, bears)), (Zone::Exile, Zone::Exile));
    advance(&mut g, |g| !picks(g).is_empty());
    assert_eq!(
        sorted(picks(&g)),
        vec![bears, angel],
        "which one to copy is the player's choice (our reading, no rule found)"
    );
    run(&mut g, seq(vec![Action::Pick(angel)]));
    let d = g.def_of(ludevic);
    assert_eq!(d.name, "Olag, Ludevic's Hubris");
    assert!(d.types.legendary);
    assert_eq!(ob(&g, ludevic).counters, 2);
    assert_eq!(pt(&g, ludevic), (6, 6), "4/4 and two +1/+1 counters");
    let k = g.keywords(ludevic);
    assert!(k.has(Keywords::FLYING) && k.has(Keywords::VIGILANCE));
    assert_eq!(g.colors_of(ludevic), [true, true, true, false, false]);
    assert!(g.has_subtype(ludevic, "Zombie") && g.has_subtype(ludevic, "Angel"));
    assert!(
        xs(&g, ludevic, 0).is_empty(),
        "Olag doesn't have Ludevic's ability"
    );
    // In the graveyard it's Ludevic again (CR 712.8a).
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, seq(vec![target(ludevic)]));
    assert_eq!(at(&g, ludevic), Zone::Graveyard);
    assert_eq!(g.def_of(ludevic).name, "Ludevic, Necrogenius");
}

#[test]
fn ludevic_mills_as_he_enters_and_attacks() {
    let mut g = game2();
    let ludevic = hand(&mut g, 0, "Ludevic, Necrogenius");
    let library = g.players[0].library.len();
    cast_with(&mut g, ludevic, first);
    assert_eq!(g.players[0].library.len(), library - 1);
    g.objects[ludevic.0 as usize].since_turn = 0;
    attack(&mut g, 1, &[ludevic]);
    settle(&mut g);
    assert_eq!(g.players[0].library.len(), library - 2);
}

#[test]
fn order_of_whiteclay_untaps_as_a_cost() {
    let mut g = game2();
    let order = put(&mut g, 0, "Order of Whiteclay");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let angel = graveyard(&mut g, 0, "Serra Angel");
    let ability = Action::Activate(order, 0);
    assert!(!can(&g, ability), "it isn't tapped (CR 107.6)");
    let turn = g.turn;
    g.objects[order.0 as usize].tapped = true;
    g.objects[order.0 as usize].since_turn = turn;
    assert!(!can(&g, ability), "summoning sick (CR 302.6)");
    g.objects[order.0 as usize].since_turn = 0;
    act(&mut g, ability);
    assert_eq!(object_targets(&g), vec![bears], "the Angel's mana value is 5");
    act(&mut g, target(bears));
    assert!(!ob(&g, order).tapped, "untapped as the cost was paid");
    settle(&mut g);
    assert_eq!(
        (at(&g, bears), at(&g, angel)),
        (Zone::Battlefield, Zone::Graveyard)
    );
}

#[test]
fn broadside_bombardiers_boast_once_after_attacking() {
    let mut g = multi(4);
    let goblin = put(&mut g, 0, "Broadside Bombardiers");
    let ring = put(&mut g, 0, "Sol Ring");
    let angel = put(&mut g, 0, "Serra Angel");
    assert!(
        offered(&g, goblin, 0).is_empty(),
        "it hasn't attacked (CR 702.142a)"
    );
    attack(&mut g, 1, &[goblin]);
    assert_eq!(sorted(offered(&g, goblin, 0)), vec![ring, angel], "not itself");
    let before = life(&g);
    use_ability(&mut g, goblin, 0, Some(angel), vec![SEAT2]);
    assert_eq!(at(&g, angel), Zone::Graveyard);
    assert_eq!(
        life(&g),
        vec![before[0], before[1], before[2] - 7, before[3]],
        "2 plus 5"
    );
    assert!(offered(&g, goblin, 0).is_empty(), "once each turn");
}

#[test]
fn birgi_lets_creatures_boast_twice() {
    const BIRGI: &str = "Birgi, God of Storytelling // Harnfel, Horn of Bounty";
    for (owner, boasts) in [(0, 2), (2, 1)] {
        let mut g = multi(4);
        let goblin = put(&mut g, 0, "Broadside Bombardiers");
        put(&mut g, owner, BIRGI);
        let food: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Sol Ring")).collect();
        attack(&mut g, 1, &[goblin]);
        let before = life(&g)[2];
        for i in 0..boasts {
            use_ability(&mut g, goblin, 0, Some(food[i]), vec![SEAT2]);
            assert_eq!(life(&g)[2], before - 3 * (i as i32 + 1));
        }
        assert!(
            offered(&g, goblin, 0).is_empty(),
            "{boasts} with seat {owner}'s Birgi"
        );
    }
}

// ---- the first lane's cards that waited for push 3 ----

#[test]
fn multani_counts_lands_and_comes_back_for_two() {
    let mut g = game2();
    let multani = put(&mut g, 0, "Multani, Yavimaya's Avatar");
    assert_eq!(pt(&g, multani), (25, 25), "your lands only");
    graveyard(&mut g, 0, "Forest");
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 1, "Forest");
    assert_eq!(pt(&g, multani), (26, 26), "and your land cards");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let dead = graveyard(&mut g, 0, "Multani, Yavimaya's Avatar");
    let lands = offered(&g, dead, 0);
    assert!(lands.len() == 25 && !lands.contains(&bears));
    assert!(
        offered(&g, multani, 0).is_empty(),
        "only from the graveyard (CR 113.6)"
    );
    let two = [lands[0], lands[1]];
    use_ability(&mut g, dead, 0, Some(two[0]), vec![Action::Pick(two[1])]);
    assert_eq!(at(&g, dead), Zone::Hand);
    assert_eq!([at(&g, two[0]), at(&g, two[1])], [Zone::Hand; 2]);
    assert_eq!(pt(&g, multani), (24, 24));
}

#[test]
fn towering_titan_counts_toughness_and_wants_a_defender() {
    let mut g = multi(4);
    let wall = put(&mut g, 0, "Wall of Omens");
    let angel = put(&mut g, 0, "Serra Angel");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let titan = hand(&mut g, 0, "Towering Titan");
    cast_with(&mut g, titan, first);
    assert_eq!(pt(&g, titan), (8, 8), "4 and 4, not its own or an opponent's");
    assert_eq!(offered(&g, titan, 0), vec![wall]);
    use_ability(&mut g, titan, 0, Some(wall), vec![]);
    assert_eq!(at(&g, wall), Zone::Graveyard);
    for x in [titan, angel, theirs] {
        assert!(g.keywords(x).has(Keywords::TRAMPLE), "all creatures");
    }
    assert_eq!(pt(&g, titan), (8, 8), "counted once, as it entered");
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(angel).has(Keywords::TRAMPLE));
}

// ---- parked by the preconstructed-deck lanes ----

#[test]
fn sophia_and_her_dogs() {
    let mut g = multi(4);
    let hound = put(&mut g, 0, "Patrol Hound");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 0, "Sol Ring");
    let sophia = hand(&mut g, 0, "Sophia, Dogged Detective");
    cast_with(&mut g, sophia, first);
    let tiny = tokens(&g, 0, "Tiny");
    assert_eq!(tiny.len(), 1);
    assert_eq!(pt(&g, tiny[0]), (2, 2));
    assert!(
        offered(&g, sophia, 0).is_empty(),
        "Tiny isn't an artifact, Sol Ring isn't a token"
    );
    attack(&mut g, 2, &[hound, bears]);
    advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    let (food, clue) = (tokens(&g, 0, "Food"), tokens(&g, 0, "Clue"));
    assert_eq!((food.len(), clue.len()), (1, 1), "one Dog hit");
    assert_eq!(sorted(offered(&g, sophia, 0)), sorted(vec![food[0], clue[0]]));
    use_ability(&mut g, sophia, 0, Some(food[0]), vec![]);
    let grown = |x| ob(&g, x).counters;
    assert_eq!([tiny[0], hound, bears, sophia].map(grown), [1, 1, 0, 0]);
    assert_eq!(at(&g, ring), Zone::Battlefield);
    assert!(tokens(&g, 0, "Food").is_empty());
}

#[test]
fn oaka_takes_any_counter_but_not_from_lands() {
    let mut g = game2();
    let oaka = put(&mut g, 0, "O'aka, Traveling Merchant");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let chalice = put(&mut g, 0, "Everflowing Chalice");
    let land = put(&mut g, 0, "Forest");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert!(offered(&g, oaka, 0).is_empty());
    for x in [bears, land, theirs] {
        g.objects[x.0 as usize].counters = 1;
    }
    g.objects[bears.0 as usize].stun = 1;
    g.objects[chalice.0 as usize].kind_counters = 1;
    assert_eq!(sorted(offered(&g, oaka, 0)), vec![bears, chalice]);
    let cards = hand_len(&g, 0);
    act(&mut g, Action::ActivateWith(oaka, 0, bears));
    assert_eq!(g.legal_actions(), vec![Action::Mode(0), Action::Mode(2)]);
    run(&mut g, seq(vec![Action::Mode(2)]));
    assert_eq!((ob(&g, bears).counters, ob(&g, bears).stun), (1, 0));
    assert_eq!(hand_len(&g, 0), cards + 1);
    assert!(ob(&g, oaka).tapped && offered(&g, oaka, 0).is_empty());
}

/// Lane H's cost without the new limit still takes a counter from a land.
#[test]
fn ion_storm_still_takes_counters_from_lands() {
    let mut g = game2();
    let storm = put(&mut g, 0, "Ion Storm");
    let land = put(&mut g, 0, "Forest");
    g.objects[land.0 as usize].counters = 1;
    assert_eq!(offered(&g, storm, 0), vec![land]);
}

#[test]
fn fain_trades_creatures_counters_and_artifacts() {
    let mut g = multi(4);
    let fain = put(&mut g, 0, "Fain, the Broker");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Serra Angel");
    let chalice = put(&mut g, 0, "Everflowing Chalice");
    g.objects[chalice.0 as usize].kind_counters = 1;
    assert_eq!(sorted(offered(&g, fain, 0)), vec![fain, bears], "itself included");
    use_ability(&mut g, fain, 0, Some(bears), vec![target(theirs)]);
    assert_eq!((at(&g, bears), ob(&g, theirs).counters), (Zone::Graveyard, 2));
    use_ability(&mut g, fain, 3, None, vec![]);
    assert!(!ob(&g, fain).tapped);
    assert!(offered(&g, fain, 1).is_empty(), "the Chalice isn't a creature");
    g.objects[fain.0 as usize].counters = 1;
    assert_eq!(offered(&g, fain, 1), vec![fain]);
    use_ability(&mut g, fain, 1, Some(fain), vec![]);
    let treasure = tokens(&g, 0, "Treasure");
    assert_eq!((treasure.len(), ob(&g, fain).counters), (1, 0));
    use_ability(&mut g, fain, 3, None, vec![]);
    use_ability(&mut g, fain, 2, Some(treasure[0]), vec![]);
    let inkling = tokens(&g, 0, "Inkling");
    assert_eq!(inkling.len(), 1);
    assert_eq!(pt(&g, inkling[0]), (2, 1));
    assert_eq!(g.colors_of(inkling[0]), [true, false, true, false, false]);
    assert!(g.keywords(inkling[0]).has(Keywords::FLYING));
    assert!(tokens(&g, 0, "Treasure").is_empty());
}

#[test]
fn duchess_pays_with_quest_counters() {
    let mut g = multi(4);
    let duchess = put(&mut g, 0, "Duchess, Wayward Tavernkeep");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 0, "Serra Angel");
    attack(&mut g, 2, &[bears]);
    advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    assert_eq!((ob(&g, bears).quest, ob(&g, angel).quest), (1, 0));
    g.objects[angel.0 as usize].counters = 1;
    assert_eq!(offered(&g, duchess, 0), vec![bears], "a quest counter only");
    use_ability(&mut g, duchess, 0, Some(bears), vec![]);
    assert_eq!(ob(&g, bears).quest, 0);
    assert_eq!(tokens(&g, 0, "Junk").len(), 1);
    assert!(offered(&g, duchess, 0).is_empty());
}

#[test]
fn gavel_of_the_righteous_equips_for_mana_or_a_counter() {
    let mut g = game2();
    let gavel = put(&mut g, 0, "Gavel of the Righteous");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let chalice = put(&mut g, 0, "Everflowing Chalice");
    g.objects[chalice.0 as usize].kind_counters = 1;
    assert!(can(&g, Action::Activate(gavel, 0)));
    assert!(offered(&g, gavel, 1).is_empty(), "its own counters only");
    g.objects[gavel.0 as usize].kind_counters = 3;
    g.objects[gavel.0 as usize].stun = 1;
    use_ability(&mut g, gavel, 0, None, vec![target(bears)]);
    assert_eq!(pt(&g, bears), (6, 6), "any kind counts");
    assert!(g.keywords(bears).has(Keywords::DOUBLE_STRIKE));
    // Paying with the stun counter, for another creature.
    let angel = put(&mut g, 0, "Serra Angel");
    assert_eq!(offered(&g, gavel, 1), vec![gavel]);
    let mana = |g: &Game| g.permanents(0).filter(|&x| !ob(g, x).tapped).count();
    let before = mana(&g);
    use_ability(
        &mut g,
        gavel,
        1,
        Some(gavel),
        vec![Action::Mode(2), target(angel)],
    );
    assert_eq!(mana(&g), before, "no mana");
    assert_eq!((ob(&g, gavel).kind_counters, ob(&g, gavel).stun), (3, 0));
    assert_eq!((pt(&g, bears), pt(&g, angel)), ((2, 2), (7, 7)));
    assert!(!g.keywords(angel).has(Keywords::DOUBLE_STRIKE), "three counters");
    advance(&mut g, |g| {
        g.step == Step::BeginCombat && g.items.is_empty() && g.triggered.is_empty()
    });
    assert_eq!(ob(&g, gavel).kind_counters, 4);
    assert_eq!(pt(&g, angel), (8, 8));
    assert!(g.keywords(angel).has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn oft_nabbed_goat_goes_from_opponent_to_opponent() {
    let mut g = multi(4);
    let goat = put(&mut g, 0, "Oft-Nabbed Goat");
    let nab = Action::Activate(goat, 0);
    assert!(!can(&g, nab), "not its controller");
    turn_of(&mut g, 4, 1);
    assert!(can(&g, nab));
    turn_of(&mut g, 5, 2);
    let cards = hand_len(&g, 2);
    act(&mut g, nab);
    assert!(!can(&g, nab), "only as a sorcery");
    settle(&mut g);
    assert_eq!((ob(&g, goat).controller, ob(&g, goat).counters), (2, -1));
    assert_eq!(hand_len(&g, 2), cards + 1);
    assert!(!can(&g, nab), "seat 2 controls it now");
    turn_of(&mut g, 7, 0);
    assert!(can(&g, nab), "its owner is an opponent of seat 2");
    act(&mut g, nab);
    settle(&mut g);
    assert_eq!((ob(&g, goat).controller, pt(&g, goat)), (0, (-2, 3)));
    // It dies: two counters. Its owner draws, whoever controls it.
    turn_of(&mut g, 8, 1);
    act(&mut g, nab);
    settle(&mut g);
    assert_eq!(ob(&g, goat).controller, 1);
    let (before, cards) = (life(&g), hand_len(&g, 0));
    let murder = hand(&mut g, 1, "Murder");
    cast_with(&mut g, murder, seq(vec![target(goat)]));
    assert_eq!(at(&g, goat), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), cards + 3);
    let after = vec![before[0], before[1] - 3, before[2] - 3, before[3] - 3];
    assert_eq!(life(&g), after);
}

#[test]
fn oft_nabbed_goat_without_counters_does_nothing_as_it_dies() {
    let mut g = game2();
    let goat = put(&mut g, 0, "Oft-Nabbed Goat");
    let (before, cards) = (life(&g), hand_len(&g, 0));
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, seq(vec![target(goat)]));
    assert_eq!((life(&g), hand_len(&g, 0)), (before, cards));
}

/// "Any player may activate this ability" still includes its controller.
#[test]
fn excavation_still_lets_its_controller_activate_it() {
    let mut g = game2();
    put(&mut g, 0, "Oft-Nabbed Goat");
    let (mine, theirs) = (put(&mut g, 0, "Excavation"), put(&mut g, 1, "Excavation"));
    for x in [mine, theirs] {
        let any = |a: &Action| matches!(a, Action::Activate(i, 0) | Action::ActivateWith(i, 0, _) if *i == x);
        assert!(g.legal_actions().iter().any(any));
    }
}

/// Whether seat `p` is being asked.
fn asked(g: &Game, p: usize) -> bool {
    g.pending == Pending::Decide(p)
}

#[test]
fn coin_of_fate_lets_an_opponent_choose() {
    for n in [2, 4] {
        let mut g = multi(n);
        let coin = put(&mut g, 0, "Coin of Fate");
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        assert!(offered(&g, coin, 0).is_empty(), "two cards or nothing");
        let angel = graveyard(&mut g, 0, "Serra Angel");
        graveyard(&mut g, 0, "Forest");
        graveyard(&mut g, 1, "Grizzly Bears");
        assert_eq!(sorted(offered(&g, coin, 0)), vec![bears, angel]);
        act(&mut g, Action::ActivateWith(coin, 0, bears));
        act(&mut g, Action::Pick(angel));
        assert_eq!([at(&g, bears), at(&g, angel)], [Zone::Exile; 2]);
        assert_eq!(at(&g, coin), Zone::Graveyard);
        while !g.items.is_empty() && matches!(g.pending, Pending::Priority(_)) {
            act(&mut g, Action::PassPriority);
        }
        let chooser = if n == 2 { 1 } else { 2 };
        if n > 2 {
            assert!(asked(&g, 0), "you choose which opponent");
            let all: Vec<Action> = (1..n).map(Action::ChoosePlayer).collect();
            assert_eq!(g.legal_actions(), all);
            act(&mut g, Action::ChoosePlayer(chooser));
        }
        assert!(asked(&g, chooser));
        assert_eq!(sorted(picks(&g)), vec![bears, angel]);
        act(&mut g, Action::Pick(bears));
        settle(&mut g);
        assert_eq!(g.players[0].library[0], bears, "on the bottom");
        assert_eq!(at(&g, angel), Zone::Battlefield);
        assert!(ob(&g, angel).tapped && ob(&g, angel).controller == 0);
        assert_eq!(g.monarch.map(|m| m.0), Some(0));
    }
}

#[test]
fn coin_of_fate_surveils_as_it_enters() {
    let mut g = game2();
    let coin = hand(&mut g, 0, "Coin of Fate");
    let mut asked = 0;
    cast_with(&mut g, coin, |g| {
        asked += 1;
        first(g)
    });
    assert_eq!((at(&g, coin), asked), (Zone::Battlefield, 1));
}

#[test]
fn razorfield_ripper_grows_what_attacks() {
    let mut g = game2();
    let ripper = put(&mut g, 0, "Razorfield Ripper");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let attach = |g: &Game| [0, 2].map(|n| can(g, Action::Activate(ripper, n)));
    assert_eq!(attach(&g), [true, false], "no energy");
    g.players[0].energy = 2;
    attack(&mut g, 1, &[ripper]);
    settle(&mut g);
    assert_eq!(g.players[0].energy, 3);
    assert_eq!(pt(&g, ripper), (6, 6), "the energy it has then");
    advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    assert_eq!(attach(&g), [true, true]);
    use_ability(&mut g, ripper, 2, None, vec![target(bears)]);
    assert_eq!(g.players[0].energy, 0);
    assert!(!g.types_of(ripper).creature, "while attached (CR 702.151b)");
    let unattach = [1, 3].map(|n| can(&g, Action::Activate(ripper, n)));
    assert_eq!(unattach, [true, false]);
    // The equipped creature gets the bonus, not the Equipment.
    turn_of(&mut g, 5, 0);
    g.players[0].energy = 1;
    attack(&mut g, 1, &[bears]);
    settle(&mut g);
    assert_eq!((g.players[0].energy, pt(&g, bears)), (2, (4, 4)));
    advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    use_ability(&mut g, ripper, 1, None, vec![]);
    assert!(g.types_of(ripper).creature);
    assert_eq!(pt(&g, ripper), (3, 3));
}

/// Other Equipment's "whenever equipped creature attacks" works as before beside the Ripper, and the
/// Ripper sees only the creature wearing it.
#[test]
fn razorfield_ripper_only_grows_its_own_bearer() {
    let mut g = multi(4);
    let ripper = put(&mut g, 0, "Razorfield Ripper");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 0, "Serra Angel");
    use_ability(&mut g, ripper, 0, None, vec![target(bears)]);
    attack(&mut g, 2, &[angel]);
    settle(&mut g);
    assert_eq!((g.players[0].energy, pt(&g, angel)), (0, (4, 4)));
}

// ---- an ability transforms its source once (`Effect::TransformSelf`) ----
//
// CR 701.27g in the rules of November 6, 2026 (the number depends on the edition): "If an activated or
// triggered ability of a permanent that isn't a delayed triggered ability of that permanent tries to
// transform it, the permanent does so only if it hasn't transformed or converted since the ability was put
// onto the stack."

#[test]
fn a_second_activation_in_response_does_not_turn_it_back() {
    const KEEPER: &str = "Bloodline Keeper // Lord of Lineage";
    for seats in [2, 4] {
        let mut g = multi(seats);
        let vampires: Vec<ObjId> = (0..5).map(|_| put(&mut g, 0, KEEPER)).collect();
        let keeper = vampires[0];
        act(&mut g, Action::Activate(keeper, 1));
        act(&mut g, Action::Activate(keeper, 1));
        assert_eq!(g.items.len(), 2);
        settle(&mut g);
        assert!(ob(&g, keeper).transformed, "once, not over and back");
        // Another permanent's ability is its own matter.
        act(&mut g, Action::Activate(vampires[1], 1));
        settle(&mut g);
        assert!(ob(&g, vampires[1]).transformed && ob(&g, keeper).transformed);
    }
}

#[test]
fn a_second_trigger_does_not_turn_it_back() {
    let mut g = game2();
    let sleuth = put(&mut g, 0, "Daring Sleuth // Bearer of Overwhelming Truths");
    for _ in 0..2 {
        put(&mut g, 0, "Tireless Tracker");
    }
    let land = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    let clues = tokens(&g, 0, "Clue");
    assert_eq!(clues.len(), 2);
    for &c in &clues {
        let crack = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::Activate(i, _) if *i == c));
        act(&mut g, crack.expect("a Clue"));
    }
    settle(&mut g);
    assert!(tokens(&g, 0, "Clue").is_empty());
    assert!(ob(&g, sleuth).transformed, "two Clues, one turn");
}

/// The hook where a permanent has transformed (`Game::lppa_transformed`): Norn's Inquisitor counts as it
/// did before, with one of this lane's cards in the game or without.
#[test]
fn norns_inquisitor_still_counts_each_transformation_once() {
    for lane in [false, true] {
        let mut g = game2();
        if lane {
            put(&mut g, 0, "Ludevic, Necrogenius");
        }
        let inquisitor = hand(&mut g, 0, "Norn's Inquisitor");
        cast_with(&mut g, inquisitor, first);
        let token = g
            .permanents(0)
            .find(|&x| g.is_token(x) && g.has_subtype(x, "Incubator"))
            .expect("an Incubator");
        assert_eq!(ob(&g, token).counters, 2);
        act(&mut g, Action::Activate(token, 0));
        settle(&mut g);
        assert!(g.types_of(token).creature);
        assert_eq!(ob(&g, token).counters, 3);
    }
}

/// The creature that comes back is a new object (CR 400.7): the old one's ability doesn't transform it.
#[test]
fn an_ability_does_not_transform_the_card_that_came_back() {
    const KEEPER: &str = "Bloodline Keeper // Lord of Lineage";
    for seats in [2, 4] {
        let mut g = multi(seats);
        let vampires: Vec<ObjId> = (0..5).map(|_| put(&mut g, 0, KEEPER)).collect();
        let keeper = vampires[0];
        act(&mut g, Action::Activate(keeper, 1));
        g.move_card(keeper, Zone::Exile);
        g.move_card(keeper, Zone::Battlefield);
        settle(&mut g);
        assert_eq!(ob(&g, keeper).zone, Zone::Battlefield);
        assert!(!ob(&g, keeper).transformed);
        act(&mut g, Action::Activate(keeper, 1));
        settle(&mut g);
        assert!(ob(&g, keeper).transformed, "its own ability does");
    }
}
