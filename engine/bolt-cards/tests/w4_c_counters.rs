//! Cards push 4, engine lane "counters". Scripts in src/scripts/w4_c_counters.rs; the engine's part
//! is bolt-core game/w4c_counters.rs. Helpers copied from tests/w3_c_b.rs.
#![allow(dead_code)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Game, Keywords, ObjId, Pending, Step, Target, Zone};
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
    game_led(n, k, "Bello, Bard of the Brambles")
}

/// `game_with`, player 0's commander being `leader`.
fn game_led(n: usize, k: usize, leader: &str) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n)
        .map(|p| vec![cid(if p == 0 { leader } else { names[p % 2] })])
        .collect();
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
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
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

/// Kills `victim` with player 0's Murder, answering everything after with `f`.
fn murder(g: &mut Game, victim: ObjId, f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(Target::Object(victim)));
    run(g, f);
}

/// Answers `Yes` to the first `yes` questions asked, then `No` (else the first legal action).
fn answers(yes: usize) -> impl FnMut(&Game) -> Action {
    let mut asked = 0;
    move |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) || l.contains(&Action::No) {
            asked += 1;
            if asked <= yes && l.contains(&Action::Yes) {
                return Action::Yes;
            }
            if l.contains(&Action::No) {
                return Action::No;
            }
        }
        l[0]
    }
}

