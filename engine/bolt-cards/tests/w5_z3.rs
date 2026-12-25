//! Cards push 5, lane Z3: the cards that use engine lane small3's pieces and the "attacks alone" cards
//! (src/scripts/w5_z3.rs). Helpers from handoff/push4/test_helpers.rs and tests/w5_core_small.rs.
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
    Ability, Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step,
    Target, Zone,
};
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
/// turn 3, every player with five of each basic land. Every priority stop is visible. At three or
/// more seats each attacker picks its player.
fn game_n(n: usize) -> Game {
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
            for _ in 0..5 {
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

/// A permanent for `p`, there since before this turn (no summoning sickness).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    put_def(g, p, cid(name))
}

fn put_def(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

/// Adds a made-up card to the game's definitions; its index.
fn made_up(g: &mut Game, d: CardDef) -> usize {
    let mut all = g.defs.to_vec();
    all.push(d);
    g.defs = std::sync::Arc::new(all);
    g.defs.len() - 1
}

/// A vanilla creature with one activated ability ("{0}: You gain 1 life.").
fn gremlin(g: &mut Game, cost: &str) -> usize {
    let mut d = CardDef::creature("Test Gremlin", cost, 2, 2, Keywords::NONE);
    d.subtypes = vec!["Gremlin".to_string()];
    d.activated.push(bolt_core::Activated {
        ability: Ability::new(
            vec![],
            vec![Effect::GainLife {
                who: bolt_core::Who::You,
                n: 1,
            }],
        ),
        ..bolt_core::Activated::default()
    });
    made_up(g, d)
}

fn can_activate(g: &Game, id: ObjId) -> bool {
    g.legal_actions().contains(&Action::Activate(id, 0))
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

/// Answers the first of `want` that's legal (targets or picks), else the first legal action.
fn pick(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn obj(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

/// Passes until `done` (no attacks or blocks; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 5000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// Seat `q`'s turn `turn`, at its first main phase with priority. Played through (cleanup
/// included), not `start_turn`.
fn turn_of(g: &mut Game, turn: u32, q: usize) {
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

/// Passes to the declare attackers decision; the creatures offered as attackers.
fn attackers_offered(g: &mut Game) -> Vec<ObjId> {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Attack(x) | Action::AttackPlayer(x, _) => Some(x),
            _ => None,
        })
        .collect()
}

/// Declares the attacks (creature, seat) and resolves what triggers, answering with `f`.
fn attack_with(g: &mut Game, who: &[(ObjId, usize)], f: impl FnMut(&Game) -> Action) {
    attackers_offered(g);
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

fn attack(g: &mut Game, who: &[(ObjId, usize)]) {
    attack_with(g, who, first);
}

/// Passes until blockers are asked for; the blocks offered then.
fn blocks_offered(g: &mut Game) -> Vec<(ObjId, ObjId)> {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        act(g, Action::PassPriority);
    }
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Block { blocker, attacker } => Some((blocker, attacker)),
            _ => None,
        })
        .collect()
}

/// Moves `p`'s hand to their library.
fn empty_hand(g: &mut Game, p: usize) {
    for c in std::mem::take(&mut g.players[p].hand) {
        g.objects[c.0 as usize].zone = Zone::Library;
        g.players[p].library.insert(0, c);
    }
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

// ---- snow ----

/// Dead of Winter: X = your snow permanents (three: two lands and a snow creature), nonsnow
/// creatures only, everyone's.
#[test]
fn dead_of_winter_shrinks_nonsnow_creatures_by_your_snow_permanents() {
    let mut g = game_n(2);
    put(&mut g, 0, "Snow-Covered Swamp");
    put(&mut g, 0, "Snow-Covered Swamp");
    let priest = put(&mut g, 0, "Priest of the Haunted Edge");
    put(&mut g, 1, "Snow-Covered Swamp"); // not yours
    let bears = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Dead of Winter");
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(mine).zone, Zone::Graveyard, "yours too");
    assert_eq!(pt(&g, angel), (1, 1));
    assert_eq!(pt(&g, priest), (0, 4), "snow: untouched");
}

/// Priest of the Haunted Edge: {T}, sacrifice: -X/-X, X = your snow lands; only as a sorcery.
#[test]
fn priest_of_the_haunted_edge_shrinks_by_your_snow_lands() {
    let mut g = game_n(2);
    put(&mut g, 0, "Snow-Covered Swamp");
    put(&mut g, 0, "Snow-Covered Swamp");
    put(&mut g, 1, "Snow-Covered Swamp");
    let priest = put(&mut g, 0, "Priest of the Haunted Edge");
    let angel = put(&mut g, 1, "Serra Angel");
    assert!(can_activate(&g, priest));
    act(&mut g, Action::Activate(priest, 0));
    run(&mut g, pick(vec![obj(angel)]));
    assert_eq!(g.obj(priest).zone, Zone::Graveyard);
    assert_eq!(
        pt(&g, angel),
        (2, 2),
        "two snow lands of yours (the Priest isn't a land)"
    );
    // Not at instant speed: on the opponent's turn it can't be activated.
    let p2 = put(&mut g, 0, "Priest of the Haunted Edge");
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    assert!(!can_activate(&g, p2), "{:?}", g.pending);
}

/// Spirit of the Aldergard: finds a snow land card; +1/+0 for each OTHER snow permanent you control.
#[test]
fn spirit_of_the_aldergard_finds_a_snow_land_and_grows() {
    let mut g = game_n(2);
    let swamp = g.add_card(0, cid("Snow-Covered Swamp"), Zone::Library);
    let c = hand(&mut g, 0, "Spirit of the Aldergard");
    let mut offered = Vec::new();
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.decision, Some(Decision::Search { .. })) {
            offered = l.clone();
        }
        pick(vec![Action::Pick(swamp)])(g)
    });
    assert!(offered.contains(&Action::Pick(swamp)));
    assert!(
        !offered
            .iter()
            .any(|a| matches!(a, Action::Pick(x) if g.def_of(*x).name == "Plains")),
        "basic Plains isn't snow"
    );
    assert_eq!(g.obj(swamp).zone, Zone::Hand);
    assert_eq!(pt(&g, c), (0, 4), "itself doesn't count");
    put(&mut g, 0, "Snow-Covered Swamp");
    put(&mut g, 0, "Priest of the Haunted Edge");
    put(&mut g, 1, "Snow-Covered Swamp");
    assert_eq!(pt(&g, c), (2, 4));
}

