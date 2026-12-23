//! Cards push 4, core lane want4. Scripts in src/scripts/w4_c_want4.rs, engine piece in bolt-core's
//! game/w4c_want4.rs. Table helpers copied from w4_c_mana.rs.
#![allow(dead_code)]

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

/// `n` seats, no lands; seat 0's first main phase on turn 3. Libraries of Plains.
fn game_n(n: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let cmd: Vec<Vec<usize>> = (0..n).map(|_| vec![cid("Kinnan, Bonder Prodigy")]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    g.multi_combat = n > 2;
    g.start_turn(3, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    // No opening hands: each test deals its own.
    for p in 0..n {
        for c in std::mem::take(&mut g.players[p].hand) {
            g.objects[c.0 as usize].zone = Zone::Library;
            g.players[p].library.insert(0, c);
        }
    }
    g
}

/// The opponent the tests aim at: seat 2 of four.
fn far(n: usize) -> usize {
    n / 2
}

/// A permanent for `p`, there since before this turn.
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn puts(g: &mut Game, p: usize, name: &str, k: usize) {
    for _ in 0..k {
        put(g, p, name);
    }
}

fn attach(g: &mut Game, p: usize, gear: &str, to: ObjId) -> ObjId {
    let a = put(g, p, gear);
    let zcc = g.obj(to).zcc;
    g.objects[a.0 as usize].attached_to = Some((to, zcc));
    a
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Whether `name`, put into seat 0's hand of a copy of this game, could be cast.
fn castable(g: &Game, name: &str) -> bool {
    let mut h = g.clone();
    let c = hand(&mut h, 0, name);
    can(&h, Action::Cast(c))
}

/// Answers everything until the stack is empty: the first of `prefer` that's legal, else the first
/// legal action (nothing at priority). Returns the questions asked.
fn settle(g: &mut Game, prefer: &[Action]) -> Vec<(usize, Decision)> {
    let mut asked = Vec::new();
    for _ in 0..500 {
        if g.items.is_empty() && g.triggered.is_empty() && matches!(g.pending, Pending::Priority(_)) {
            return asked;
        }
        if let (Pending::Decide(p), Some(d)) = (&g.pending, &g.decision) {
            asked.push((*p, d.clone()));
        }
        let l = g.legal_actions();
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => prefer.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0]),
        };
        act(g, a);
    }
    panic!("stuck at {:?} {:?}", g.pending, g.decision);
}

fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => g.legal_actions()[0],
    };
    act(g, a);
}

/// Plays on (no attacks or blocks; the first legal answer to anything else) until `done`.
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
        step(g);
    }
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
}

fn asked_may(asked: &[(usize, Decision)]) -> bool {
    asked.iter().any(|(_, d)| *d == Decision::May)
}

#[test]
fn every_want4_lane_card_is_supported() {
    for n in bolt_cards::scripts::W4_C_WANT4_SCRIPTED {
        assert!(set("CMD").unwrap().supported[cid(n)], "{n}");
    }
}

// ---- Elven Passage ----

#[test]
fn elven_passage_untaps_the_land_for_an_elf_you_behold() {
    for n in [2, 4] {
        // Where the Elf is (none, your battlefield, your hand, an opponent's battlefield), your answer, and
        // whether the land untaps.
        for (elf, answer, untaps) in [
            (0, Action::Yes, false),
            (1, Action::Yes, true),
            (1, Action::No, false),
            (2, Action::Yes, true),
            (3, Action::Yes, false),
        ] {
            let mut g = game_n(n);
            let passage = put(&mut g, 0, "Elven Passage");
            match elf {
                1 => {
                    put(&mut g, 0, "Llanowar Elves");
                }
                2 => {
                    hand(&mut g, 0, "Llanowar Elves");
                }
                3 => {
                    put(&mut g, far(n), "Llanowar Elves");
                }
                _ => {}
            }
            // A land you had before stays as it is.
            let old = put(&mut g, 0, "Island");
            g.objects[old.0 as usize].tapped = true;
            let forest = g.add_card(0, cid("Forest"), Zone::Library);
            act(&mut g, Action::Activate(passage, 0));
            assert_eq!(g.obj(passage).zone, Zone::Graveyard, "a cost");
            assert_eq!(g.players[0].life, 39);
            let asked = settle(&mut g, &[Action::Pick(forest), answer]);
            assert_eq!(asked_may(&asked), elf == 1 || elf == 2, "{n} seats, Elf {elf}");
            assert_eq!(g.obj(forest).zone, Zone::Battlefield);
            assert_eq!(g.obj(forest).tapped, !untaps, "{n} seats, Elf {elf}, {answer:?}");
            assert!(g.obj(old).tapped);
        }
    }
}