/// Starts seat `q`'s turn `turn` and passes until the first trigger of its upkeep is choosing a
/// target or the upkeep's stack resolves to `Main1`.
fn to_upkeep_target(g: &mut Game, turn: u32, q: usize) {
    g.start_turn(turn, q);
    advance(g, |g| {
        matches!(g.pending, Pending::ChooseTarget(_)) || (g.step == Step::Main1 && g.items.is_empty())
    });
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// A Commander game with only these lands per player (none of the five-of-each).
fn bare(n: usize, lands: &[&str]) -> Game {
    let mut g = game_with(n, 0);
    for p in 0..n {
        for l in lands {
            put(&mut g, p, l);
        }
    }
    g
}

/// Passes priority until something other than the spells cast is on the stack.
fn until_trigger(g: &mut Game, spell: ObjId) {
    let mut guard = 0;
    while g.obj(spell).zone == Zone::Stack {
        guard += 1;
        assert!(guard < 50, "{:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

fn plus(g: &Game, id: ObjId) -> i32 {
    g.obj(id).counters
}

fn is_offered(g: &Game, t: Target) -> bool {
    g.legal_actions().contains(&Action::Target(t))
}

#[test]
fn every_lane_counters_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_COUNTERS_SCRIPTED {
        supported(name);
    }
}

#[test]
fn games_without_these_cards_leave_the_hooks_off() {
    let mut g = multi(4);
    put(&mut g, 0, "Savannah Lions");
    let s = &g.w4c_counters;
    assert!(!s.enters && !s.distributes && !s.draw_step && !s.loyalty && !s.double_strike && !s.remain);
    assert!(s.imprints.is_empty());
}

#[test]
fn hamletback_goliath_grows_for_anyones_creature() {
    let mut g = multi(4);
    let goliath = put(&mut g, 0, "Hamletback Goliath");
    let mine = hand(&mut g, 0, "Savannah Lions");
    cast_with(&mut g, mine, yes_or_first);
    assert_eq!(plus(&g, goliath), 2);
    // "You may": no.
    let again = hand(&mut g, 0, "Llanowar Elves");
    cast_with(&mut g, again, no_or_first);
    assert_eq!(plus(&g, goliath), 2);
    // Another player's, on their turn: its controller is asked.
    advance(&mut g, |g| {
        g.active == 2 && g.step == Step::Main1 && g.pending == Pending::Priority(2)
    });
    let theirs = hand(&mut g, 2, "Grizzly Bears");
    act(&mut g, Action::Cast(theirs));
    let mut asked = Vec::new();
    run(&mut g, |g| {
        if let Pending::Decide(p) = g.pending {
            asked.push(p);
        }
        yes_or_first(g)
    });
    assert_eq!(asked, [0]);
    assert_eq!(plus(&g, goliath), 4);
    // Not for itself.
    let second = hand(&mut g, 2, "Hamletback Goliath");
    cast_with(&mut g, second, yes_or_first);
    assert_eq!(g.obj(second).zone, Zone::Battlefield);
    assert_eq!((plus(&g, goliath), plus(&g, second)), (10, 0));
}

#[test]
fn hamletback_goliath_remembers_a_creature_that_left() {
    let mut g = game2();
    let goliath = put(&mut g, 0, "Hamletback Goliath");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let kill = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(bears));
    until_trigger(&mut g, bears);
    act(&mut g, Action::Cast(kill));
    run(&mut g, |g| {
        let at = Action::Target(Target::Object(bears));
        if g.legal_actions().contains(&at) {
            at
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(plus(&g, goliath), 2, "its power as it last was");
}

#[test]
fn joraga_warcaller_counts_its_kicks_and_leads_elves() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    let lions = put(&mut g, 0, "Savannah Lions");
    let caller = hand(&mut g, 0, "Joraga Warcaller");
    act(&mut g, Action::CastX(caller, 2));
    settle(&mut g);
    assert_eq!((plus(&g, caller), g.power(caller)), (2, 3));
    assert_eq!((g.power(elf), g.toughness(elf)), (3, 3));
    assert_eq!((g.power(theirs), g.power(lions)), (1, 2));
    // Unkicked: no counters, no bonus.
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let caller = hand(&mut g, 0, "Joraga Warcaller");
    act(&mut g, Action::CastX(caller, 0));
    settle(&mut g);
    assert_eq!((plus(&g, caller), g.power(elf)), (0, 1));
}

#[test]
fn haruspex_grows_from_deaths_and_turns_counters_into_mana() {
    let mut g = multi(4);
    let h = put(&mut g, 0, "Haruspex");
    for p in [0, 2] {
        let victim = put(&mut g, p, "Savannah Lions");
        murder(&mut g, victim, first);
    }
    assert_eq!(plus(&g, h), 2);
    let xs: Vec<u8> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::ActivateX { id, x, .. } if id == h => Some(x),
            _ => None,
        })
        .collect();
    assert_eq!(xs.iter().max(), Some(&2), "{xs:?}");
    let before = g.players[0].pool.len();
    act(
        &mut g,
        Action::ActivateX {
            id: h,
            n: 0,
            victim: None,
            x: 2,
        },
    );
    settle(&mut g);
    assert_eq!((plus(&g, h), g.obj(h).tapped), (0, true));
    assert_eq!(g.players[0].pool.len(), before + 2);
}

/// Casts Broodlord with this X, giving `want` (target, counters), and answers the rest.
fn broodlord(g: &mut Game, x: u8, want: &[(ObjId, u8)]) -> ObjId {
    let lord = hand(g, 0, "Broodlord");
    act(g, Action::CastX(lord, x));
    let mut targets = want.to_vec();
    let mut amounts: Vec<u8> = want.iter().map(|w| w.1).collect();
    run(g, |g| match g.pending {
        Pending::Divide(_) => Action::Amount(amounts.remove(0)),
        Pending::ChooseTarget(_) => match targets.first() {
            Some(&(c, _)) => {
                targets.remove(0);
                Action::Target(Target::Object(c))
            }
            None => Action::No,
        },
        _ => first(g),
    });
    assert!(targets.is_empty());
    lord
}

#[test]
fn broodlord_distributes_x_among_other_creatures() {
    let mut g = multi(4);
    let (a, b) = (put(&mut g, 0, "Savannah Lions"), put(&mut g, 0, "Llanowar Elves"));
    let theirs = put(&mut g, 2, "Savannah Lions");
    let before = hand_len(&g, 0);
    let lord = broodlord(&mut g, 5, &[(a, 2), (b, 3)]);
    assert_eq!((plus(&g, lord), plus(&g, a), plus(&g, b)), (5, 2, 3));
    assert_eq!(plus(&g, theirs), 0);
    assert_eq!(hand_len(&g, 0), before + 1, "ravenous drew for five");
}

#[test]
fn broodlord_takes_no_more_targets_than_x() {
    let mut g = game2();
    let (a, b) = (put(&mut g, 0, "Savannah Lions"), put(&mut g, 0, "Llanowar Elves"));
    let before = hand_len(&g, 0);
    let lord = hand(&mut g, 0, "Broodlord");
    act(&mut g, Action::CastX(lord, 1));
    until_trigger(&mut g, lord);
    assert!(is_offered(&g, Target::Object(a)) && is_offered(&g, Target::Object(b)));
    assert!(!is_offered(&g, Target::Object(lord)), "other creatures");
    act(&mut g, Action::Target(Target::Object(a)));
    assert!(!is_offered(&g, Target::Object(b)), "one counter, one target");
    run(&mut g, no_or_first);
    assert_eq!((plus(&g, lord), plus(&g, a), plus(&g, b)), (1, 1, 0));
    assert_eq!(hand_len(&g, 0), before, "no draw under five");
    // X of 0: nothing to distribute, nothing asked.
    let mut g = game2();
    put(&mut g, 0, "Savannah Lions");
    let lord = hand(&mut g, 0, "Broodlord");
    act(&mut g, Action::CastX(lord, 0));
    until_trigger(&mut g, lord);
    assert!(g.items.is_empty() && !matches!(g.pending, Pending::ChooseTarget(_)));
}

#[test]
fn broodlords_counters_come_even_if_it_died() {
    let mut g = game2();
    let a = put(&mut g, 0, "Savannah Lions");
    let kill = hand(&mut g, 0, "Murder");
    let lord = hand(&mut g, 0, "Broodlord");
    act(&mut g, Action::CastX(lord, 3));
    until_trigger(&mut g, lord);
    act(&mut g, Action::Target(Target::Object(a)));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::No);
    }
    act(&mut g, Action::Cast(kill));
    act(&mut g, Action::Target(Target::Object(lord)));
    settle(&mut g);
    assert_eq!(g.obj(lord).zone, Zone::Graveyard);
    assert_eq!(plus(&g, a), 3);
}

