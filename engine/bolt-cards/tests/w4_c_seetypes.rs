//! Push 4 core, lane seetypes: "choose a creature type" offers the types of everything the player
//! can see (`Game::creature_types_known_to`), at most 64. Helpers copied from w3_c_e.rs.

mod common;

use std::collections::BTreeSet;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, ObjId, Pending, Step, Target, Zone};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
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
    // No opening hands or draw: each test deals its own.
    for p in 0..n {
        for c in std::mem::take(&mut g.players[p].hand) {
            g.objects[c.0 as usize].zone = Zone::Library;
            g.players[p].library.insert(0, c);
        }
    }
    g
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn add(g: &mut Game, p: usize, name: &str, zone: Zone) -> ObjId {
    g.add_card(p, cid(name), zone)
}

/// Seat 0 plays Secluded Courtyard: the types it offers.
fn offered(g: &mut Game) -> Vec<String> {
    let yard = add(g, 0, "Secluded Courtyard", Zone::Hand);
    act(g, Action::PlayLand(yard));
    assert!(matches!(g.pending, Pending::Decide(0)), "{:?}", g.pending);
    g.creature_type_options()
}

fn has(options: &[String], t: &str) -> bool {
    options.iter().any(|o| o == t)
}

fn assert_sorted(options: &[String]) {
    assert!(options.windows(2).all(|w| w[0] < w[1]), "{options:?}");
}

/// The printed types of the creature cards seat 0 owns and the creatures it controls, sorted: the
/// whole list before this lane, where it was cut at 64.
fn own_types(g: &Game) -> Vec<String> {
    let own: BTreeSet<String> = g
        .objects
        .iter()
        .filter(|o| o.zone != Zone::Gone)
        .filter(|o| o.owner == 0 || (o.zone == Zone::Battlefield && o.controller == 0))
        .filter(|o| g.types_of(o.id).creature)
        .flat_map(|o| g.def_of(o.id).subtypes.clone())
        .collect();
    own.into_iter().collect()
}

/// Gives `p` live creature cards in `zone`, each with a type no earlier one had and none of `skip`,
/// until they have `n` types between them.
fn many_types(g: &mut Game, p: usize, zone: Zone, n: usize, skip: &[String]) -> BTreeSet<String> {
    let cards = set("CMD").unwrap();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for (i, d) in cards.defs.iter().enumerate() {
        if seen.len() >= n {
            break;
        }
        let plain = d.types.creature && !d.types.artifact && !d.types.land && !d.changeling;
        if !cards.supported[i] || !plain || d.subtypes.iter().any(|t| skip.contains(t)) {
            continue;
        }
        if d.subtypes.iter().any(|t| !seen.contains(t)) {
            seen.extend(d.subtypes.iter().cloned());
            g.add_card(p, i, zone);
        }
    }
    assert!(seen.len() >= n, "{} types", seen.len());
    seen
}

fn strings(types: &[&str]) -> Vec<String> {
    types.iter().map(|t| t.to_string()).collect()
}

// ---- What's offered ----

#[test]
fn types_opponents_show_in_public_zones_are_offered() {
    for n in [2, 4] {
        let last = n - 1;
        let mut g = game_n(n);
        put(&mut g, last, "Vampire Nighthawk");
        add(&mut g, last, "Shivan Dragon", Zone::Graveyard);
        let bears = add(&mut g, last, "Grizzly Bears", Zone::Graveyard);
        g.move_card(bears, Zone::Exile);
        let options = offered(&mut g);
        for (t, place) in [
            ("Vampire", "the battlefield"),
            ("Dragon", "a graveyard"),
            ("Bear", "exile"),
            ("Rabbit", "the command zone"),
        ] {
            assert!(has(&options, t), "{n} seats: {t} from {place}, in {options:?}");
        }
        assert_sorted(&options);
        let dragon = options.iter().position(|t| t == "Dragon").unwrap();
        act(&mut g, Action::Mode(dragon as u8));
        let yard = g
            .permanents(0)
            .find(|&x| g.def_of(x).name == "Secluded Courtyard")
            .unwrap();
        assert_eq!(g.obj(yard).chosen_type.as_deref(), Some("Dragon"));
    }
}