/// Ice-Fang Coatl: draws on entering; deathtouch with three OTHER snow permanents.
#[test]
fn ice_fang_coatl_draws_and_has_deathtouch_with_three_other_snow() {
    let mut g = game_n(2);
    let c = hand(&mut g, 0, "Ice-Fang Coatl");
    let before = g.players[0].hand.len();
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert_eq!(g.players[0].hand.len(), before, "cast one, drew one");
    assert!(g.keywords(c).has(Keywords::FLYING));
    assert!(g.def_of(c).keywords.has(Keywords::FLASH), "flash");
    put(&mut g, 0, "Snow-Covered Swamp");
    put(&mut g, 0, "Snow-Covered Swamp");
    put(&mut g, 1, "Snow-Covered Swamp");
    assert!(!g.keywords(c).has(Keywords::DEATHTOUCH), "two others and itself");
    put(&mut g, 0, "Snow-Covered Swamp");
    assert!(g.keywords(c).has(Keywords::DEATHTOUCH));
}

/// Blizzard Brawl at four seats against the non-adjacent opponent's creature: the fight happens
/// either way; with three snow permanents yours gets +1/+0 and indestructible first.
#[test]
fn blizzard_brawl_fights_and_snow_adds_the_pump() {
    for snow in [false, true] {
        let mut g = game_n(4);
        if snow {
            for _ in 0..3 {
                put(&mut g, 0, "Snow-Covered Forest");
            }
        }
        let bears = put(&mut g, 0, "Grizzly Bears");
        let near = put(&mut g, 1, "Aegis Turtle");
        let ogre = gremlin(&mut g, "{2}");
        let theirs = put_def(&mut g, 2, ogre); // 2/2
        let c = hand(&mut g, 0, "Blizzard Brawl");
        act(&mut g, Action::Cast(c));
        run(&mut g, pick(vec![obj(bears), obj(theirs)]));
        assert_eq!(g.obj(theirs).zone, Zone::Graveyard, "{snow}: they fought");
        assert_eq!(g.obj(near).zone, Zone::Battlefield);
        if snow {
            assert_eq!(g.obj(bears).zone, Zone::Battlefield, "indestructible");
            assert_eq!(g.power(bears), 3);
            assert!(g.keywords(bears).has(Keywords::INDESTRUCTIBLE));
        } else {
            assert_eq!(g.obj(bears).zone, Zone::Graveyard);
        }
    }
}