#[test]
fn phyrexian_ingester_is_as_much_bigger_as_the_exiled_card() {
    let mut g = multi(4);
    let lions = put(&mut g, 2, "Savannah Lions");
    g.objects[lions.0 as usize].counters = 4; // the card's power, not the creature's
    let ingester = hand(&mut g, 0, "Phyrexian Ingester");
    act(&mut g, Action::Cast(ingester));
    run(&mut g, |g| {
        let at = Action::Target(Target::Object(lions));
        if g.legal_actions().contains(&at) {
            at
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(lions).zone, Zone::Exile);
    assert_eq!((g.power(ingester), g.toughness(ingester)), (5, 4));
    // Another Ingester has no share in it.
    let other = put(&mut g, 0, "Phyrexian Ingester");
    assert_eq!((g.power(other), g.toughness(other)), (3, 3));
}

/// Casts seat 0's Phyrexian Ingester, which exiles `victim`.
fn ingest(g: &mut Game, victim: ObjId) -> ObjId {
    let ingester = hand(g, 0, "Phyrexian Ingester");
    act(g, Action::Cast(ingester));
    run(g, |g| {
        let at = Action::Target(Target::Object(victim));
        if g.legal_actions().contains(&at) {
            at
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(victim).zone, Zone::Exile);
    ingester
}

/// A `*` counts in exile too, for the card's owner (CR 208.2a), whichever way the engine keeps it.
#[test]
fn phyrexian_ingester_counts_the_star_of_the_exiled_card() {
    for (name, power, toughness) in [
        ("Tarmogoyf", 4, 5),                   // artifact, creature, instant, land
        ("Lord of Extinction", 5, 5),          // cards in all graveyards
        ("Consuming Aberration", 3, 3),        // in seat 2's opponents' graveyards
        ("Nighthawk Scavenger", 4, 3),         // 1 + artifact, creature, instant
        ("Lhurgoyf", 2, 3),                    // creature cards in graveyards
        ("Molimo, Maro-Sorcerer", 26, 26),     // seat 2's lands
        ("Serra Avatar", 33, 33),              // seat 2's life
        ("Adeline, Resplendent Cathar", 2, 4), // seat 2's creatures
        ("Rat Colony", 2, 1),                  // "gets +1/+0 for each other Rat" doesn't count
    ] {
        let mut g = multi(4);
        let victim = put(&mut g, 2, name);
        put(&mut g, 2, "Plains");
        for (p, card) in [
            (0, "Sol Ring"),
            (0, "Grizzly Bears"),
            (1, "Lightning Bolt"),
            (2, "Plains"),
            (2, "Grizzly Bears"),
        ] {
            graveyard(&mut g, p, card);
        }
        for _ in 0..2 {
            put(&mut g, 2, "Savannah Lions");
        }
        g.players[2].life = 33;
        let i = ingest(&mut g, victim);
        assert_eq!((g.power(i), g.toughness(i)), (3 + power, 3 + toughness), "{name}");
    }
}

#[test]
fn phyrexian_ingester_keeps_counting_the_star() {
    let mut g = multi(4);
    let goyf = put(&mut g, 2, "Tarmogoyf");
    let i = ingest(&mut g, goyf);
    assert_eq!((g.power(i), g.toughness(i)), (3, 4));
    graveyard(&mut g, 3, "Sol Ring");
    assert_eq!((g.power(i), g.toughness(i)), (4, 5));
}

/// A crewed Vehicle is a creature, but no creature card.
#[test]
fn phyrexian_ingester_gets_nothing_from_a_vehicle() {
    let mut g = game2();
    let copter = put(&mut g, 0, "Smuggler's Copter");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(copter, 0, bears));
    settle(&mut g);
    assert!(g.types_of(copter).creature);
    let i = ingest(&mut g, copter);
    assert_eq!((g.power(i), g.toughness(i)), (3, 3));
}

#[test]
fn phyrexian_ingester_exiles_even_if_it_died() {
    let mut g = game2();
    let lions = put(&mut g, 1, "Savannah Lions");
    let ingester = hand(&mut g, 0, "Phyrexian Ingester");
    act(&mut g, Action::Cast(ingester));
    until_trigger(&mut g, ingester);
    act(&mut g, Action::Target(Target::Object(lions)));
    murder(&mut g, ingester, yes_or_first);
    assert_eq!(g.obj(ingester).zone, Zone::Graveyard);
    assert_eq!(g.obj(lions).zone, Zone::Exile);
}

#[test]
fn righteous_authority_counts_and_feeds_the_creatures_controller() {
    let mut g = multi(4);
    let lions = put(&mut g, 2, "Savannah Lions");
    for _ in 0..3 {
        hand(&mut g, 2, "Plains");
    }
    let aura = hand(&mut g, 0, "Righteous Authority");
    cast_with(&mut g, aura, pick(vec![Target::Object(lions)]));
    let theirs = hand_len(&g, 2) as i32;
    assert_eq!((g.power(lions), g.toughness(lions)), (2 + theirs, 1 + theirs));
    let drawn = |g: &mut Game, p: usize| {
        advance(g, |g| g.active == p && g.step == Step::Upkeep);
        let before = hand_len(g, p);
        advance(g, |g| g.active == p && g.step == Step::Main1);
        hand_len(g, p) - before
    };
    assert_eq!(drawn(&mut g, 1), 1);
    assert_eq!(drawn(&mut g, 2), 2, "one more for the creature's controller");
    assert_eq!(drawn(&mut g, 3), 1);
    assert_eq!(drawn(&mut g, 0), 1, "not the Aura's controller");
}

#[test]
fn balan_takes_every_equipment_and_strikes_twice() {
    let mut g = game2();
    let balan = put(&mut g, 0, "Balan, Wandering Knight");
    let lions = put(&mut g, 0, "Savannah Lions");
    let (a, b) = (put(&mut g, 0, "Bonesplitter"), put(&mut g, 0, "Swiftfoot Boots"));
    let theirs = put(&mut g, 1, "Bonesplitter");
    let zcc = g.obj(lions).zcc;
    g.objects[a.0 as usize].attached_to = Some((lions, zcc)); // from another creature too
    let double = |g: &Game| g.keywords(balan).has(Keywords::DOUBLE_STRIKE);
    assert!(!double(&g));
    act(&mut g, Action::Activate(balan, 0));
    settle(&mut g);
    let to = Some((balan, g.obj(balan).zcc));
    assert_eq!((g.obj(a).attached_to, g.obj(b).attached_to), (to, to));
    assert_eq!(g.obj(theirs).attached_to, None);
    assert!(double(&g));
    g.objects[b.0 as usize].attached_to = None;
    assert!(!double(&g), "one isn't two");
}

#[test]
fn oath_of_gideon_makes_allies_and_adds_loyalty() {
    let mut g = game2();
    let oath = hand(&mut g, 0, "Oath of Gideon");
    cast_with(&mut g, oath, first);
    assert_eq!(tokens(&g, 0, "Kor Ally").len(), 2);
    let ugin = hand(&mut g, 0, "Ugin, the Ineffable");
    cast_with(&mut g, ugin, first);
    assert_eq!(g.obj(ugin).loyalty, 5);
    // The additional counter is doubled with the rest.
    let mut g = game2();
    put(&mut g, 0, "Oath of Gideon");
    put(&mut g, 0, "Doubling Season");
    let ugin = hand(&mut g, 0, "Ugin, the Ineffable");
    cast_with(&mut g, ugin, first);
    assert_eq!(g.obj(ugin).loyalty, 10);
    // Only yours.
    let mut g = game2();
    put(&mut g, 1, "Oath of Gideon");
    let ugin = hand(&mut g, 0, "Ugin, the Ineffable");
    cast_with(&mut g, ugin, first);
    assert_eq!(g.obj(ugin).loyalty, 4);
}

#[test]
fn biomantic_mastery_counts_two_different_players() {
    let mut g = multi(4);
    for (p, n) in [(0, 1), (1, 3), (2, 2)] {
        for _ in 0..n {
            put(&mut g, p, "Savannah Lions");
        }
    }
    let spell = hand(&mut g, 0, "Biomantic Mastery");
    act(&mut g, Action::Cast(spell));
    act(&mut g, Action::Target(Target::Player(2)));
    assert!(!is_offered(&g, Target::Player(2)), "another player");
    act(&mut g, Action::Target(Target::Player(0)));
    let before = hand_len(&g, 0);
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), before + 3);
}

#[test]
fn patagia_viper_stays_only_for_blue() {
    for (lands, stays) in [
        (["Forest", "Forest", "Forest", "Forest"], false),
        (["Forest", "Island", "Island", "Island"], true),
    ] {
        let mut g = bare(2, &lands);
        let viper = hand(&mut g, 0, "Patagia Viper");
        cast_with(&mut g, viper, first);
        assert_eq!(tokens(&g, 0, "Snake").len(), 2);
        assert_eq!(g.obj(viper).zone == Zone::Battlefield, stays, "{lands:?}");
    }
}

/// A face-down Shaper Parasite turned up at `victim`, the choice answered with `answer`.
fn parasite(g: &mut Game, victim: ObjId, answer: Action) {
    let p = hand(g, 0, "Shaper Parasite");
    act(g, Action::CastAlternative(p));
    settle(g);
    assert!(g.obj(p).face_down);
    act(g, Action::Activate(p, 0));
    run(g, |g| {
        let at = Action::Target(Target::Object(victim));
        let l = g.legal_actions();
        if l.contains(&at) {
            at
        } else if l.contains(&answer) {
            answer
        } else {
            l[0]
        }
    });
}

#[test]
fn shaper_parasite_shifts_either_way() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    parasite(&mut g, bears, Action::No);
    assert_eq!((g.power(bears), g.toughness(bears)), (0, 4));
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    parasite(&mut g, bears, Action::Yes);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard, "+2/-2");
}