#[test]
fn a_creature_spell_on_the_stack_is_offered() {
    let mut g = game_n(2);
    let lions = add(&mut g, 1, "Savannah Lions", Zone::Hand);
    assert!(!has(&g.creature_types_known_to(0), "Cat"));
    g.move_card(lions, Zone::Stack);
    assert!(has(&g.creature_types_known_to(0), "Cat"));
}

#[test]
fn hidden_types_are_not_offered() {
    for n in [2, 4] {
        let last = n - 1;
        let mut g = game_n(n);
        add(&mut g, last, "Vampire Nighthawk", Zone::Hand);
        add(&mut g, last, "Shivan Dragon", Zone::Library);
        let lions = put(&mut g, last, "Savannah Lions");
        g.objects[lions.0 as usize].face_down = true;
        // Face down in exile, as Rev, Tithe Extractor leaves a card.
        let bears = add(&mut g, last, "Grizzly Bears", Zone::Graveyard);
        g.move_card(bears, Zone::Exile);
        let zcc = g.obj(bears).zcc;
        g.face_down_exiled.push((bears, zcc));
        for (t, place) in [
            ("Vampire", "a hand"),
            ("Dragon", "a library"),
            ("Cat", "a face-down permanent"),
            ("Bear", "a face-down exiled card"),
        ] {
            assert!(
                !has(&g.creature_types_known_to(0), t),
                "{n} seats: {t} in {place}"
            );
        }
        // Whoever may play the face-down card may look at it.
        g.objects[bears.0 as usize].playable = Some((0, u32::MAX));
        assert!(has(&offered(&mut g), "Bear"));
    }
}

#[test]
fn an_opponents_permanent_has_the_types_it_has_now() {
    let mut g = game_n(4);
    let bears = put(&mut g, 2, "Grizzly Bears");
    g.objects[bears.0 as usize].subtype_override = Some("Ooze");
    let lions = put(&mut g, 3, "Savannah Lions");
    g.objects[lions.0 as usize].extra_subtypes.push("Zombie");
    let options = offered(&mut g);
    assert!(has(&options, "Ooze") && !has(&options, "Bear"), "{options:?}");
    assert!(has(&options, "Zombie") && has(&options, "Cat"), "{options:?}");
}

#[test]
fn a_permanent_of_your_own_offers_its_printed_types_and_those_it_has_now() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let elf = put(&mut g, 0, "Llanowar Elves"); // Elf Druid
        g.objects[elf.0 as usize].subtype_override = Some("Elk"); // as Oko leaves it
        let ghoul = put(&mut g, 0, "Diregraf Ghoul");
        g.objects[ghoul.0 as usize].extra_subtypes.push("Dragon");
        assert!(g.has_subtype(elf, "Elk") && !g.has_subtype(elf, "Elf"));
        let options = offered(&mut g);
        for t in ["Elk", "Elf", "Druid", "Zombie", "Dragon"] {
            assert!(has(&options, t), "{n} seats: {t} in {options:?}");
        }
        assert_sorted(&options);
    }
}

/// The player sees no type that the old list lacked: the old list, in its order.
#[test]
fn with_nothing_new_to_see_the_list_is_the_old_one() {
    for n in [2, 4] {
        let mut g = game_n(n);
        add(&mut g, 0, "Ms. Bumbleflower", Zone::Library); // the opponents' commander, too
        add(&mut g, 0, "Vampire Nighthawk", Zone::Hand);
        put(&mut g, 0, "Llanowar Elves");
        add(&mut g, 0, "Shivan Dragon", Zone::Library);
        put(&mut g, n - 1, "Llanowar Elves");
        let own = own_types(&g);
        assert_eq!(offered(&mut g), own, "{n} seats");
    }
}

// ---- More than 64: 48 places for the player's own types, 16 for opponents' permanents ----

#[test]
fn above_64_the_most_common_types_of_both_sides_are_offered() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let tribes = strings(&["Zombie", "Vampire", "Shaman"]);
        let mine = many_types(&mut g, 0, Zone::Library, 40, &tribes);
        let skip: Vec<String> = mine.iter().chain(&tribes).cloned().collect();
        many_types(&mut g, n - 1, Zone::Graveyard, 30, &skip);
        for _ in 0..3 {
            put(&mut g, 0, "Diregraf Ghoul"); // Zombie
            put(&mut g, n - 1, "Vampire Nighthawk");
        }
        let own = own_types(&g);
        assert!(own.len() < 64);
        let options = offered(&mut g);
        assert_eq!(options.len(), 64, "{n} seats");
        assert_sorted(&options);
        assert!(own.iter().all(|t| has(&options, t)), "all of the player's own");
        assert!(has(&options, "Zombie") && has(&options, "Vampire"), "{options:?}");
    }
}

