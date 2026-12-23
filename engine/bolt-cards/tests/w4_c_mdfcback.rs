//! Push 4 core, lane mdfcback: the backs of Jennifer Walters, Peter Parker and King T'Challa are cast
//! for their own cost, from hand and from the command zone (CR 712.8b, 712.8c, 903.8), and each face
//! has its own mana value (CR 712.6e).

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Game, Keywords, ObjId, Pending, Step, Zone};
use common::{act, obj, resolve_all};

const JENNIFER: &str = "Jennifer Walters // The Sensational She-Hulk";
const PETER: &str = "Peter Parker // Amazing Spider-Man";
const TCHALLA: &str = "King T'Challa // Black Panther, Hope Enduring";

fn cid(name: &str) -> usize {
    let set = set("CMD").unwrap();
    let i = set.index_of(name).unwrap_or_else(|| panic!("{name}"));
    assert!(set.supported[i], "{name}");
    i
}

/// `n` seats at seat 0's first main phase on turn 3, seat 0's commander `commander`; no lands.
/// Commanders go back to the command zone by themselves.
fn game(n: usize, commander: &str) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let mut cmd = vec![vec![cid("Ms. Bumbleflower")]; n];
    cmd[0] = vec![cid(commander)];
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [true; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// Five of each basic land for each player.
fn lands(g: &mut Game) {
    for p in 0..g.n_players as usize {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..5 {
                put(g, p, land);
            }
        }
    }
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Seat 0's tapped lands; they untap.
fn spent(g: &mut Game) -> usize {
    let tapped: Vec<ObjId> = g.permanents(0).filter(|&x| g.obj(x).tapped).collect();
    for &x in &tapped {
        g.objects[x.0 as usize].tapped = false;
    }
    tapped.len()
}

fn murder(g: &mut Game, c: ObjId) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(obj(c)));
    resolve_all(g, &[]);
    spent(g);
}

#[test]
fn each_back_is_cast_from_hand_for_its_own_cost() {
    // The lands for all but one of its mana, the last land, and the back.
    let cases: [(&str, &[&str], &str, &str, (i32, i32)); 3] = [
        (
            JENNIFER,
            &["Forest", "Plains", "Plains", "Plains", "Plains"],
            "Plains",
            "The Sensational She-Hulk",
            (6, 6),
        ),
        (
            PETER,
            &["Forest", "Plains", "Island"],
            "Island",
            "Amazing Spider-Man",
            (4, 4),
        ),
        (
            TCHALLA,
            &["Island", "Plains", "Plains", "Plains", "Plains"],
            "Plains",
            "Black Panther, Hope Enduring",
            (3, 3),
        ),
    ];
    for (card, most, last, back, size) in cases {
        let mut g = game(2, "Ms. Bumbleflower");
        for land in most {
            put(&mut g, 0, land);
        }
        let c = hand(&mut g, 0, card);
        let front = g.def_of(c).cost.mana_value();
        assert!(can(&g, Action::Cast(c)), "{card}: the front");
        assert!(!can(&g, Action::CastModal(c, 1)), "{back}: a land short");
        put(&mut g, 0, last);
        act(&mut g, Action::CastModal(c, 1));
        assert_eq!((g.obj(c).zone, g.def_of(c).name.as_str()), (Zone::Stack, back));
        let own = g.def_of(c).cost.mana_value();
        assert_eq!(
            own as usize,
            most.len() + 1,
            "{back}'s own mana value, on the stack"
        );
        assert_ne!(own, front);
        resolve_all(&mut g, &[]);
        assert_eq!(
            (g.obj(c).zone, g.def_of(c).name.as_str()),
            (Zone::Battlefield, back)
        );
        assert_eq!(g.def_of(c).cost.mana_value(), own);
        assert_eq!((g.power(c), g.toughness(c)), size, "{back}");
        assert_eq!(spent(&mut g), most.len() + 1, "{back}");
        // No Spider: Peter Parker didn't enter, Amazing Spider-Man did.
        assert_eq!(g.creatures(0).count(), 1, "{back}");
        // Anywhere else it's the front again (CR 712.6a).
        g.move_card(c, Zone::Graveyard);
        assert_eq!(g.def_of(c).cost.mana_value(), front);
    }
}

#[test]
fn the_front_still_transforms_and_has_the_backs_mana_value() {
    for card in [JENNIFER, PETER, TCHALLA] {
        let mut g = game(2, "Ms. Bumbleflower");
        lands(&mut g);
        let c = put(&mut g, 0, card);
        let back = g.def_of(c).back.as_ref().unwrap().clone();
        assert_ne!(g.def_of(c).cost, back.cost);
        act(&mut g, Action::Activate(c, 0));
        resolve_all(&mut g, &[]);
        assert_eq!((&g.def_of(c).name, g.def_of(c).cost), (&back.name, back.cost));
    }
}