/// Blizzard Brawl with exactly two snow permanents: no pump, no indestructible; the fight happens.
#[test]
fn blizzard_brawl_two_snow_permanents_are_not_enough() {
    let mut g = game_n(4);
    put(&mut g, 0, "Snow-Covered Forest");
    put(&mut g, 0, "Snow-Covered Forest");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ogre = gremlin(&mut g, "{2}");
    let theirs = put_def(&mut g, 2, ogre); // 2/2
    let c = hand(&mut g, 0, "Blizzard Brawl");
    act(&mut g, Action::Cast(c));
    run(&mut g, pick(vec![obj(bears), obj(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard, "they fought");
    assert_eq!(g.obj(bears).zone, Zone::Graveyard, "no indestructible with two");
}

/// Casts Blizzard Brawl at (`mine`, `theirs`) and stops with it on the stack.
fn brawl_on_stack(g: &mut Game, mine: ObjId, theirs: ObjId) {
    let c = hand(g, 0, "Blizzard Brawl");
    act(g, Action::Cast(c));
    let mut f = pick(vec![obj(mine), obj(theirs)]);
    let mut guard = 0;
    while matches!(
        g.pending,
        Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_)
    ) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        let a = f(g);
        act(g, a);
    }
    assert_eq!(g.obj(c).zone, Zone::Stack);
}

/// Blizzard Brawl partial fizzle: with their creature gone, yours still gets the snow pump and
/// indestructible but there is no fight; with yours gone, theirs is untouched.
#[test]
fn blizzard_brawl_partly_fizzles_when_one_target_leaves() {
    let mut g = game_n(4);
    for _ in 0..3 {
        put(&mut g, 0, "Snow-Covered Forest");
    }
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ogre = gremlin(&mut g, "{2}");
    let theirs = put_def(&mut g, 2, ogre);
    brawl_on_stack(&mut g, bears, theirs);
    g.move_card(theirs, Zone::Graveyard);
    run(&mut g, first);
    assert_eq!(g.power(bears), 3, "still pumped");
    assert!(g.keywords(bears).has(Keywords::INDESTRUCTIBLE));
    assert_eq!(g.obj(bears).damage, 0, "no fight");

    let mut g = game_n(4);
    for _ in 0..3 {
        put(&mut g, 0, "Snow-Covered Forest");
    }
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ogre = gremlin(&mut g, "{2}");
    let theirs = put_def(&mut g, 2, ogre);
    brawl_on_stack(&mut g, bears, theirs);
    g.move_card(bears, Zone::Graveyard);
    run(&mut g, first);
    assert_eq!(g.obj(theirs).zone, Zone::Battlefield);
    assert_eq!(g.obj(theirs).damage, 0, "no fight");
}

// ---- hand picks ----

/// Casts (or activates, with `activate`) a hand pick aimed at `victim`, taking `take`; the cards
/// offered.
fn hand_pick(g: &mut Game, start: Action, victim: usize, take: ObjId) -> Option<Vec<Action>> {
    act(g, start);
    let mut offered = None;
    run(g, |g: &Game| {
        let l = g.legal_actions();
        let target = Action::Target(Target::Player(victim));
        if l.contains(&target) {
            return target;
        }
        if matches!(g.decision, Some(Decision::PickDiscard { .. })) {
            assert_eq!(g.pending, Pending::Decide(0), "the caster chooses");
            offered = Some(l.clone());
            if l.contains(&Action::Pick(take)) {
                return Action::Pick(take);
            }
        }
        l[0]
    });
    offered
}

/// Seat 2's hand: [Plains, Opt, Grizzly Bears, Serra Angel, Pacifism].
fn victim_hand(g: &mut Game) -> [ObjId; 5] {
    empty_hand(g, 2);
    ["Plains", "Opt", "Grizzly Bears", "Serra Angel", "Pacifism"].map(|n| hand(g, 2, n))
}

fn offered_of(offered: &[Action], cards: [ObjId; 5]) -> [bool; 5] {
    cards.map(|c| offered.contains(&Action::Pick(c)))
}

#[test]
fn inquisition_of_kozilek_takes_a_nonland_card_with_mana_value_3_or_less() {
    let mut g = game_n(4);
    let cards = victim_hand(&mut g);
    let c = hand(&mut g, 0, "Inquisition of Kozilek");
    let offered = hand_pick(&mut g, Action::Cast(c), 2, cards[2]).expect("a pick");
    assert_eq!(offered_of(&offered, cards), [false, true, true, false, true]);
    assert_eq!(g.obj(cards[2]).zone, Zone::Graveyard);
    assert_eq!(g.players[2].hand.len(), 4);
    assert_eq!(g.players[1].hand.len(), 7, "the adjacent seat is untouched");
}

#[test]
fn divest_takes_an_artifact_or_creature_card() {
    let mut g = game_n(4);
    let cards = victim_hand(&mut g);
    let c = hand(&mut g, 0, "Divest");
    let offered = hand_pick(&mut g, Action::Cast(c), 2, cards[3]).expect("a pick");
    assert_eq!(offered_of(&offered, cards), [false, false, true, true, false]);
    assert_eq!(g.obj(cards[3]).zone, Zone::Graveyard);
}

/// Mind Slash: {B} and a creature you choose to sacrifice; any card, lands included; target
/// opponent (seat 2 of four).
#[test]
fn mind_slash_sacrifices_a_creature_and_takes_any_card() {
    let mut g = game_n(4);
    let cards = victim_hand(&mut g);
    let slash = put(&mut g, 0, "Mind Slash");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Aegis Turtle");
    let l = g.legal_actions();
    assert!(l.contains(&Action::ActivateWith(slash, 0, a)));
    assert!(
        l.contains(&Action::ActivateWith(slash, 0, b)),
        "the player picks the creature"
    );
    let offered = hand_pick(&mut g, Action::ActivateWith(slash, 0, b), 2, cards[0]).expect("a pick");
    assert_eq!(offered_of(&offered, cards), [true; 5]);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(g.obj(a).zone, Zone::Battlefield);
    assert_eq!(g.obj(cards[0]).zone, Zone::Graveyard);
}

/// Auntie's Sentence and Dai Li Indoctrination's first mode: a nonland permanent card, target
/// opponent (seat 2 of four); Auntie's second mode: -2/-2.
#[test]
fn auntie_s_sentence_takes_a_nonland_permanent_card_or_shrinks() {
    for name in ["Auntie's Sentence", "Dai Li Indoctrination"] {
        let mut g = game_n(4);
        let cards = victim_hand(&mut g);
        let c = hand(&mut g, 0, name);
        let offered = hand_pick(&mut g, Action::CastModal(c, 0), 2, cards[4]).expect("a pick");
        assert_eq!(
            offered_of(&offered, cards),
            [false, false, true, true, true],
            "{name}"
        );
        assert_eq!(g.obj(cards[4]).zone, Zone::Graveyard);
    }
    let mut g = game_n(2);
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Auntie's Sentence");
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, pick(vec![obj(angel)]));
    assert_eq!(pt(&g, angel), (2, 2));
}