/// "Untap that land" is a permanent becoming untapped: Mesmeric Orb mills for the land's controller.
#[test]
fn elven_passage_untapping_a_land_is_seen_by_mesmeric_orb() {
    for n in [2, 4] {
        for (answer, milled) in [(Action::Yes, 1), (Action::No, 0)] {
            let mut g = game_n(n);
            let passage = put(&mut g, 0, "Elven Passage");
            put(&mut g, 0, "Llanowar Elves");
            put(&mut g, far(n), "Mesmeric Orb");
            let forest = g.add_card(0, cid("Forest"), Zone::Library);
            let before: Vec<usize> = (0..n).map(|p| g.players[p].library.len()).collect();
            act(&mut g, Action::Activate(passage, 0));
            settle(&mut g, &[Action::Pick(forest), answer]);
            assert_eq!(g.obj(forest).tapped, answer == Action::No);
            for p in 0..n {
                let gone = if p == 0 { 1 + milled } else { 0 }; // the Forest, and a card for the Orb
                assert_eq!(
                    g.players[p].library.len(),
                    before[p] - gone,
                    "{n} seats, seat {p}"
                );
            }
        }
    }
}

// ---- Thranduil's Company ----

#[test]
fn thranduils_company_gives_a_land_drop_with_another_elf() {
    for n in [2, 4] {
        for (other, owner, more) in [
            (None, 0, false),
            (Some("Llanowar Elves"), 0, true),
            (Some("Llanowar Elves"), far(n), false),
            (Some("Grizzly Bears"), 0, false),
        ] {
            let mut g = game_n(n);
            put(&mut g, 0, "Thranduil's Company");
            if let Some(name) = other {
                put(&mut g, owner, name);
            }
            let lands: Vec<ObjId> = (0..3).map(|_| hand(&mut g, 0, "Forest")).collect();
            act(&mut g, Action::PlayLand(lands[0]));
            settle(&mut g, &[]);
            assert_eq!(can(&g, Action::PlayLand(lands[1])), more, "{n} seats, {other:?}");
            if more {
                act(&mut g, Action::PlayLand(lands[1]));
                settle(&mut g, &[]);
                assert!(!can(&g, Action::PlayLand(lands[2])), "one more, not two");
            }
        }
    }
}

#[test]
fn thranduils_company_grows_a_creature_for_each_land() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Thranduil's Company");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, far(n), "Grizzly Bears");
        let land = hand(&mut g, 0, "Forest");
        act(&mut g, Action::PlayLand(land));
        while !matches!(g.pending, Pending::ChooseTarget(0)) {
            act(&mut g, Action::PassPriority);
        }
        assert!(
            !can(&g, Action::Target(Target::Object(theirs))),
            "a creature you control"
        );
        act(&mut g, Action::Target(Target::Object(bears)));
        settle(&mut g, &[]);
        assert_eq!(g.obj(bears).counters, 2);
        assert!(g.keywords(bears).has(Keywords::VIGILANCE));
        let turn = g.turn;
        advance(&mut g, |g| g.turn > turn);
        assert_eq!(g.obj(bears).counters, 2);
        assert!(!g.keywords(bears).has(Keywords::VIGILANCE), "until end of turn");
    }
}