#[test]
fn black_panther_has_flash_and_she_hulk_does_not() {
    let mut g = game(2, "Ms. Bumbleflower");
    lands(&mut g);
    let king = hand(&mut g, 0, TCHALLA);
    let jen = hand(&mut g, 0, JENNIFER);
    assert!(can(&g, Action::CastModal(jen, 1)));
    while !(g.active == 1 && g.step == Step::Main1 && g.pending == Pending::Priority(0)) {
        let l = g.legal_actions();
        let pass = l.contains(&Action::PassPriority);
        act(&mut g, if pass { Action::PassPriority } else { l[0] });
    }
    assert!(!can(&g, Action::CastModal(jen, 1)) && !can(&g, Action::Cast(jen)));
    assert!(can(&g, Action::Cast(king)));
    act(&mut g, Action::CastModal(king, 1));
    resolve_all(&mut g, &[]);
    assert_eq!(g.def_of(king).name, "Black Panther, Hope Enduring");
    assert!(g.keywords(king).has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn either_face_of_a_commander_is_cast_from_the_command_zone_with_one_tax() {
    for n in [2, 4] {
        let mut g = game(n, JENNIFER);
        lands(&mut g);
        let c = g.commanders[0].unwrap();
        // The back first, without tax: {3}{G}{W}{W}.
        act(&mut g, Action::CastModal(c, 1));
        resolve_all(&mut g, &[]);
        assert_eq!(g.def_of(c).name, "The Sensational She-Hulk");
        assert_eq!(spent(&mut g), 6);
        murder(&mut g, c);
        assert_eq!((g.obj(c).zone, g.obj(c).transformed), (Zone::Command, false));
        // The front, {2} more for the back's cast: {1}{W} and {2}.
        act(&mut g, Action::Cast(c));
        resolve_all(&mut g, &[]);
        assert_eq!(g.def_of(c).name, "Jennifer Walters");
        assert_eq!(spent(&mut g), 4);
        murder(&mut g, c);
        // The back again, {4} more: ten lands, and nine aren't enough.
        let all: Vec<ObjId> = g.permanents(0).collect();
        let white: Vec<ObjId> = all
            .iter()
            .copied()
            .filter(|&x| g.def_of(x).name == "Plains")
            .collect();
        let green = all.iter().copied().filter(|&x| g.def_of(x).name == "Forest");
        let ten: Vec<ObjId> = white.into_iter().chain(green).collect();
        for &x in &all {
            g.objects[x.0 as usize].tapped = !ten.contains(&x) || x == ten[9];
        }
        assert!(can(&g, Action::Cast(c)), "{n} players: {{1}}{{W}} and {{4}}");
        assert!(!can(&g, Action::CastModal(c, 1)), "{n} players: nine lands");
        g.objects[ten[9].0 as usize].tapped = false;
        act(&mut g, Action::CastModal(c, 1));
        assert!(ten.iter().all(|&x| g.obj(x).tapped));
        resolve_all(&mut g, &[]);
        assert_eq!(g.def_of(c).name, "The Sensational She-Hulk");
    }
}

#[test]
fn a_countered_back_face_goes_back_to_the_command_zone_front_up() {
    let mut g = game(2, PETER);
    lands(&mut g);
    let c = g.commanders[0].unwrap();
    act(&mut g, Action::CastModal(c, 1));
    act(&mut g, Action::PassPriority);
    let counter = hand(&mut g, 1, "Counterspell");
    act(&mut g, Action::Cast(counter));
    act(&mut g, Action::Target(obj(c)));
    resolve_all(&mut g, &[]);
    assert_eq!((g.obj(c).zone, g.obj(c).transformed), (Zone::Command, false));
    spent(&mut g);
    act(&mut g, Action::CastModal(c, 1));
    assert_eq!(spent(&mut g), 4 + 2, "that cast counts for the tax");
}

#[test]
fn drannith_magistrate_stops_the_command_zone_but_not_the_hand() {
    let mut g = game(4, JENNIFER);
    lands(&mut g);
    put(&mut g, 2, "Drannith Magistrate");
    let c = g.commanders[0].unwrap();
    let peter = hand(&mut g, 0, PETER);
    assert!(!can(&g, Action::CastModal(c, 1)) && !can(&g, Action::Cast(c)));
    assert!(can(&g, Action::CastModal(peter, 1)));
}

#[test]
fn a_back_face_is_offered_with_what_changes_its_cost() {
    // Thalia taxes the Sword (an artifact), not She-Hulk.
    let mut g = game(2, "Ms. Bumbleflower");
    put(&mut g, 1, "Thalia, Guardian of Thraben");
    let halvar = hand(&mut g, 0, "Halvar, God of Battle // Sword of the Realms");
    let jen = hand(&mut g, 0, JENNIFER);
    for _ in 0..2 {
        put(&mut g, 0, "Plains");
    }
    assert!(!can(&g, Action::CastModal(halvar, 1)), "{{1}}{{W}} and {{1}}");
    put(&mut g, 0, "Plains");
    assert!(can(&g, Action::CastModal(halvar, 1)));
    for land in ["Forest", "Plains", "Plains"] {
        put(&mut g, 0, land);
    }
    assert!(can(&g, Action::CastModal(jen, 1)), "six lands");
    act(&mut g, Action::CastModal(halvar, 1));
    resolve_all(&mut g, &[]);
    assert_eq!(g.def_of(halvar).name, "Sword of the Realms");
    assert_eq!(spent(&mut g), 3);
}

#[test]
fn a_token_copy_of_the_back_has_its_back_up() {
    // CR 707.8a, with Clone Legion on seat 1's creatures.
    let mut g = game(2, "Ms. Bumbleflower");
    lands(&mut g);
    let jen = put(&mut g, 1, JENNIFER);
    g.objects[jen.0 as usize].transformed = true;
    let legion = hand(&mut g, 0, "Clone Legion");
    act(&mut g, Action::Cast(legion));
    act(&mut g, Action::Target(bolt_core::Target::Player(1)));
    resolve_all(&mut g, &[]);
    let mine: Vec<ObjId> = g.creatures(0).collect();
    assert_eq!(mine.len(), 1);
    assert_eq!(g.def_of(mine[0]).name, "The Sensational She-Hulk");
    assert_eq!(g.def_of(mine[0]).cost.mana_value(), 6);
}

const HALVAR: &str = "Halvar, God of Battle // Sword of the Realms";
const TERGRID: &str = "Tergrid, God of Fright // Tergrid's Lantern";
const ARCHAIC: &str = "Wandering Archaic // Explore the Vastlands";

#[test]
fn what_forbids_a_spell_reads_the_face_that_is_cast() {
    // CR 712.8c: (whose permanent, it, the card in seat 0's hand, the front is castable, the back is).
    // Halvar {2}{W}{W} and Sword {1}{W}; Tergrid {3}{B}{B} and Lantern {3}{B}; King {1}{W}{U} and
    // Black Panther {4}{W}{U}; Archaic {5} and Explore, a sorcery for {3}.
    let cases = [
        (0, "Nikya of the Old Ways", HALVAR, true, false),
        (0, "Nikya of the Old Ways", TCHALLA, true, true),
        (0, "Grid Monitor", HALVAR, false, true),
        (0, "Grid Monitor", TCHALLA, false, false),
        (1, "Void Winnower", TERGRID, true, false),
        (1, "Void Winnower", TCHALLA, true, false),
        (1, "Void Winnower", ARCHAIC, true, true),
        (1, "Sanctum Prelate", HALVAR, true, false), // 2 is chosen
        (1, "Sanctum Prelate", ARCHAIC, true, true),
        (0, "Codie, Vociferous Codex", ARCHAIC, false, true),
        (0, "Codie, Vociferous Codex", HALVAR, false, false),
    ];
    for n in [2, 4] {
        for (p, lock, card, front, back) in cases {
            let mut g = game(n, "Ms. Bumbleflower");
            lands(&mut g);
            let c = hand(&mut g, 0, card);
            assert!(
                can(&g, Action::Cast(c)) && can(&g, Action::CastModal(c, 1)),
                "{card}"
            );
            let l = put(&mut g, p, lock);
            g.objects[l.0 as usize].chosen_number = (lock == "Sanctum Prelate").then_some(2);
            assert_eq!(can(&g, Action::Cast(c)), front, "{lock}, {card}: the front");
            assert_eq!(can(&g, Action::CastModal(c, 1)), back, "{lock}, {card}: the back");
        }
    }
}

#[test]
fn what_gives_flash_reads_the_face_that_is_cast() {
    // On seat 1's turn, nothing here is castable without the permanent: (it, the card, front, back).
    let cases = [
        ("Sigarda's Aid", HALVAR, false, true), // an Equipment
        ("Sigarda's Aid", TERGRID, false, false),
        ("Valley Floodcaller", HALVAR, false, true),
        ("Valley Floodcaller", ARCHAIC, false, true),
        ("Valley Floodcaller", JENNIFER, false, false),
    ];
    for (grant, card, front, back) in cases {
        let mut g = game(4, "Ms. Bumbleflower");
        lands(&mut g);
        let c = hand(&mut g, 0, card);
        while !(g.active == 1 && g.step == Step::Main1 && g.pending == Pending::Priority(0)) {
            let l = g.legal_actions();
            let pass = l.contains(&Action::PassPriority);
            act(&mut g, if pass { Action::PassPriority } else { l[0] });
        }
        assert!(!can(&g, Action::Cast(c)) && !can(&g, Action::CastModal(c, 1)));
        put(&mut g, 0, grant);
        assert_eq!(can(&g, Action::Cast(c)), front, "{grant}, {card}: the front");
        assert_eq!(
            can(&g, Action::CastModal(c, 1)),
            back,
            "{grant}, {card}: the back"
        );
    }
}