/// Dai Li Indoctrination's second mode: earthbend 2.
#[test]
fn dai_li_indoctrination_earthbends_2() {
    let mut g = game_n(2);
    let land = put(&mut g, 0, "Snow-Covered Swamp");
    let c = hand(&mut g, 0, "Dai Li Indoctrination");
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, pick(vec![obj(land)]));
    assert!(g.types_of(land).creature);
    assert_eq!(pt(&g, land), (2, 2));
    assert!(g.keywords(land).has(Keywords::HASTE));
}

// ---- look at the top ----

/// Looks at the top with these cards on top (last = top); the picks offered, taking `take`.
fn commune(g: &mut Game, name: &str, top: &[&str], take: &str) -> (Vec<String>, Vec<ObjId>) {
    let ids: Vec<ObjId> = top.iter().map(|n| g.add_card(0, cid(n), Zone::Library)).collect();
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    let mut offered = Vec::new();
    run(g, |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.decision, Some(Decision::LookPick { .. })) && offered.is_empty() {
            offered = l
                .iter()
                .filter_map(|a| match a {
                    Action::Pick(x) => Some(g.def_of(*x).name.clone()),
                    _ => None,
                })
                .collect();
        }
        let want = l.iter().copied().find(
            |a| matches!(a, Action::Pick(x) if g.def_of(*x).name == take && g.obj(*x).zone == Zone::Library),
        );
        want.unwrap_or(l[0])
    });
    (offered, ids)
}