// ---- Tablet of Discovery ----

/// The Tablet cast by seat 0 with `top` on top of the library, its trigger resolved.
fn tablet(n: usize, top: &str) -> (Game, ObjId) {
    let mut g = game_n(n);
    puts(&mut g, 0, "Mountain", 3);
    let card = g.add_card(0, cid(top), Zone::Library);
    let old = graveyard(&mut g, 0, "Ornithopter");
    let t = hand(&mut g, 0, "Tablet of Discovery");
    act(&mut g, Action::Cast(t));
    settle(&mut g, &[]);
    assert_eq!(g.obj(card).zone, Zone::Graveyard, "milled");
    assert!(!can(&g, Action::Cast(old)), "only the card milled");
    (g, card)
}

#[test]
fn tablet_of_discovery_lets_you_cast_the_milled_card_this_turn() {
    for n in [2, 4] {
        let (mut g, bolt) = tablet(n, "Lightning Bolt");
        // The Tablet itself pays: it's untapped.
        assert!(can(&g, Action::Cast(bolt)), "{n} seats");
        let mut later = g.clone();
        act(&mut g, Action::Cast(bolt));
        settle(&mut g, &[Action::Target(Target::Player(far(n)))]);
        assert_eq!(g.players[far(n)].life, 37);
        assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
        puts(&mut g, 0, "Mountain", 1);
        assert!(!can(&g, Action::Cast(bolt)), "once: it's a new object");

        let turn = later.turn;
        advance(&mut later, |g| {
            g.turn == turn + n as u32 && g.step == Step::Main1 && g.pending == Pending::Priority(0)
        });
        assert!(!can(&later, Action::Cast(bolt)), "that turn only");
    }
}

#[test]
fn tablet_of_discovery_lets_you_play_the_milled_land_with_your_land_drop() {
    for n in [2, 4] {
        let (mut g, forest) = tablet(n, "Forest");
        let mut other = g.clone();
        act(&mut g, Action::PlayLand(forest));
        assert_eq!(g.obj(forest).zone, Zone::Battlefield, "{n} seats");
        let more = hand(&mut g, 0, "Forest");
        assert!(!can(&g, Action::PlayLand(more)), "it was the land drop");

        let played = hand(&mut other, 0, "Forest");
        act(&mut other, Action::PlayLand(played));
        assert!(!can(&other, Action::PlayLand(forest)), "no land drop left");
    }
}

/// With Muldrotha, the milled land doesn't use up her land from the graveyard.
#[test]
fn a_land_the_tablet_milled_leaves_muldrothas_permission_unused() {
    let (mut g, forest) = tablet(2, "Forest");
    put(&mut g, 0, "Muldrotha, the Gravetide");
    put(&mut g, 0, "Azusa, Lost but Seeking");
    let other = graveyard(&mut g, 0, "Island");
    act(&mut g, Action::PlayLand(forest));
    assert!(can(&g, Action::PlayLand(other)));
    act(&mut g, Action::PlayLand(other));
    let third = graveyard(&mut g, 0, "Swamp");
    assert!(!can(&g, Action::PlayLand(third)));
}

/// The same for the lands whose way in is a replacement: Scorched Ruins and Lake of the Dead.
#[test]
fn a_land_with_a_replacement_the_tablet_milled_leaves_muldrothas_permission_unused() {
    for n in [2, 4] {
        for name in ["Scorched Ruins", "Lake of the Dead"] {
            let (mut g, land) = tablet(n, name);
            puts(&mut g, 0, "Swamp", 2); // to sacrifice
            put(&mut g, 0, "Muldrotha, the Gravetide");
            put(&mut g, 0, "Azusa, Lost but Seeking");
            let other = graveyard(&mut g, 0, "Island");
            act(&mut g, Action::PlayLand(land));
            settle(&mut g, &[]);
            assert_eq!(g.obj(land).zone, Zone::Battlefield, "{n} seats, {name}");
            assert!(can(&g, Action::PlayLand(other)), "{n} seats, {name}");
            act(&mut g, Action::PlayLand(other));
            let third = graveyard(&mut g, 0, "Swamp");
            assert!(!can(&g, Action::PlayLand(third)), "Muldrotha's one land");
        }
    }
}

