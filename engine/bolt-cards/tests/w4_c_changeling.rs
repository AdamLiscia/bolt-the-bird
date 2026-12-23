//! Lane changeling: "every creature type" is the creature types and nothing else (CR 205.3g to 205.3q,
//! 702.73a), in every zone, and only creature types are shared, named or counted as such. The engine
//! piece is bolt-core/src/game/w4c_changeling.rs. Helpers copied from w4_c_bugs9.rs, whose tests cover
//! the changelings' own cards.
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
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) | Pending::FreeCast(_)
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

/// Every subtype that isn't a creature type: CR 205.3g (artifact), 205.3h (enchantment), 205.3i (land),
/// 205.3j (planeswalker), 205.3k (spell) and 205.3q (battle).
const OTHER_SUBTYPES: &str = "
Adventure Ajani Aminatou Angrath Arcane Arlinn Arzakon Ashiok Attraction Aura Background Bahamut
Basri Blood Bobblehead Bolas Book Calix Cartouche Case Cave Chandra Class Clue Comet Communicator
Contraption Curse Dack Dakkon Daretti Davriel Dellian Desert Dihada Domri Dovin Dyfed Ellywick
Elminster Elspeth Equipment Estrid Feroz Food Forest Fortification Freyalise Garruk Gate Gideon Gold
Greensleeves Grist Guff Heartwood Huatli Incubator Infinity Island Jace Jared Jaya Jeska Junk Kaito
Karn Kasmina Kaya Kiora Koth Lair Lander Lesson Liliana Locus Lolth Lukka Map Mine Minsc
Mordenkainen Mountain Mutagen Nahiri Narset Niko Nissa Nixilis Oko Omen Plains Plan Planet
Power-Plant Powerstone Quintorius Ral Role Room Rowan Rune Saga Saheeli Samut Sarkhan Serra Shard
Shrine Siege Sifa Sivitri Sorin Spacecraft Sphere Stone Swamp Szat Tamiyo Tasha Teferi Teyo Tezzeret
Thomil Tibalt Tower Town Trap Treasure Tyvar Ugin Urza Urza's Vehicle Venser Vibranium Vivien Vraska
Vronos Will Windgrace Worzel Wrenn Xenagos Yanggu Yanling Zariel";

/// `x` is every creature type, and of the other subtypes only `also`.
fn every_type(g: &Game, x: ObjId, also: &[&str], place: &str) {
    for t in [
        "Shapeshifter",
        "Goblin",
        "Time Lord",
        "Assembly-Worker",
        "Ally",
        "Horror",
    ] {
        assert!(g.has_subtype(x, t), "{place}: {t} (CR 702.73a)");
    }
    for t in OTHER_SUBTYPES.split_whitespace() {
        assert_eq!(g.has_subtype(x, t), also.contains(&t), "{place}: {t}");
    }
}

#[test]
fn a_changeling_is_creature_types_only_in_every_zone() {
    for n in [2, 4] {
        let mut g = multi(n);
        for p in [0, n - 1] {
            for zone in [
                Zone::Battlefield,
                Zone::Hand,
                Zone::Library,
                Zone::Graveyard,
                Zone::Exile,
            ] {
                let x = g.add_card(p, cid("Changeling Outcast"), zone);
                every_type(&g, x, &[], &format!("{n} seats, {zone:?}"));
            }
        }
        let c = hand(&mut g, 0, "Changeling Outcast");
        act(&mut g, Action::Cast(c));
        assert_eq!(g.obj(c).zone, Zone::Stack);
        every_type(&g, c, &[], "a spell");
    }
}

#[test]
fn a_copy_made_a_changeling_is_creature_types_only() {
    for n in [2, 4] {
        let mut g = multi(n);
        let x = put(&mut g, n - 1, "Grizzly Bears");
        assert!(!g.has_subtype(x, "Time Lord"));
        g.objects[x.0 as usize].copy_changeling = true; // Omni-Changeling
        every_type(&g, x, &[], "a copy");
    }
}

#[test]
fn maskwood_nexus_gives_creature_types_only_in_every_zone() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Maskwood Nexus");
        for zone in [
            Zone::Battlefield,
            Zone::Hand,
            Zone::Library,
            Zone::Graveyard,
            Zone::Exile,
        ] {
            let x = g.add_card(0, cid("Grizzly Bears"), zone);
            every_type(&g, x, &[], &format!("{zone:?}"));
            let x = g.add_card(n - 1, cid("Grizzly Bears"), zone);
            assert!(!g.has_subtype(x, "Goblin"), "another player's, {zone:?}");
            let x = g.add_card(0, cid("Smuggler's Copter"), zone);
            assert!(!g.has_subtype(x, "Goblin"), "no creature card, {zone:?}");
        }
    }
}

/// Two Borg Scout Spheres of seat `p`, stationed: Spacecraft creatures with no creature type.
fn spacecraft(g: &mut Game, p: usize) -> [ObjId; 2] {
    [0, 1].map(|_| {
        let x = put(g, p, "Borg Scout Sphere");
        g.objects[x.0 as usize].kind_counters = 6;
        assert!(g.types_of(x).creature && g.has_subtype(x, "Spacecraft"));
        x
    })
}