#[test]
fn commune_with_spirits_offers_an_enchantment_or_land_card() {
    let mut g = game_n(2);
    let (mut offered, ids) = commune(
        &mut g,
        "Commune with Spirits",
        &["Opt", "Pacifism", "Grizzly Bears", "Snow-Covered Swamp"],
        "Pacifism",
    );
    offered.sort();
    assert_eq!(offered, ["Pacifism", "Snow-Covered Swamp"]);
    assert_eq!(g.obj(ids[1]).zone, Zone::Hand);
    let lib = &g.players[0].library;
    assert!(
        lib[..3].contains(&ids[0]) && lib[..3].contains(&ids[2]),
        "the rest on the bottom"
    );
}

#[test]
fn commune_with_beavers_offers_an_artifact_creature_or_land_card() {
    let mut g = game_n(2);
    let (mut offered, ids) = commune(
        &mut g,
        "Commune with Beavers",
        &["Pacifism", "Opt", "Sol Ring", "Grizzly Bears", "Plains"],
        "Sol Ring",
    );
    offered.sort();
    assert_eq!(
        offered,
        ["Grizzly Bears", "Plains", "Sol Ring"],
        "the top three only"
    );
    assert_eq!(g.obj(ids[2]).zone, Zone::Hand);
    assert_eq!(g.obj(ids[1]).zone, Zone::Library, "below the top three");
}

#[test]
fn cowabunga_offers_a_mutant_ninja_turtle_or_land_card() {
    let mut g = game_n(2);
    let (mut offered, ids) = commune(
        &mut g,
        "Cowabunga!",
        &[
            "Aegis Turtle",
            "Ninja of the Deep Hours",
            "Grizzly Bears",
            "Plains",
        ],
        "Ninja of the Deep Hours",
    );
    offered.sort();
    assert_eq!(offered, ["Aegis Turtle", "Ninja of the Deep Hours", "Plains"]);
    assert_eq!(g.obj(ids[1]).zone, Zone::Hand);
}

#[test]
fn ignite_the_beacon_finds_up_to_two_planeswalker_cards() {
    let mut g = game_n(2);
    let walkers: Vec<ObjId> = (0..3)
        .map(|_| g.add_card(0, cid("Liliana of the Veil"), Zone::Library))
        .collect();
    let c = hand(&mut g, 0, "Ignite the Beacon");
    act(&mut g, Action::Cast(c));
    let mut other = false;
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.decision, Some(Decision::Search { .. })) {
            other |= l
                .iter()
                .any(|a| matches!(a, Action::Pick(x) if !walkers.contains(x)));
        }
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Pick(x) if walkers.contains(x)))
            .unwrap_or(l[0])
    });
    assert!(!other, "only planeswalker cards");
    assert_eq!(
        walkers.iter().filter(|&&w| g.obj(w).zone == Zone::Hand).count(),
        2
    );
}