#[test]
fn component_pouch_fills_and_pays_two_different_colors() {
    // Every roll, against the table: one counter up to 9, two from 10.
    let mut seen = [false; 20];
    for seed in 0.. {
        assert!(seed < 2000, "rolled {seen:?}");
        let mut g = game2();
        let pouch = put(&mut g, 0, "Component Pouch");
        // Ten pairs of colors, then the roll; no counter yet, so only the roll.
        assert!(!g.legal_actions().contains(&Action::Activate(pouch, 0)));
        g.w3cg_seed(seed);
        let roll = g.clone().roll_die(20);
        if std::mem::replace(&mut seen[roll as usize - 1], true) {
            continue;
        }
        act(&mut g, Action::Activate(pouch, 10));
        settle(&mut g);
        let n = if roll <= 9 { 1 } else { 2 };
        assert_eq!(g.obj(pouch).kind_counters, n, "rolled {roll}");
        if seen == [true; 20] {
            break;
        }
    }
    let mut g = game2();
    let pouch = put(&mut g, 0, "Component Pouch");
    g.objects[pouch.0 as usize].kind_counters = 1;
    let before = g.players[0].pool.len();
    act(&mut g, Action::Activate(pouch, 0)); // white and blue
    settle(&mut g);
    assert_eq!((g.obj(pouch).kind_counters, g.obj(pouch).tapped), (0, true));
    let pool: Vec<[bool; 5]> = g.players[0].pool[before..].iter().map(|m| m.colors).collect();
    let (w, u) = (
        [true, false, false, false, false],
        [false, true, false, false, false],
    );
    assert_eq!(pool, [w, u]);
}