/// Coat of Arms: "Each creature gets +1/+1 for each other creature on the battlefield that shares at
/// least one creature type with it."
#[test]
fn spacecraft_share_no_creature_type_for_coat_of_arms() {
    for n in [2, 4] {
        let mut g = multi(n);
        let two = spacecraft(&mut g, n - 1);
        let plain = g.power(two[0]);
        put(&mut g, 0, "Coat of Arms");
        assert_eq!(two.map(|x| g.power(x)), [plain; 2], "{n} seats");
        put(&mut g, n - 1, "Maskwood Nexus");
        assert_eq!(two.map(|x| g.power(x)), [plain + 1; 2], "every creature type");
        for x in two {
            every_type(&g, x, &["Spacecraft"], "a Spacecraft creature");
        }
    }
}

/// Two crewed Smuggler's Copters of seat 0's, and the Bear and the Cat that crewed them.
fn copters(g: &mut Game) -> [ObjId; 2] {
    ["Grizzly Bears", "Savannah Lions"].map(|name| {
        let pilot = put(g, 0, name);
        let x = put(g, 0, "Smuggler's Copter");
        act(g, Action::ActivateWith(x, 0, pilot));
        settle(g);
        assert!(g.types_of(x).creature);
        x
    })
}

/// Basalt Ravager deals X damage, "where X is the greatest number of creatures you control that have a
/// creature type in common".
#[test]
fn vehicles_have_no_creature_type_in_common_for_basalt_ravager() {
    for n in [2, 4] {
        for (nexus, x) in [(false, 1), (true, 5)] {
            let mut g = multi(n);
            copters(&mut g);
            if nexus {
                put(&mut g, 0, "Maskwood Nexus");
            }
            let c = hand(&mut g, 0, "Basalt Ravager");
            cast_with(&mut g, c, pick(vec![Target::Player(n - 1)]));
            assert_eq!(life(&g)[n - 1], 40 - x, "{n} seats, Maskwood Nexus: {nexus}");
        }
    }
}

/// Winnowing: "For each player, you choose a creature that player controls. Then each player sacrifices
/// all other creatures they control that don't share a creature type with the chosen creature they
/// control."
#[test]
fn vehicles_share_no_creature_type_for_winnowing() {
    for n in [2, 4] {
        for nexus in [false, true] {
            let mut g = multi(n);
            let two = copters(&mut g);
            if nexus {
                put(&mut g, 0, "Maskwood Nexus");
            }
            let c = hand(&mut g, 0, "Winnowing");
            cast_with(&mut g, c, |g| {
                let a = Action::Pick(two[0]);
                if g.legal_actions().contains(&a) {
                    a
                } else {
                    first(g)
                }
            });
            assert_eq!(g.obj(two[0]).zone, Zone::Battlefield);
            let other = if nexus { Zone::Battlefield } else { Zone::Graveyard };
            assert_eq!(g.obj(two[1]).zone, other, "{n} seats, Maskwood Nexus: {nexus}");
        }
    }
}

/// "Choose a creature type. Destroy all creatures that aren't of the chosen type."
#[test]
fn kindred_dominance_offers_creature_types_only() {
    for n in [2, 4] {
        for name in ["Kindred Dominance", "Kindred Judgment"] {
            let mut g = multi(n);
            let two = copters(&mut g);
            spacecraft(&mut g, n - 1);
            let c = hand(&mut g, 0, name);
            let mut seen: Vec<String> = Vec::new();
            cast_with(&mut g, c, |g| {
                let Some(k) = g.lppb.g13.pick.as_ref() else {
                    return first(g);
                };
                seen = k.options.clone();
                let bear = seen.iter().position(|t| t == "Bear").expect("a Bear is there");
                Action::Mode(bear as u8)
            });
            assert_eq!(seen, ["Bear", "Cat", ""], "{name}, {n} seats");
            assert!(two.iter().all(|&x| g.obj(x).zone == Zone::Graveyard));
            assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1);
        }
    }
}

/// Double Down: "Whenever you cast an outlaw spell, copy that spell."
#[test]
fn a_creature_spell_under_your_maskwood_nexus_is_an_outlaw_spell() {
    for n in [2, 4] {
        for (seat, copies) in [(0, 1), (n - 1, 0)] {
            let mut g = multi(n);
            put(&mut g, 0, "Double Down");
            put(&mut g, seat, "Maskwood Nexus");
            let c = hand(&mut g, 0, "Fire Elemental");
            cast_with(&mut g, c, first);
            assert_eq!(
                tokens(&g, 0, "Fire Elemental").len(),
                copies,
                "seat {seat}'s Nexus"
            );
            // A noncreature spell isn't one.
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
            assert_eq!(life(&g)[1], 37);
        }
    }
}

/// Endless Evil: "When enchanted creature dies, if that creature was a Horror, return this card to its
/// owner's hand."
#[test]
fn a_creature_that_died_under_maskwood_nexus_was_a_horror() {
    for n in [2, 4] {
        for (seat, zone) in [(0, Zone::Hand), (n - 1, Zone::Graveyard)] {
            let mut g = multi(n);
            put(&mut g, seat, "Maskwood Nexus");
            let x = put(&mut g, 0, "Fire Elemental");
            let aura = hand(&mut g, 0, "Endless Evil");
            cast_with(&mut g, aura, pick(vec![Target::Object(x)]));
            g.objects[x.0 as usize].damage = 50;
            act(&mut g, Action::PassPriority);
            settle(&mut g);
            assert_eq!(g.obj(x).zone, Zone::Graveyard);
            assert_eq!(g.obj(aura).zone, zone, "{n} seats, seat {seat}'s Nexus");
        }
    }
}