// ---- combat ----

/// Netcaster Spider and Snarespinner: +2/+0 when blocking a flier, not a ground creature.
#[test]
fn netcaster_spider_and_snarespinner_pump_when_blocking_a_flier() {
    for name in ["Netcaster Spider", "Snarespinner"] {
        for flier in [true, false] {
            let mut g = game_n(2);
            let spider = put(&mut g, 1, name);
            let base = g.power(spider);
            let bird = put(&mut g, 0, "Ornithopter");
            let bears = put(&mut g, 0, "Grizzly Bears");
            attack(&mut g, &[(bird, 1), (bears, 1)]);
            blocks_offered(&mut g);
            let attacker = if flier { bird } else { bears };
            act(
                &mut g,
                Action::Block {
                    blocker: spider,
                    attacker,
                },
            );
            act(&mut g, Action::FinishBlocks);
            run(&mut g, first);
            let want = if flier { base + 2 } else { base };
            assert_eq!(g.power(spider), want, "{name} {flier}");
        }
    }
}

/// Sigil of Valor: equip {1}; attacking alone, +1/+1 for each other creature you control.
#[test]
fn sigil_of_valor_pumps_the_lone_attacker() {
    for alone in [true, false] {
        let mut g = game_n(2);
        let sigil = put(&mut g, 0, "Sigil of Valor");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let other = put(&mut g, 0, "Grizzly Bears");
        put(&mut g, 0, "Aegis Turtle");
        put(&mut g, 1, "Aegis Turtle"); // not yours
        act(&mut g, Action::Activate(sigil, 0));
        run(&mut g, pick(vec![obj(bears)]));
        assert!(g.obj(sigil).attached_to.is_some_and(|a| a.0 == bears));
        let who: Vec<(ObjId, usize)> = if alone {
            vec![(bears, 1)]
        } else {
            vec![(bears, 1), (other, 1)]
        };
        attack(&mut g, &who);
        assert_eq!(pt(&g, bears), if alone { (4, 4) } else { (2, 2) }, "{alone}");
        assert_eq!(pt(&g, other), (2, 2));
    }
}

/// Grunn: kicked, five +1/+1 counters; attacking alone doubles it, not with another attacker.
#[test]
fn grunn_kicked_enters_with_counters_and_doubles_when_alone() {
    for alone in [true, false] {
        let mut g = game_n(2);
        let c = hand(&mut g, 0, "Grunn, the Lonely King");
        act(&mut g, Action::CastKicked(c));
        run(&mut g, first);
        assert_eq!(pt(&g, c), (10, 10));
        g.objects[c.0 as usize].since_turn = 0;
        let bears = put(&mut g, 0, "Grizzly Bears");
        let who: Vec<(ObjId, usize)> = if alone {
            vec![(c, 1)]
        } else {
            vec![(c, 1), (bears, 1)]
        };
        attack(&mut g, &who);
        assert_eq!(pt(&g, c), if alone { (20, 20) } else { (10, 10) }, "{alone}");
    }
    let mut g = game_n(2);
    let c = hand(&mut g, 0, "Grunn, the Lonely King");
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert_eq!(pt(&g, c), (5, 5), "not kicked");
}

/// Grunn doesn't trigger when another creature attacks alone.
#[test]
fn grunn_ignores_another_lone_attacker() {
    let mut g = game_n(2);
    let grunn = put(&mut g, 0, "Grunn, the Lonely King");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(bears, 1)]);
    assert_eq!(pt(&g, grunn), (5, 5));
    assert_eq!(pt(&g, bears), (2, 2));
}