/// With Serra Paragon, the milled land doesn't use up her play, and doesn't get what a land played with
/// her has ("When this permanent is put into a graveyard from the battlefield, exile it and you gain 2
/// life.").
#[test]
fn a_land_the_tablet_milled_leaves_serra_paragons_permission_unused() {
    for n in [2, 4] {
        let (mut g, forest) = tablet(n, "Forest");
        put(&mut g, 0, "Serra Paragon");
        put(&mut g, 0, "Azusa, Lost but Seeking");
        let other = graveyard(&mut g, 0, "Island");
        act(&mut g, Action::PlayLand(forest));
        assert_eq!(g.obj(forest).zone, Zone::Battlefield);
        assert!(can(&g, Action::PlayLand(other)), "{n} seats: hers is unused");
        act(&mut g, Action::PlayLand(other));
        let third = graveyard(&mut g, 0, "Swamp");
        assert!(!can(&g, Action::PlayLand(third)), "once each turn");

        let life = g.players[0].life;
        for (c, zone, gained) in [(forest, Zone::Graveyard, 0), (other, Zone::Exile, 2)] {
            g.move_card(c, Zone::Graveyard);
            act(&mut g, Action::PassPriority);
            settle(&mut g, &[]);
            assert_eq!(g.obj(c).zone, zone, "{n} seats");
            assert_eq!(g.players[0].life, life + gained, "{n} seats");
        }
    }
}

#[test]
fn tablet_of_discovery_makes_two_red_for_instants_and_sorceries() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let t = put(&mut g, 0, "Tablet of Discovery");
        assert!(castable(&g, "Lightning Bolt"));
        assert!(castable(&g, "Sol Ring"), "{{R}} for anything");
        assert!(!castable(&g, "Mind Stone"), "never two for an artifact");
        act(&mut g, Action::Activate(t, 0));
        assert!(g.obj(t).tapped && g.items.is_empty(), "a mana ability");
        assert_eq!(g.w4cmana.pool.len(), 2, "{n} seats");
        assert!(castable(&g, "Lightning Bolt"));
        assert!(!castable(&g, "Sol Ring"));
        assert!(!castable(&g, "Mind Stone"));
    }
}

// ---- Arid Archway ----

#[test]
fn arid_archway_surveils_for_another_desert() {
    for n in [2, 4] {
        for (returned, surveils) in [
            ("Desert of the Fervent", true),
            ("Plains", false),
            ("Arid Archway", false), // itself: not another
        ] {
            let mut g = game_n(n);
            put(&mut g, 0, "Desert of the Fervent");
            put(&mut g, 0, "Plains");
            put(&mut g, far(n), "Desert of the Fervent");
            let archway = hand(&mut g, 0, "Arid Archway");
            act(&mut g, Action::PlayLand(archway));
            assert!(g.obj(archway).tapped);
            let back = named(&g, 0, returned)[0];
            let asked = settle(&mut g, &[Action::Pick(back)]);
            assert_eq!(g.obj(back).zone, Zone::Hand, "{n} seats, {returned}");
            assert_eq!(g.players[0].hand, vec![back]);
            let looked = asked
                .iter()
                .any(|(p, d)| *p == 0 && matches!(d, Decision::Surveil { .. }));
            assert_eq!(looked, surveils, "{n} seats, {returned}");
        }
    }
}