/// Seat 0 with 70 types and more of its own, three Zombies and a changeling among them.
fn many_own_types(g: &mut Game) {
    many_types(
        g,
        0,
        Zone::Library,
        70,
        &strings(&["Zombie", "Vampire", "Shaman"]),
    );
    for _ in 0..3 {
        put(g, 0, "Diregraf Ghoul");
    }
    put(g, 0, "Chomping Changeling");
}

#[test]
fn a_changeling_deck_still_offers_an_opponents_tribe() {
    for n in [2, 4] {
        let mut g = game_n(n);
        many_own_types(&mut g);
        for _ in 0..3 {
            put(&mut g, n - 1, "Vampire Nighthawk"); // Vampire Shaman
        }
        let own = own_types(&g);
        let options = offered(&mut g);
        assert_eq!(options.len(), 64);
        assert_sorted(&options);
        assert!(
            has(&options, "Zombie"),
            "last in the alphabet, first by number: {options:?}"
        );
        assert!(has(&options, "Vampire") && has(&options, "Shaman"), "{options:?}");
        let mine = options.iter().filter(|t| own.contains(t)).count();
        assert_eq!(mine, 62, "the places opponents don't need are the player's");
    }
}

#[test]
fn sixteen_places_are_kept_for_opponents_permanents() {
    let mut g = game_n(4);
    many_own_types(&mut g);
    let own = own_types(&g);
    // Twenty types and more that seat 0 doesn't have, on seat 2's battlefield, and three Vampires.
    let skip: Vec<String> = own
        .iter()
        .cloned()
        .chain(strings(&["Vampire", "Shaman"]))
        .collect();
    many_types(&mut g, 2, Zone::Battlefield, 20, &skip);
    for _ in 0..3 {
        put(&mut g, 2, "Vampire Nighthawk");
    }
    let options = g.creature_types_known_to(0);
    assert_eq!(options.len(), 64);
    assert_sorted(&options);
    let mine = options.iter().filter(|t| own.contains(t)).count();
    assert_eq!(mine, 48, "{options:?}");
    assert!(has(&options, "Zombie") && has(&options, "Vampire"), "{options:?}");
}

// ---- Cards that added to the list themselves ----

/// Casts `name` (at `target`) and stops at its creature type choice.
fn cast_to_choice(g: &mut Game, name: &str, target: Option<usize>) -> Vec<String> {
    let c = add(g, 0, name, Zone::Hand);
    act(g, Action::Cast(c));
    if let Some(q) = target {
        act(g, Action::Target(Target::Player(q)));
    }
    while !matches!(g.pending, Pending::Decide(0)) {
        act(g, Action::PassPriority);
    }
    match g.decision.clone() {
        Some(
            Decision::LpVPactCreatureType { options, .. } | Decision::ChooseCreatureType { options, .. },
        ) => options,
        d => panic!("{d:?}"),
    }
}

#[test]
fn pact_of_the_serpent_offers_the_same_list() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 1, "Vampire Nighthawk");
        add(&mut g, n - 1, "Shivan Dragon", Zone::Graveyard);
        let options = cast_to_choice(&mut g, "Pact of the Serpent", Some(1));
        assert!(has(&options, "Vampire") && has(&options, "Dragon"), "{options:?}");
        assert_eq!(options, g.creature_types_known_to(0), "{n} seats");
    }
    let mut g = game_n(4);
    many_own_types(&mut g);
    put(&mut g, 2, "Vampire Nighthawk");
    let options = cast_to_choice(&mut g, "Pact of the Serpent", Some(0));
    assert_eq!(options.len(), 64);
    assert!(has(&options, "Zombie") && has(&options, "Vampire"), "{options:?}");
}

#[test]
fn harmonized_crescendo_still_offers_the_types_of_kindred_permanents() {
    let mut g = game_n(4);
    put(&mut g, 0, "Bitterblossom");
    put(&mut g, 2, "Vampire Nighthawk");
    assert!(!has(&g.creature_types_known_to(0), "Faerie"), "not a creature");
    let options = cast_to_choice(&mut g, "Harmonized Crescendo", None);
    assert!(has(&options, "Faerie") && has(&options, "Vampire"), "{options:?}");
}

