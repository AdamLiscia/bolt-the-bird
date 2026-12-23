//! Lane bugs97: what casting a card with its morph ability is, and isn't (CR 702.37a, 702.37c, 708.4).
//! Table helpers copied from pg_p4_inpool.rs. At 2 and 4 seats.

mod common;

use bolt_cards::set;
use bolt_core::{Action, CommanderOptions, Game, ObjId, Pending, Step, Target, Zone};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// A Commander game on the CMD pool (99 Plains each) with `seats` players, at seat 0's first main
/// phase on turn 3; every seat has five of each basic.
fn table(seats: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let names = [
        "Bello, Bard of the Brambles",
        "Ms. Bumbleflower",
        "Glarb, Calamity's Augur",
        "Kaalia of the Vast",
    ];
    let cmds: Vec<usize> = names[..seats].iter().map(|n| cid(n)).collect();
    let mut g = if seats == 2 {
        Game::new_commander(
            set("CMD").unwrap().defs.clone(),
            [&plains, &plains],
            [cmds[0], cmds[1]],
            7,
            0,
        )
    } else {
        let decks: Vec<&[usize]> = vec![&plains; seats];
        let cm: Vec<&[usize]> = cmds.iter().map(std::slice::from_ref).collect();
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [false; bolt_core::game::MAX_SEATS],
        };
        Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cm, options, 7, 0)
    };
    g.auto_pass = false;
    g.multi_combat = seats > 2;
    for p in 0..seats {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..5 {
                put(&mut g, p, land);
            }
        }
    }
    g.start_turn(3, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    g
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn first(g: &Game) -> Action {
    *g.legal_actions()
        .first()
        .unwrap_or_else(|| panic!("{:?}", g.pending))
}

/// Passes (no attacks, no blocks, the first legal answer to anything else) until `done`.
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..5000 {
        if done(g) {
            return;
        }
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    panic!("never done: {:?} {:?}", g.pending, g.decision);
}

/// Passes priority until the stack is empty, answering questions with `f`.
fn settle(g: &mut Game, f: &mut dyn FnMut(&Game) -> Action) {
    for _ in 0..500 {
        let asking = matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_));
        if g.items.is_empty() && g.triggered.is_empty() && !asking {
            return;
        }
        let a = if asking { f(g) } else { Action::PassPriority };
        act(g, a);
    }
    panic!("didn't settle: {:?} {:?}", g.pending, g.decision);
}

fn supported(name: &str) {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
}