/// A second Archway is another Desert.
#[test]
fn arid_archway_surveils_for_a_second_archway() {
    let mut g = game_n(4);
    let first = put(&mut g, 0, "Arid Archway");
    assert!(castable(&g, "Mind Stone"), "{{C}}{{C}}");
    assert!(!castable(&g, "Llanowar Elves"));
    let second = hand(&mut g, 0, "Arid Archway");
    act(&mut g, Action::PlayLand(second));
    let asked = settle(&mut g, &[Action::Pick(first)]);
    assert_eq!(g.obj(first).zone, Zone::Hand);
    assert!(asked.iter().any(|(_, d)| matches!(d, Decision::Surveil { .. })));
}

// ---- The Grey Havens ----

#[test]
fn the_grey_havens_makes_the_colors_of_your_dead_legends() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "The Grey Havens");
        assert!(castable(&g, "Sol Ring"), "{{C}}");
        graveyard(&mut g, 0, "Llanowar Elves"); // not legendary
        graveyard(&mut g, 0, "The Great Henge"); // no creature
        graveyard(&mut g, far(n), "Omnath, Locus of Mana"); // not yours
        put(&mut g, 0, "Omnath, Locus of Mana"); // not in the graveyard
        assert!(!castable(&g, "Llanowar Elves"), "{n} seats");
        graveyard(&mut g, 0, "Omnath, Locus of Mana");
        assert!(castable(&g, "Llanowar Elves"));
        assert!(castable(&g, "Sol Ring"));
        assert!(!castable(&g, "Lightning Bolt"));
        graveyard(&mut g, 0, "Thalia, Guardian of Thraben");
        let bear = hand(&mut g, 0, "Llanowar Elves");
        act(&mut g, Action::Cast(bear));
        settle(&mut g, &[]);
        assert_eq!(g.obj(bear).zone, Zone::Battlefield);
    }
}

/// CR 106.7: what an opponent's Grey Havens could produce, for Exotic Orchard.
#[test]
fn exotic_orchard_sees_the_colors_of_the_grey_havens() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Exotic Orchard");
        put(&mut g, far(n), "The Grey Havens");
        graveyard(&mut g, 0, "Omnath, Locus of Mana"); // yours says nothing about theirs
        assert!(!castable(&g, "Llanowar Elves"), "{n} seats");
        graveyard(&mut g, far(n), "Omnath, Locus of Mana");
        assert!(castable(&g, "Llanowar Elves"), "{n} seats");
    }
}

#[test]
fn the_grey_havens_scries_as_it_enters() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let land = hand(&mut g, 0, "The Grey Havens");
        let top = *g.players[0].library.last().expect("a card");
        act(&mut g, Action::PlayLand(land));
        assert!(!g.obj(land).tapped);
        let asked = settle(&mut g, &[]);
        assert_eq!(asked.len(), 1, "{n} seats: {asked:?}");
        let (p, d) = &asked[0];
        assert_eq!(*p, 0);
        let Decision::Scry { cards, .. } = d else {
            panic!("{d:?}")
        };
        assert_eq!(*cards, vec![top], "one card, the top one");
    }
}

// ---- Jhoira's Familiar ----

#[test]
fn jhoiras_familiar_makes_historic_spells_cheaper() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Plains");
        assert!(!castable(&g, "Mind Stone"));
        let theirs = put(&mut g, far(n), "Jhoira's Familiar");
        assert!(!castable(&g, "Mind Stone"), "spells its controller casts");
        assert!(g.keywords(theirs).has(Keywords::FLYING));
        put(&mut g, 0, "Jhoira's Familiar");
        assert!(castable(&g, "Mind Stone"), "an artifact, {n} seats");
        assert!(castable(&g, "Thalia, Guardian of Thraben"), "legendary");
        assert!(!castable(&g, "Wall of Omens"), "neither");
        put(&mut g, 0, "Jhoira's Familiar");
        assert!(!castable(&g, "Omnath, Locus of Mana"), "generic mana only");
    }
}

// ---- Diamond Pick-Axe ----