// ---- Only creature types, whole, and Kindred cards' too (CR 205.3) ----

/// The player's own cards and what opponents show: artifact, enchantment and land types aren't creature
/// types (CR 205.3g to 205.3i).
#[test]
fn other_subtypes_of_creatures_are_not_offered() {
    for n in [2, 4] {
        for owner in [0, n - 1] {
            let mut g = game_n(n);
            put(&mut g, owner, "Goldhound"); // Treasure Dog
            put(&mut g, owner, "Komainu Battle Armor"); // Equipment Dog
            put(&mut g, owner, "Go-Shintai of Shared Purpose"); // Shrine
            add(&mut g, owner, "Summon: Bahamut", Zone::Graveyard); // Saga Dragon
            let ship = put(&mut g, owner, "Hearthhull, the Worldseed"); // Spacecraft
            g.objects[ship.0 as usize].kind_counters = 20;
            assert!(g.types_of(ship).creature, "stationed");
            let options = offered(&mut g);
            assert!(has(&options, "Dog") && has(&options, "Dragon"), "{options:?}");
            for t in ["Treasure", "Equipment", "Shrine", "Saga", "Spacecraft"] {
                assert!(
                    !has(&options, t),
                    "{n} seats, player {owner}'s: {t} in {options:?}"
                );
            }
        }
    }
}

/// The player's deck counts without being seen, and not with its other subtypes.
#[test]
fn other_subtypes_of_cards_in_your_deck_are_not_offered() {
    let mut g = game_n(4);
    add(&mut g, 0, "Goldhound", Zone::Library);
    add(&mut g, 0, "Go-Shintai of Shared Purpose", Zone::Hand);
    let options = offered(&mut g);
    assert!(has(&options, "Dog"), "{options:?}");
    assert!(
        !has(&options, "Treasure") && !has(&options, "Shrine"),
        "{options:?}"
    );
}

/// "One creature type is two words long: Time Lord." (CR 205.3m)
#[test]
fn time_lord_is_one_type() {
    for owner in [0, 3] {
        let mut g = game_n(4);
        let doctor = put(&mut g, owner, "The Second Doctor");
        assert!(g.has_subtype(doctor, "Time Lord") && g.has_subtype(doctor, "Doctor"));
        assert!(!g.has_subtype(doctor, "Time") && !g.has_subtype(doctor, "Lord"));
        let options = offered(&mut g);
        assert!(
            has(&options, "Time Lord") && has(&options, "Doctor"),
            "{options:?}"
        );
        assert!(!has(&options, "Time") && !has(&options, "Lord"), "{options:?}");
    }
}

/// "Creatures and kindreds share their lists of subtypes" (CR 205.3m): for "a spell of the chosen type".
#[test]
fn types_only_kindred_cards_have_are_offered_where_they_count() {
    for n in [2, 4] {
        let mut g = game_with(n, 10);
        add(&mut g, 0, "All Is Dust", Zone::Library); // Kindred Sorcery, Eldrazi
        put(&mut g, n - 1, "Bitterblossom"); // Kindred Enchantment, Faerie
        add(&mut g, n - 1, "Boggart Mischief", Zone::Hand); // Kindred Enchantment, Goblin: not seen
        let options = cast_to_choice(&mut g, "Reflections of Littjara", None);
        assert!(has(&options, "Eldrazi") && has(&options, "Faerie"), "{options:?}");
        assert!(!has(&options, "Goblin"), "{options:?}");
        assert_sorted(&options);
        let i = options.iter().position(|t| t == "Eldrazi").unwrap();
        act(&mut g, Action::Mode(i as u8));
        let littjara = g
            .permanents(0)
            .find(|&x| g.def_of(x).name == "Reflections of Littjara")
            .unwrap();
        assert_eq!(g.obj(littjara).chosen_type.as_deref(), Some("Eldrazi"));
    }
}

/// Lands that only look at creatures don't offer them.
#[test]
fn kindred_types_are_not_offered_where_only_creatures_count() {
    let mut g = game_n(4);
    add(&mut g, 0, "All Is Dust", Zone::Library);
    assert!(!has(&offered(&mut g), "Eldrazi"));
}