/// Akki Ronin: a Samurai (itself) attacking alone: may discard to draw; a non-Samurai doesn't.
#[test]
fn akki_ronin_rummages_when_a_samurai_attacks_alone() {
    for samurai in [true, false] {
        let mut g = game_n(2);
        let ronin = put(&mut g, 0, "Akki Ronin");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let card = hand(&mut g, 0, "Opt");
        let attacker = if samurai { ronin } else { bears };
        let mut asked = false;
        attack_with(&mut g, &[(attacker, 1)], |g: &Game| {
            asked = true;
            let l = g.legal_actions();
            if l.contains(&Action::Discard(card)) {
                Action::Discard(card)
            } else {
                yes_or_first(g)
            }
        });
        assert_eq!(asked, samurai, "{samurai}");
        assert_eq!(g.obj(card).zone == Zone::Graveyard, samurai, "{samurai}");
    }
}

/// Akki Ronin's discard is optional.
#[test]
fn akki_ronin_may_decline() {
    let mut g = game_n(2);
    let ronin = put(&mut g, 0, "Akki Ronin");
    let n = g.players[0].hand.len();
    attack_with(&mut g, &[(ronin, 1)], no_or_first);
    assert_eq!(g.players[0].hand.len(), n);
}

/// Imperial Subduer at four seats: it attacks the non-adjacent opponent alone; you tap a creature
/// you don't control (seat 2's).
#[test]
fn imperial_subduer_taps_a_creature_you_dont_control() {
    let mut g = game_n(4);
    let subduer = put(&mut g, 0, "Imperial Subduer");
    let mine = put(&mut g, 0, "Aegis Turtle");
    let near = put(&mut g, 1, "Grizzly Bears");
    let far = put(&mut g, 2, "Grizzly Bears");
    let mut offered = Vec::new();
    attack_with(&mut g, &[(subduer, 2)], |g: &Game| {
        let l = g.legal_actions();
        offered = l.clone();
        pick(vec![obj(far)])(g)
    });
    assert!(offered.contains(&obj(near)) && offered.contains(&obj(far)));
    assert!(!offered.contains(&obj(mine)));
    assert!(g.obj(far).tapped);
    assert!(!g.obj(near).tapped);
}

/// Tempered in Solitude: a creature attacking alone exiles your top card, playable this turn.
#[test]
fn tempered_in_solitude_exiles_the_top_card_to_play() {
    for alone in [true, false] {
        let mut g = game_n(2);
        put(&mut g, 0, "Tempered in Solitude");
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Aegis Turtle");
        let top = g.add_card(0, cid("Opt"), Zone::Library);
        let who: Vec<(ObjId, usize)> = if alone { vec![(a, 1)] } else { vec![(a, 1), (b, 1)] };
        attack(&mut g, &who);
        assert_eq!(g.obj(top).zone == Zone::Exile, alone, "{alone}");
    }
}

// ---- detain ----

/// Azorius Arrester at four seats: detains the non-adjacent opponent's creature until seat 0's
/// next turn (no attacking, blocking or activating).
#[test]
fn azorius_arrester_detains_until_your_next_turn() {
    let mut g = game_n(4);
    let def = gremlin(&mut g, "{1}{G}");
    let gr = put_def(&mut g, 2, def);
    let near = put_def(&mut g, 1, def);
    let free = put(&mut g, 2, "Aegis Turtle");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Azorius Arrester");
    act(&mut g, Action::Cast(c));
    run(&mut g, pick(vec![obj(gr)]));
    attack(&mut g, &[(mine, 2)]);
    let blocks = blocks_offered(&mut g);
    assert!(!blocks.iter().any(|b| b.0 == gr), "can't block");
    assert!(blocks.iter().any(|b| b.0 == free));
    turn_of(&mut g, 4, 1);
    assert!(can_activate(&g, near), "the adjacent seat's isn't detained");
    turn_of(&mut g, 5, 2);
    assert!(!can_activate(&g, gr), "no activations");
    assert!(!attackers_offered(&mut g).contains(&gr), "can't attack");
    turn_of(&mut g, 9, 2);
    assert!(can_activate(&g, gr), "over once seat 0's turn 7 began");
}