#[test]
fn diamond_pick_axe_gives_the_attackers_controller_a_treasure() {
    for n in [2, 4] {
        // Yours on your creature, and yours on an opponent's: "this creature attacks" is that creature's
        // ability, so its controller makes the Treasure (CR 113.8).
        for holder in [0, far(n)] {
            let mut g = game_n(n);
            let bears = put(&mut g, holder, "Grizzly Bears");
            let axe = attach(&mut g, 0, "Diamond Pick-Axe", bears);
            assert!(g.keywords(axe).has(Keywords::INDESTRUCTIBLE));
            assert_eq!((g.power(bears), g.toughness(bears)), (3, 3));
            advance(&mut g, |g| g.pending == Pending::DeclareAttackers(holder));
            let q = if holder == 0 { far(n) } else { 0 };
            let l = g.legal_actions();
            let attack = [Action::AttackPlayer(bears, q), Action::Attack(bears)];
            let attack = attack.into_iter().find(|a| l.contains(a)).expect("can attack");
            act(&mut g, attack);
            act(&mut g, Action::FinishAttacks);
            settle(&mut g, &[]);
            for p in 0..n {
                let k = usize::from(p == holder);
                assert_eq!(
                    named(&g, p, "Treasure").len(),
                    k,
                    "{n} seats, held by {holder}, seat {p}"
                );
            }
        }
    }
}

#[test]
fn diamond_pick_axe_is_equipped_for_two() {
    let mut g = game_n(2);
    puts(&mut g, 0, "Plains", 2);
    let axe = put(&mut g, 0, "Diamond Pick-Axe");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(axe, 0));
    settle(&mut g, &[Action::Target(Target::Object(bears))]);
    assert_eq!(g.obj(axe).attached_to.map(|e| e.0), Some(bears));
    assert_eq!(g.permanents(0).filter(|&x| g.obj(x).tapped).count(), 2);
}

// ---- Tarrian's Soulcleaver ----

#[test]
fn tarrians_soulcleaver_counts_each_artifact_and_creature_once() {
    for n in [2, 4] {
        for (name, owner, to, counters) in [
            ("Llanowar Elves", 0, Zone::Graveyard, 1),
            ("Llanowar Elves", far(n), Zone::Graveyard, 1),
            ("Sol Ring", far(n), Zone::Graveyard, 1),
            ("Memnite", far(n), Zone::Graveyard, 1), // an artifact creature: once
            ("Plains", 0, Zone::Graveyard, 0),
            ("Phyrexian Arena", far(n), Zone::Graveyard, 0),
            ("Llanowar Elves", 0, Zone::Exile, 0),
        ] {
            let mut g = game_n(n);
            let bears = put(&mut g, 0, "Grizzly Bears");
            attach(&mut g, 0, "Tarrian's Soulcleaver", bears);
            assert!(g.keywords(bears).has(Keywords::VIGILANCE));
            let x = put(&mut g, owner, name);
            g.move_card(x, to);
            act(&mut g, Action::PassPriority);
            settle(&mut g, &[]);
            assert_eq!(g.obj(bears).counters, counters, "{n} seats, {name} of {owner}");
        }
    }
}