#[test]
fn skullbriar_keeps_its_counters_but_not_in_hand() {
    let mut g = game2();
    let s = put(&mut g, 0, "Skullbriar, the Walking Grave");
    g.objects[s.0 as usize].counters = 3;
    murder(&mut g, s, first);
    assert_eq!((g.obj(s).zone, plus(&g, s)), (Zone::Graveyard, 3));
    let back = hand(&mut g, 0, "Reanimate");
    cast_with(&mut g, back, pick(vec![Target::Object(s)]));
    assert_eq!(
        (g.obj(s).zone, plus(&g, s), g.power(s)),
        (Zone::Battlefield, 3, 4)
    );
    let bounce = hand(&mut g, 0, "Unsummon");
    cast_with(&mut g, bounce, pick(vec![Target::Object(s)]));
    assert_eq!((g.obj(s).zone, plus(&g, s)), (Zone::Hand, 0));
    // Another creature's counters cease to exist as always.
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].counters = 3;
    murder(&mut g, bears, first);
    assert_eq!(plus(&g, bears), 0);
}

#[test]
fn skullbriar_grows_as_it_hits_a_player() {
    let mut g = game2();
    let s = put(&mut g, 0, "Skullbriar, the Walking Grave");
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::Attack(s));
    advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    assert_eq!((life(&g), plus(&g, s)), (vec![40, 39], 1));
}