/// Lavinia of the Tenth at four seats: every opponent's nonland permanent with mana value 4 or less
/// is detained; not yours, not mana value 5.
#[test]
fn lavinia_of_the_tenth_detains_each_opponents_cheap_nonland_permanents() {
    let mut g = game_n(4);
    let def = gremlin(&mut g, "{1}{G}");
    let big = gremlin(&mut g, "{4}{G}");
    let seat1 = put_def(&mut g, 1, def);
    let seat2 = put_def(&mut g, 2, def);
    let rock = put(&mut g, 2, "Mind Stone");
    let seat3 = put_def(&mut g, 3, def);
    let large = put_def(&mut g, 3, big);
    let mine = put_def(&mut g, 0, def);
    let c = hand(&mut g, 0, "Lavinia of the Tenth");
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert_eq!(
        g.protection(c),
        [false, false, false, true, false],
        "protection from red"
    );
    assert!(can_activate(&g, mine));
    turn_of(&mut g, 4, 1);
    assert!(!can_activate(&g, seat1));
    turn_of(&mut g, 5, 2);
    assert!(!can_activate(&g, seat2), "the non-adjacent opponent's too");
    assert!(!can_activate(&g, rock), "a detained mana rock (mana value 2)");
    turn_of(&mut g, 6, 3);
    assert!(!can_activate(&g, seat3));
    assert!(can_activate(&g, large), "mana value 5");
    turn_of(&mut g, 8, 1);
    assert!(can_activate(&g, seat1), "over after seat 0's turn 7 began");
    turn_of(&mut g, 9, 2);
    assert!(can_activate(&g, seat2));
    assert!(can_activate(&g, rock));
}

// ---- Death-Priest of Myrkul ----

#[test]
fn death_priest_of_myrkul_pumps_skeletons_vampires_and_zombies_once() {
    let mut g = game_n(2);
    put(&mut g, 0, "Death-Priest of Myrkul");
    let skel = put(&mut g, 0, "Reassembling Skeleton");
    let vamp = put(&mut g, 0, "Vampire Nighthawk");
    let zomb = put(&mut g, 0, "Gravecrawler");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Reassembling Skeleton");
    assert_eq!(pt(&g, skel), (2, 2));
    assert_eq!(pt(&g, vamp), (3, 4));
    assert_eq!(pt(&g, zomb), (3, 2));
    assert_eq!(pt(&g, bears), (2, 2));
    assert_eq!(pt(&g, theirs), (1, 1));
}

fn skeletons(g: &Game, p: usize) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == "Skeleton")
        .collect()
}

/// At your end step, if a creature died this turn, you may pay {1} for a 1/1 black Skeleton.
#[test]
fn death_priest_of_myrkul_makes_a_skeleton_if_a_creature_died() {
    for (died, pay) in [(true, true), (true, false), (false, true)] {
        let mut g = game_n(2);
        put(&mut g, 0, "Death-Priest of Myrkul");
        if died {
            let priest = put(&mut g, 0, "Priest of the Haunted Edge");
            let angel = put(&mut g, 1, "Serra Angel");
            act(&mut g, Action::Activate(priest, 0));
            run(&mut g, pick(vec![obj(angel)]));
        }
        let mut asked = false;
        advance(&mut g, |g| g.step == Step::End);
        run(&mut g, |g: &Game| {
            asked |= matches!(g.decision, Some(Decision::MayPay { .. }));
            if pay {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(asked, died, "{died} {pay}");
        let sk = skeletons(&g, 0);
        assert_eq!(sk.len(), usize::from(died && pay), "{died} {pay}");
        if let Some(&s) = sk.first() {
            let d = g.def_of(s);
            assert_eq!((d.power, d.toughness), (1, 1));
            assert!(d.subtypes.iter().any(|x| x == "Skeleton"));
            assert_eq!(g.colors_of(s), [false, false, true, false, false], "black");
            assert_eq!(pt(&g, s), (2, 2), "the Death-Priest's +1/+1");
        }
    }
}

// ---- support ----

/// Every card of the lane is supported (script lines match the card text).
#[test]
fn every_lane_w5_z3_card_is_supported() {
    for name in bolt_cards::scripts::W5_Z3_SCRIPTED {
        supported(name);
    }
    // Parked: none. Every card on the lane's list is scripted.
}