#[test]
fn tarrians_soulcleaver_ignores_cards_from_elsewhere_and_itself() {
    let mut g = game_n(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let axe = attach(&mut g, 0, "Tarrian's Soulcleaver", bears);
    let c = hand(&mut g, 0, "Memnite");
    g.move_card(c, Zone::Graveyard);
    act(&mut g, Action::PassPriority);
    settle(&mut g, &[]);
    assert_eq!(g.obj(bears).counters, 0, "not from the battlefield");
    g.move_card(axe, Zone::Graveyard);
    act(&mut g, Action::PassPriority);
    settle(&mut g, &[]);
    assert_eq!(g.obj(bears).counters, 0, "another");
}

// ---- Insidious Roots ----

#[test]
fn insidious_roots_makes_one_plant_for_cards_that_leave_together() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Insidious Roots");
        // Neither an opponent's graveyard nor another kind of card.
        for (p, name) in [(far(n), "Grizzly Bears"), (0, "Lightning Bolt")] {
            let c = graveyard(&mut g, p, name);
            g.move_card(c, Zone::Exile);
        }
        act(&mut g, Action::PassPriority);
        settle(&mut g, &[]);
        assert_eq!(named(&g, 0, "Plant").len(), 0, "{n} seats");

        for wave in 1..=2 {
            let cards: Vec<ObjId> = (0..2).map(|_| graveyard(&mut g, 0, "Grizzly Bears")).collect();
            for c in cards {
                g.move_card(c, Zone::Exile);
            }
            act(&mut g, Action::PassPriority);
            settle(&mut g, &[]);
            let plants = named(&g, 0, "Plant");
            assert_eq!(plants.len(), wave, "{n} seats");
            // The counters go on after the new one is there: the first has one more.
            let mut counters: Vec<i32> = plants.iter().map(|&x| g.obj(x).counters).collect();
            counters.sort_unstable();
            assert_eq!(counters, (1..=wave as i32).collect::<Vec<_>>());
            assert_eq!(
                (g.power(plants[0]), g.toughness(plants[0])),
                (wave as i32, wave as i32 + 1)
            );
        }
    }
}

#[test]
fn insidious_roots_lets_creature_tokens_tap_for_any_color() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Insidious Roots");
        put(&mut g, 0, "Grizzly Bears"); // no token
        assert!(!castable(&g, "Lightning Bolt"), "{n} seats");
        let c = graveyard(&mut g, 0, "Grizzly Bears");
        g.move_card(c, Zone::Hand);
        act(&mut g, Action::PassPriority);
        settle(&mut g, &[]);
        let plant = named(&g, 0, "Plant")[0];
        assert!(!castable(&g, "Lightning Bolt"), "summoning sick");
        g.objects[plant.0 as usize].since_turn = 0;
        assert!(castable(&g, "Lightning Bolt"));
        assert!(castable(&g, "Llanowar Elves"));
    }
}

// ---- Innkeeper's Talent ----

/// Seat 0 with the Talent at `level`, gained with mana.
fn talent(n: usize, level: u8) -> (Game, ObjId) {
    let mut g = game_n(n);
    puts(&mut g, 0, "Forest", 5);
    let t = put(&mut g, 0, "Innkeeper's Talent");
    assert!(!can(&g, Action::Activate(t, 1)), "level 2 first");
    for k in 1..level as usize {
        act(&mut g, Action::Activate(t, k - 1));
        settle(&mut g, &[]);
        assert!(!can(&g, Action::Activate(t, k - 1)), "gained");
    }
    assert_eq!(g.class_level(t), level);
    (g, t)
}

#[test]
fn innkeepers_talent_puts_a_counter_at_your_combat() {
    for n in [2, 4] {
        for (level, counters) in [(1, 1), (2, 1), (3, 2)] {
            let (mut g, _) = talent(n, level);
            let bears = put(&mut g, 0, "Grizzly Bears");
            advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
            assert_eq!(g.obj(bears).counters, counters, "{n} seats, level {level}");
            let turn = g.turn;
            advance(&mut g, |g| g.turn == turn + 1 && g.step == Step::Main2);
            assert_eq!(g.obj(bears).counters, counters, "your turn only");
        }
    }
}

/// Level 2: an opponent's Bolt with no mana left for the ward doesn't kill a permanent of yours with a
/// counter; one without a counter, and level 1, give nothing.
#[test]
fn innkeepers_talent_wards_what_has_counters() {
    for n in [2, 4] {
        for (level, counters, mana, dies) in [
            (1, 1, 1, true),
            (2, 0, 1, true),
            (2, 1, 1, false),
            (2, 1, 2, true), // {1} paid
            (3, 1, 1, false),
        ] {
            let (mut g, _) = talent(n, level);
            let q = far(n);
            let bears = put(&mut g, 0, "Grizzly Bears");
            g.objects[bears.0 as usize].counters = counters;
            puts(&mut g, q, "Mountain", mana);
            let bolt = hand(&mut g, q, "Lightning Bolt");
            while g.pending != Pending::Priority(q) {
                act(&mut g, Action::PassPriority);
            }
            act(&mut g, Action::Cast(bolt));
            act(&mut g, Action::Target(Target::Object(bears)));
            settle(&mut g, &[Action::Yes]);
            let dead = g.obj(bears).zone == Zone::Graveyard;
            assert_eq!(dead, dies, "{n} seats: {level} {counters} {mana}");
        }
    }
}