/// "Counters remain" is its own ability: without abilities it keeps none.
#[test]
fn skullbriar_without_abilities_loses_its_counters() {
    let mut g = game2();
    let s = put(&mut g, 0, "Skullbriar, the Walking Grave");
    g.objects[s.0 as usize].counters = 3;
    for name in ["Darksteel Mutation", "Swords to Plowshares"] {
        let c = hand(&mut g, 0, name);
        cast_with(&mut g, c, pick(vec![Target::Object(s)]));
    }
    assert_eq!((g.obj(s).zone, plus(&g, s)), (Zone::Exile, 0));
}

/// Three +1/+1 counters, a stun counter and a flying counter.
fn mark(g: &mut Game, id: ObjId) {
    let o = &mut g.objects[id.0 as usize];
    (o.counters, o.stun) = (3, 1);
    o.keyword_counters = Keywords::FLYING;
}

fn marked(g: &Game, id: ObjId) -> bool {
    let o = g.obj(id);
    (o.counters, o.stun, o.keyword_counters) == (3, 1, Keywords::FLYING)
}

#[test]
fn skullbriar_keeps_every_kind_of_counter_in_exile() {
    let mut g = game2();
    let s = put(&mut g, 0, "Skullbriar, the Walking Grave");
    mark(&mut g, s);
    let swords = hand(&mut g, 0, "Swords to Plowshares");
    cast_with(&mut g, swords, pick(vec![Target::Object(s)]));
    assert_eq!(g.obj(s).zone, Zone::Exile);
    assert!(marked(&g, s));
}