/// Both numbers of seats, with the opponent a test uses.
fn tables() -> [(Game, usize); 2] {
    [(table(2), 1), (table(4), 2)]
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn untapped_lands(g: &Game) -> Vec<ObjId> {
    g.permanents(0)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .collect()
}

/// Seat 0 has `n` untapped lands left: Swamps, Mountains and Forests last.
fn leave_lands(g: &mut Game, n: usize) {
    let lands = untapped_lands(g);
    for &x in &lands[..lands.len() - n] {
        g.objects[x.0 as usize].tapped = true;
    }
}

/// Seat 0 can cast `c` face down for exactly `cost` lands: not with one fewer. It resolves as a 2/2.
fn face_down_for(g: &mut Game, c: ObjId, cost: usize, what: &str) {
    let mut poor = g.clone();
    leave_lands(&mut poor, cost - 1);
    assert!(
        !can(&poor, Action::CastAlternative(c)),
        "{what}: {} lands",
        cost - 1
    );
    leave_lands(g, cost);
    assert!(can(g, Action::CastAlternative(c)), "{what}: {cost} lands");
    act(g, Action::CastAlternative(c));
    assert!(g.obj(c).face_down, "{what}");
    assert_eq!(untapped_lands(g).len(), 0, "{what}");
    settle(g, &mut first);
    assert_eq!(
        (g.obj(c).zone, g.obj(c).face_down),
        (Zone::Battlefield, true),
        "{what}"
    );
    assert_eq!((g.power(c), g.toughness(c)), (2, 2), "{what}");
}

// ---- 1. Another alternative cost ----

#[test]
fn nissas_energy_casts_a_morph_card_face_up() {
    // CR 118.9a: one alternative cost for a spell. Hers isn't morph's, so the card isn't turned face down.
    supported("Nissa, Worldsoul Speaker");
    for (mut g, _) in tables() {
        let nissa = put(&mut g, 0, "Nissa, Worldsoul Speaker");
        g.players[0].energy = 8;
        let c = hand(&mut g, 0, "Krosan Colossus");
        leave_lands(&mut g, 0);
        assert!(!can(&g, Action::CastAlternative(c)), "no mana for morph");
        act(&mut g, Action::CastWith(c, nissa));
        assert!(!g.obj(c).face_down);
        assert_eq!(g.def_of(c).name, "Krosan Colossus");
        assert_eq!(g.players[0].energy, 0);
        settle(&mut g, &mut first);
        assert_eq!((g.obj(c).zone, g.obj(c).face_down), (Zone::Battlefield, false));
        assert_eq!((g.power(c), g.toughness(c)), (9, 9));
    }
}

#[test]
fn morph_beside_nissa_still_turns_the_card_face_down() {
    for (mut g, _) in tables() {
        put(&mut g, 0, "Nissa, Worldsoul Speaker");
        g.players[0].energy = 8;
        let c = hand(&mut g, 0, "Krosan Colossus");
        face_down_for(&mut g, c, 3, "morph");
        assert_eq!(g.players[0].energy, 8);
    }
}

// ---- 2. What looks at the spell sees the face-down one ----

#[test]
fn cost_changes_look_at_the_face_down_spell() {
    // CR 702.37c, 708.4: effects that would apply to a 2/2 creature card with no name, color, subtype or
    // mana cost apply, and not those for the card face up.
    for (helper, card, cost) in [
        ("Jet Medallion", "Grim Haruspex", 3),
        ("Goblin Anarchomancer", "Root Elemental", 3),
        ("Dragonspeaker Shaman", "Imperial Hellkite", 3),
        ("Thalia, Guardian of Thraben", "Zoetic Cavern", 3),
        ("Helm of Awakening", "Grim Haruspex", 2),
        ("Ugin, the Ineffable", "Grim Haruspex", 1),
        ("Ugin, the Ineffable", "Zoetic Cavern", 1),
    ] {
        supported(helper);
        supported(card);
        for (mut g, _) in tables() {
            let x = put(&mut g, 0, helper);
            if g.types_of(x).planeswalker {
                g.objects[x.0 as usize].loyalty = 4;
            }
            let c = hand(&mut g, 0, card);
            face_down_for(&mut g, c, cost, &format!("{card} with {helper}"));
        }
    }
}

#[test]
fn face_up_the_discount_still_counts() {
    for (mut g, _) in tables() {
        put(&mut g, 0, "Jet Medallion");
        let c = hand(&mut g, 0, "Grim Haruspex");
        let mut h = g.clone();
        leave_lands(&mut h, 25);
        act(&mut h, Action::Cast(c));
        assert!(!h.obj(c).face_down);
        assert_eq!(untapped_lands(&h).len(), 25 - 2, "{{2}}{{B}} less {{1}}");
    }
}

#[test]
fn prohibitions_look_at_the_face_down_spell() {
    // Void Winnower: "Your opponents can't cast spells with even mana values." (Zero is even.)
    supported("Void Winnower");
    for (mut g, q) in tables() {
        let c = hand(&mut g, 0, "Grim Haruspex"); // {2}{B}: mana value 3
        assert!(can(&g, Action::Cast(c)) && can(&g, Action::CastAlternative(c)));
        put(&mut g, q, "Void Winnower");
        assert!(can(&g, Action::Cast(c)));
        assert!(!can(&g, Action::CastAlternative(c)));
    }
}

// ---- 3. From wherever it could be cast ----

#[test]
fn morph_works_from_the_top_of_the_library() {
    // CR 702.37a, 702.37c: from any zone it could be cast from, if a 2/2 creature card with no color
    // could be.
    for (helper, card, face_up) in [
        ("Mystic Forge", "Grim Haruspex", false), // colorless spells: the black card only face down
        ("Vizier of the Menagerie", "Grim Haruspex", true), // creature spells
        ("Vizier of the Menagerie", "Zoetic Cavern", false), // and the land card face down
    ] {
        supported(helper);
        for (mut g, _) in tables() {
            let c = g.add_card(0, cid(card), Zone::Library);
            assert!(!can(&g, Action::CastAlternative(c)), "nothing allows it");
            put(&mut g, 0, helper);
            assert_eq!(can(&g, Action::Cast(c)), face_up, "{helper}, {card}");
            face_down_for(&mut g, c, 3, &format!("{card} with {helper}"));
        }
    }
}

#[test]
fn morph_isnt_added_to_another_alternative_cost() {
    // Bolas's Citadel: "If you cast a spell this way, pay life equal to its mana value rather than pay
    // its mana cost." (CR 118.9a)
    supported("Bolas's Citadel");
    for (mut g, _) in tables() {
        let c = g.add_card(0, cid("Grim Haruspex"), Zone::Library);
        put(&mut g, 0, "Bolas's Citadel");
        assert!(can(&g, Action::Cast(c)));
        assert!(!can(&g, Action::CastAlternative(c)));
        // Another permission is enough, and costs no life for the card.
        put(&mut g, 0, "Mystic Forge");
        assert!(can(&g, Action::CastAlternative(c)));
    }
}

#[test]
fn a_commander_with_morph_is_cast_face_down_with_its_tax() {
    supported("Akroma, Angel of Fury");
    for (mut g, _) in tables() {
        let akroma = g.add_card(0, cid("Akroma, Angel of Fury"), Zone::Command);
        g.commanders[0] = Some(akroma);
        g.objects[akroma.0 as usize].command_zone_casts = 1;
        face_down_for(&mut g, akroma, 5, "{3} and the tax");
        assert_eq!(g.obj(akroma).command_zone_casts, 2);
    }
}

#[test]
fn morph_works_from_exile_and_the_graveyard_when_the_card_may_be_cast() {
    supported("Reckless Impulse");
    supported("Yawgmoth's Will");
    for (spell, zone) in [
        ("Reckless Impulse", Zone::Exile),
        ("Yawgmoth's Will", Zone::Graveyard),
    ] {
        for (mut g, _) in tables() {
            let from = if zone == Zone::Exile { Zone::Library } else { zone };
            let c = g.add_card(0, cid("Grim Haruspex"), from);
            assert!(!can(&g, Action::CastAlternative(c)), "{spell}: not yet");
            let s = hand(&mut g, 0, spell);
            act(&mut g, Action::Cast(s));
            settle(&mut g, &mut first);
            assert_eq!(g.obj(c).zone, zone);
            assert!(can(&g, Action::CastAlternative(c)), "{spell}");
            face_down_for(&mut g, c, 3, spell);
        }
    }
}

#[test]
fn casting_only_from_the_hand_still_holds() {
    // Drannith Magistrate: "Your opponents can't cast spells from anywhere other than their hands."
    supported("Drannith Magistrate");
    for (mut g, q) in tables() {
        put(&mut g, 0, "Mystic Forge");
        let c = g.add_card(0, cid("Grim Haruspex"), Zone::Library);
        assert!(can(&g, Action::CastAlternative(c)));
        put(&mut g, q, "Drannith Magistrate");
        assert!(!can(&g, Action::CastAlternative(c)));
        let h = hand(&mut g, 0, "Grim Haruspex");
        assert!(can(&g, Action::CastAlternative(h)));
    }
}

#[test]
fn not_with_a_spell_on_the_stack() {
    for (mut g, _) in tables() {
        put(&mut g, 0, "Mystic Forge");
        let c = g.add_card(0, cid("Grim Haruspex"), Zone::Library);
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Player(1)));
        assert!(!can(&g, Action::CastAlternative(c)));
    }
}