/// Any kind of counter on any permanent, and only its controller's.
#[test]
fn innkeepers_talents_ward_is_for_every_permanent_of_yours() {
    for (owner, tapped_out) in [(0, true), (2, false)] {
        let (mut g, _) = talent(4, 2);
        let q = 1;
        let ring = put(&mut g, owner, "Sol Ring");
        g.objects[ring.0 as usize].kind_counters = 1;
        puts(&mut g, q, "Forest", 2);
        let smash = hand(&mut g, q, "Naturalize");
        while g.pending != Pending::Priority(q) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::Cast(smash));
        act(&mut g, Action::Target(Target::Object(ring)));
        settle(&mut g, &[]);
        let gone = g.obj(ring).zone == Zone::Graveyard;
        assert_eq!(gone, !tapped_out, "owner {owner}");
    }
}

/// Level 3 doubles the counters you put, on anyone's permanents and on players, not the ones others put.
#[test]
fn innkeepers_talent_doubles_the_counters_you_put() {
    for n in [2, 4] {
        for level in [2, 3] {
            let (g, _) = talent(n, level);
            let double = if level == 3 { 2 } else { 1 };
            assert_eq!(g.vorinclex_scale(0, 3), 3 * double, "{n} seats");
            for q in 1..n {
                assert_eq!(g.vorinclex_scale(q, 3), 3, "not halved either");
            }
        }
        // Two of them: four times (CR 616.1).
        let (mut g, _) = talent(n, 3);
        let second = put(&mut g, 0, "Innkeeper's Talent");
        g.objects[second.0 as usize].class_level = 3;
        assert_eq!(g.vorinclex_scale(0, 1), 4);
    }
}

/// Real counters, one kind after another: a player's, a charge counter on your artifact, stun counters on
/// an opponent's creature, a Saga's lore counter.
#[test]
fn innkeepers_talent_doubles_every_kind_of_counter() {
    for n in [2, 4] {
        for (level, k) in [(2, 1), (3, 2)] {
            let (mut g, _) = talent(n, level);
            let hub = hand(&mut g, 0, "Aether Hub");
            act(&mut g, Action::PlayLand(hub));
            settle(&mut g, &[]);
            assert_eq!(g.players[0].energy, k, "{n} seats, level {level}: energy");

            let relic = put(&mut g, 0, "Coalition Relic");
            act(&mut g, Action::Activate(relic, 0));
            settle(&mut g, &[]);
            assert_eq!(
                g.obj(relic).kind_counters,
                k as i32,
                "{n} seats, level {level}: charge"
            );

            let theirs = put(&mut g, far(n), "Grizzly Bears");
            puts(&mut g, 0, "Forest", 6);
            let sweep = hand(&mut g, 0, "Riverwheel Sweep");
            act(&mut g, Action::Cast(sweep));
            settle(&mut g, &[Action::Target(Target::Object(theirs))]);
            assert_eq!(g.obj(theirs).stun, 3 * k as i32, "{n} seats, level {level}: stun");

            puts(&mut g, 0, "Plains", 3);
            let saga = hand(&mut g, 0, "Of Herbs and Stewed Rabbit");
            act(&mut g, Action::Cast(saga));
            settle(&mut g, &[]);
            assert_eq!(u32::from(g.obj(saga).lore), k, "{n} seats, level {level}: lore");
        }
    }
}