#[test]
fn skullbriar_the_commander_keeps_its_counters_in_the_command_zone() {
    // Straight to the command zone, or by the owner's choice after it died.
    for choice in [false, true] {
        let mut g = game_led(4, 8, "Skullbriar, the Walking Grave");
        g.commander_choice = choice;
        let s = g.commanders[0].expect("a commander");
        cast_with(&mut g, s, first);
        assert_eq!((g.obj(s).zone, plus(&g, s)), (Zone::Battlefield, 0));
        mark(&mut g, s);
        murder(&mut g, s, yes_or_first);
        assert_eq!(g.obj(s).zone, Zone::Command, "choice {choice}");
        assert!(marked(&g, s), "in the command zone, choice {choice}");
        cast_with(&mut g, s, first);
        assert_eq!(g.obj(s).zone, Zone::Battlefield);
        assert!(marked(&g, s), "cast again, choice {choice}");
        assert_eq!(g.power(s), 4);
        assert!(g.keywords(s).has(Keywords::FLYING));
    }
}

#[test]
fn ox_drover_gives_an_opponent_an_ox_as_it_enters() {
    let mut g = multi(4);
    let drover = hand(&mut g, 0, "Ox Drover");
    act(&mut g, Action::Cast(drover));
    until_trigger(&mut g, drover);
    assert!(!is_offered(&g, Target::Player(0)), "an opponent");
    let before = hand_len(&g, 0);
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    let oxen: Vec<usize> = (0..4).map(|p| tokens(&g, p, "Ox").len()).collect();
    assert_eq!(oxen, [0, 0, 1, 0]);
    let ox = tokens(&g, 2, "Ox")[0];
    assert_eq!((g.power(ox), g.toughness(ox)), (2, 4));
    assert_eq!(hand_len(&g, 0), before + 1);
}

#[test]
fn ox_drover_attacks_past_oxen() {
    let mut g = multi(4);
    let drover = put(&mut g, 0, "Ox Drover");
    let lions = put(&mut g, 2, "Savannah Lions");
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    let before = hand_len(&g, 0);
    act(&mut g, Action::AttackPlayer(drover, 2));
    let mut guard = 0;
    while g.pending != Pending::DeclareBlockers(2) {
        guard += 1;
        assert!(guard < 50, "{:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::ChooseTarget(_) => Action::Target(Target::Player(2)),
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    let ox = tokens(&g, 2, "Ox")[0];
    assert_eq!(hand_len(&g, 0), before + 1);
    assert!(!g.obj(drover).tapped, "vigilance");
    let l = g.legal_actions();
    let blocks = |c: ObjId| {
        l.iter()
            .any(|a| matches!(a, Action::Block { blocker, .. } if *blocker == c))
    };
    assert!(blocks(lions) && !blocks(ox), "{l:?}");
}
