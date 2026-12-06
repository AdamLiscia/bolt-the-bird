//! Mac lane F: Cloud Strife (NL 398, equipment voltron). One behaviour test (or a few) per card;
//! the engine pieces are in bolt-core/src/game/lp_f.rs.
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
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

/// A Commander game on the CMD pool (99 Plains each), at player 0's first main phase on turn 3,
/// five of each basic for both players.
fn table() -> Game {
    let plains = vec![cid("Plains"); 99];
    let mut g = Game::new_commander(
        set("CMD").unwrap().defs.clone(),
        [&plains, &plains],
        [cid("Bello, Bard of the Brambles"), cid("Ms. Bumbleflower")],
        7,
        0,
    );
    g.auto_pass = false;
    for p in 0..2 {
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
    g.add_card(p, cid(name), Zone::Battlefield)
}

/// A permanent that has been under its controller's control since their turn began.
fn ready(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = put(g, p, name);
    g.objects[c.0 as usize].since_turn = 0;
    c
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn grave(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

/// Adds a card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Passes (no attacks, no blocks, the first legal answer to anything else) until `done`.
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    while !done(g) {
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => *g
                .legal_actions()
                .first()
                .unwrap_or_else(|| panic!("{:?}", g.pending)),
        };
        act(g, a);
    }
}

fn untap_lands(g: &mut Game, p: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    for l in lands {
        g.objects[l.0 as usize].tapped = false;
    }
}

/// Untaps the lands of the card's owner, then casts `card` and resolves (common::play).
fn play(g: &mut Game, card: ObjId, targets: &[Target], answers: &[Action]) {
    let p = g.obj(card).controller;
    untap_lands(g, p);
    common::play(g, card, false, targets, answers);
}

/// Attaches Equipment `e` to `c` directly (setup).
fn equip_to(g: &mut Game, e: ObjId, c: ObjId) {
    let zcc = g.obj(c).zcc;
    g.objects[e.0 as usize].attached_to = Some((c, zcc));
}

/// Goes to player 0's declare attackers step and attacks with `attackers`.
fn attack(g: &mut Game, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

fn pt(g: &Game, c: ObjId) -> (i32, i32) {
    (g.power(c), g.toughness(c))
}

fn kw(g: &Game, c: ObjId, k: Keywords) -> bool {
    g.keywords(c).has(k)
}

fn tokens(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p)
        .filter(|&c| g.def_of(c).token && g.def_of(c).name == name)
        .count()
}

/// The number of untapped lands `p` controls.
fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// The index of the activated ability of `id` whose action is offered and that's an equip
/// ability (its only effect attaches the source).
fn equip_ability(g: &Game, id: ObjId) -> Option<usize> {
    g.legal_actions().into_iter().find_map(|a| match a {
        Action::Activate(x, n) if x == id => Some(n),
        _ => None,
    })
}

/// Player 0 activates equip ability `n` of `e` targeting `c` with untapped lands, resolving it.
/// Returns the number of lands it tapped.
fn equip(g: &mut Game, e: ObjId, n: usize, c: ObjId) -> usize {
    untap_lands(g, 0);
    let before = untapped_lands(g, 0);
    act(g, Action::Activate(e, n));
    act(g, Action::Target(obj(c)));
    let spent = before - untapped_lands(g, 0);
    resolve_all(g, &[]);
    spent
}

#[test]
fn every_lane_lp_f_card_is_supported() {
    for &name in bolt_cards::scripts::PG_LP_F_SCRIPTED {
        supported(name);
    }
}

// ---- Loxodon Warhammer ----

#[test]
fn loxodon_warhammer_gives_three_power_trample_and_lifelink() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let hammer = put(&mut g, 0, "Loxodon Warhammer");
    let n = equip_ability(&g, hammer).expect("equip");
    assert_eq!(equip(&mut g, hammer, n, bears), 3);
    assert_eq!(pt(&g, bears), (5, 2));
    assert!(kw(&g, bears, Keywords::TRAMPLE) && kw(&g, bears, Keywords::LIFELINK));
}

/// Casts `card` (player 0, lands untapped) and returns how many lands its cost tapped.
fn cast_cost(g: &mut Game, card: ObjId) -> usize {
    untap_lands(g, 0);
    let before = untapped_lands(g, 0);
    act(g, Action::Cast(card));
    before - untapped_lands(g, 0)
}

/// Passes priority until `Pending::Decide`, so a resolving spell's decision is up.
fn until_decide(g: &mut Game) {
    while !matches!(g.pending, Pending::Decide(_)) {
        act(g, Action::PassPriority);
    }
}

// ---- Steelshaper's Gift ----

#[test]
fn steelshapers_gift_finds_an_equipment() {
    let mut g = table();
    let gift = hand(&mut g, 0, "Steelshaper's Gift");
    let hammer = library(&mut g, 0, "Loxodon Warhammer");
    let lions = library(&mut g, 0, "Savannah Lions");
    act(&mut g, Action::Cast(gift));
    until_decide(&mut g);
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Pick(hammer)) && !legal.contains(&Action::Pick(lions)));
    resolve_all(&mut g, &[Action::Pick(hammer)]);
    assert_eq!(g.obj(hammer).zone, Zone::Hand);
}

// ---- Stoneforge Mystic ----

#[test]
fn stoneforge_mystic_finds_an_equipment_then_puts_one_onto_the_battlefield() {
    let mut g = table();
    let sfm = hand(&mut g, 0, "Stoneforge Mystic");
    let hammer = library(&mut g, 0, "Loxodon Warhammer");
    play(&mut g, sfm, &[], &[Action::Yes, Action::Pick(hammer)]);
    assert_eq!(g.obj(hammer).zone, Zone::Hand);
    g.objects[sfm.0 as usize].since_turn = 0;
    untap_lands(&mut g, 0);
    act(&mut g, Action::Activate(sfm, 0));
    resolve_all(&mut g, &[Action::Pick(hammer)]);
    assert_eq!(g.obj(hammer).zone, Zone::Battlefield);
    assert_eq!(g.obj(hammer).controller, 0);
    assert!(g.obj(sfm).tapped);
}

// ---- Hammer of Nazahn ----

#[test]
fn hammer_of_nazahn_attaches_itself_and_other_entering_equipment() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    let hammer = hand(&mut g, 0, "Hammer of Nazahn");
    play(&mut g, hammer, &[], &[Action::Target(obj(bears)), Action::Yes]);
    assert_eq!(g.obj(hammer).attached_to.map(|x| x.0), Some(bears));
    assert_eq!(pt(&g, bears), (4, 2));
    assert!(kw(&g, bears, Keywords::INDESTRUCTIBLE));
    let lox = hand(&mut g, 0, "Loxodon Warhammer");
    play(&mut g, lox, &[], &[Action::Target(obj(lions)), Action::Yes]);
    assert_eq!(g.obj(lox).attached_to.map(|x| x.0), Some(lions));
    let n = equip_ability(&g, hammer).expect("equip");
    assert_eq!(equip(&mut g, hammer, n, lions), 4, "Equip {{4}}");
}

// ---- Red XIII, Proud Warrior ----

#[test]
fn red_xiii_returns_an_equipment_card_and_gives_modified_creatures_vigilance_and_trample() {
    let mut g = table();
    let lox = grave(&mut g, 0, "Loxodon Warhammer");
    let red = hand(&mut g, 0, "Red XIII, Proud Warrior");
    play(&mut g, red, &[], &[Action::Target(obj(lox))]);
    assert_eq!(g.obj(lox).zone, Zone::Hand);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    let hammer = put(&mut g, 0, "Hammer of Nazahn");
    equip_to(&mut g, hammer, bears);
    assert!(kw(&g, bears, Keywords::VIGILANCE) && kw(&g, bears, Keywords::TRAMPLE));
    assert!(!kw(&g, lions, Keywords::VIGILANCE) && !kw(&g, lions, Keywords::TRAMPLE));
    assert!(kw(&g, red, Keywords::VIGILANCE) && kw(&g, red, Keywords::TRAMPLE));
}

// ---- Starting Town ----

#[test]
fn starting_town_enters_untapped_early_and_pays_life_for_colored_mana() {
    let mut g = table();
    let town = hand(&mut g, 0, "Starting Town");
    act(&mut g, Action::PlayLand(town));
    assert!(!g.obj(town).tapped, "player 0's first turn");
    // Only the Town untapped: a {W} spell costs 1 life.
    let lands: Vec<ObjId> = g
        .permanents(0)
        .filter(|&x| x != town && g.types_of(x).land)
        .collect();
    for l in lands {
        g.objects[l.0 as usize].tapped = true;
    }
    let lions = hand(&mut g, 0, "Savannah Lions");
    let life = g.players[0].life;
    act(&mut g, Action::Cast(lions));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(lions).zone, Zone::Battlefield);
    assert_eq!(g.players[0].life, life - 1);
    // A later turn: it enters tapped.
    g.lpf.turns_begun[0] = 4;
    g.players[0].lands_played = 0;
    let town2 = hand(&mut g, 0, "Starting Town");
    act(&mut g, Action::PlayLand(town2));
    assert!(g.obj(town2).tapped, "player 0's fourth turn");
}

// ---- Danitha Capashen, Paragon ----

#[test]
fn danitha_makes_aura_and_equipment_spells_cheaper() {
    let mut g = table();
    put(&mut g, 0, "Danitha Capashen, Paragon");
    let lox = hand(&mut g, 0, "Loxodon Warhammer");
    assert_eq!(cast_cost(&mut g, lox), 2, "{{3}} less {{1}}");
    resolve_all(&mut g, &[]);
    let mastery = hand(&mut g, 0, "Battle Mastery");
    let bears = put(&mut g, 0, "Grizzly Bears");
    untap_lands(&mut g, 0);
    let before = untapped_lands(&g, 0);
    act(&mut g, Action::Cast(mastery));
    act(&mut g, Action::Target(obj(bears)));
    assert_eq!(before - untapped_lands(&g, 0), 2, "{{2}}{{W}} less {{1}}");
    resolve_all(&mut g, &[]);
    let lions = hand(&mut g, 0, "Grizzly Bears");
    assert_eq!(cast_cost(&mut g, lions), 2, "a creature spell costs the same");
}

// ---- Bureau Headmaster ----

#[test]
fn bureau_headmaster_discounts_equipment_spells_and_equip_abilities() {
    let mut g = table();
    put(&mut g, 0, "Bureau Headmaster");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lox = hand(&mut g, 0, "Loxodon Warhammer");
    assert_eq!(cast_cost(&mut g, lox), 2);
    resolve_all(&mut g, &[]);
    let n = equip_ability(&g, lox).expect("equip");
    assert_eq!(equip(&mut g, lox, n, bears), 2, "Equip {{3}} less {{1}}");
    assert_eq!(g.obj(lox).attached_to.map(|x| x.0), Some(bears));
}

// ---- Cid, Freeflier Pilot ----

#[test]
fn cid_discounts_equipment_flies_on_your_turn_and_returns_equipment() {
    let mut g = table();
    let cid_ = ready(&mut g, 0, "Cid, Freeflier Pilot");
    assert!(kw(&g, cid_, Keywords::FLYING), "jump: during your turn");
    let lox = hand(&mut g, 0, "Loxodon Warhammer");
    assert_eq!(cast_cost(&mut g, lox), 2);
    resolve_all(&mut g, &[]);
    let hammer = grave(&mut g, 0, "Hammer of Nazahn");
    untap_lands(&mut g, 0);
    act(&mut g, Action::Activate(cid_, 0));
    act(&mut g, Action::Target(obj(hammer)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(hammer).zone, Zone::Hand);
    assert!(g.obj(cid_).tapped);
    g.active = 1;
    assert!(!kw(&g, cid_, Keywords::FLYING), "not on another player's turn");
}

// ---- Bruenor Battlehammer ----

#[test]
fn bruenor_pumps_per_equipment_and_makes_the_first_equip_free() {
    let mut g = table();
    put(&mut g, 0, "Bruenor Battlehammer");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    let a = put(&mut g, 0, "Loxodon Warhammer");
    let b = put(&mut g, 0, "Loxodon Warhammer");
    let n = equip_ability(&g, a).expect("equip");
    assert_eq!(equip(&mut g, a, n, bears), 0, "the first equip this turn: {{0}}");
    assert_eq!(equip(&mut g, b, n, bears), 3, "the second: Equip {{3}}");
    assert_eq!(
        pt(&g, bears),
        (2 + 3 + 3 + 4, 2),
        "+2/+0 for each of two Equipment"
    );
    assert_eq!(pt(&g, lions), (2, 1));
}

// ---- Puresteel Paladin ----

#[test]
fn puresteel_paladin_draws_on_equipment_and_metalcraft_makes_equip_free() {
    let mut g = table();
    put(&mut g, 0, "Puresteel Paladin");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lox = hand(&mut g, 0, "Loxodon Warhammer");
    let lib = g.players[0].library.len();
    play(&mut g, lox, &[], &[Action::Yes]);
    assert_eq!(g.players[0].library.len(), lib - 1, "drew a card");
    let n = equip_ability(&g, lox).expect("equip");
    assert_eq!(equip(&mut g, lox, n, bears), 3, "two artifacts: no metalcraft");
    put(&mut g, 0, "Hammer of Nazahn");
    put(&mut g, 0, "Buster Sword");
    let lions = put(&mut g, 0, "Savannah Lions");
    assert_eq!(equip(&mut g, lox, n, lions), 0, "three artifacts: equip {{0}}");
}

// ---- Kellan, the Fae-Blooded // Birthright Boon ----

#[test]
fn kellan_pumps_others_per_attachment_and_birthright_boon_finds_one() {
    let mut g = table();
    let kellan = put(&mut g, 0, "Kellan, the Fae-Blooded // Birthright Boon");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let a = put(&mut g, 0, "Loxodon Warhammer");
    let b = put(&mut g, 0, "Hammer of Nazahn");
    equip_to(&mut g, a, kellan);
    equip_to(&mut g, b, kellan);
    assert_eq!(pt(&g, bears), (4, 2), "+1/+0 for each of two");
    assert_eq!(pt(&g, kellan), (2 + 3 + 2, 2), "not Kellan itself");
    let boon = hand(&mut g, 0, "Kellan, the Fae-Blooded // Birthright Boon");
    let mastery = library(&mut g, 0, "Battle Mastery");
    untap_lands(&mut g, 0);
    act(&mut g, Action::CastOmen(boon));
    resolve_all(&mut g, &[Action::Pick(mastery)]);
    assert_eq!(g.obj(mastery).zone, Zone::Hand);
    assert_eq!(g.obj(boon).zone, Zone::Exile, "on an adventure");
}

// ---- Cloud, Midgar Mercenary ----

#[test]
fn cloud_midgar_mercenary_finds_equipment_and_doubles_its_equipments_triggers() {
    let mut g = table();
    let cloud = hand(&mut g, 0, "Cloud, Midgar Mercenary");
    let sword = library(&mut g, 0, "Buster Sword");
    play(&mut g, cloud, &[], &[Action::Pick(sword)]);
    assert_eq!(g.obj(sword).zone, Zone::Hand);
    play(&mut g, sword, &[], &[]);
    g.objects[cloud.0 as usize].since_turn = 0;
    equip_to(&mut g, sword, cloud);
    let lib = g.players[0].library.len();
    attack(&mut g, &[cloud]);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[1].life, 40 - 5);
    assert_eq!(
        g.players[0].library.len(),
        lib - 2,
        "Buster Sword's draw triggered twice"
    );
}

// ---- Cloud, Planet's Champion ----

#[test]
fn cloud_planets_champion_is_double_striking_and_indestructible_while_equipped() {
    let mut g = table();
    let cloud = put(&mut g, 0, "Cloud, Planet's Champion");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert!(!kw(&g, cloud, Keywords::DOUBLE_STRIKE), "not equipped");
    let lox = put(&mut g, 0, "Loxodon Warhammer");
    let n = equip_ability(&g, lox).expect("equip");
    assert_eq!(equip(&mut g, lox, n, bears), 3, "full cost at another creature");
    assert_eq!(equip(&mut g, lox, n, cloud), 1, "{{2}} less targeting Cloud");
    assert!(kw(&g, cloud, Keywords::DOUBLE_STRIKE) && kw(&g, cloud, Keywords::INDESTRUCTIBLE));
    g.active = 1;
    assert!(!kw(&g, cloud, Keywords::DOUBLE_STRIKE), "only during your turn");
}

// ---- Cloud, Ex-SOLDIER ----

#[test]
fn cloud_ex_soldier_attaches_draws_per_equipped_attacker_and_makes_treasures() {
    let mut g = table();
    let lox = put(&mut g, 0, "Loxodon Warhammer");
    let cloud = hand(&mut g, 0, "Cloud, Ex-SOLDIER");
    play(&mut g, cloud, &[], &[Action::Target(obj(lox))]);
    assert_eq!(g.obj(lox).attached_to.map(|x| x.0), Some(cloud));
    assert_eq!(pt(&g, cloud), (7, 4));
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let hammer = put(&mut g, 0, "Hammer of Nazahn");
    equip_to(&mut g, hammer, bears);
    let lib = g.players[0].library.len();
    attack(&mut g, &[cloud, bears]); // haste
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].library.len(), lib - 2, "two equipped attackers");
    assert_eq!(tokens(&g, 0, "Treasure"), 2, "power 7");
}

#[test]
fn cloud_ex_soldier_makes_no_treasures_below_power_seven() {
    let mut g = table();
    let cloud = hand(&mut g, 0, "Cloud, Ex-SOLDIER");
    play(&mut g, cloud, &[], &[Action::No]); // no Equipment to attach
    let lib = g.players[0].library.len();
    attack(&mut g, &[cloud]);
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].library.len(), lib, "no equipped attackers");
    assert_eq!(tokens(&g, 0, "Treasure"), 0);
}

// ---- Codsworth, Handy Helper ----

#[test]
fn codsworth_mana_only_pays_for_auras_and_equipment() {
    let mut g = table();
    let cods = ready(&mut g, 0, "Codsworth, Handy Helper");
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    for l in lands {
        g.objects[l.0 as usize].tapped = true;
    }
    let boots = hand(&mut g, 0, "Swiftfoot Boots");
    let lions = hand(&mut g, 0, "Savannah Lions");
    let legal = g.legal_actions();
    assert!(
        legal.contains(&Action::Cast(boots)),
        "{{2}}: Codsworth's {{W}}{{W}}"
    );
    assert!(!legal.contains(&Action::Cast(lions)), "not a creature spell");
    act(&mut g, Action::Cast(boots));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(boots).zone, Zone::Battlefield);
    assert!(g.obj(cods).tapped);
}

#[test]
fn codsworth_moves_equipment_and_gives_commanders_ward() {
    let mut g = table();
    let cods = ready(&mut g, 0, "Codsworth, Handy Helper");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    let lox = put(&mut g, 0, "Loxodon Warhammer");
    equip_to(&mut g, lox, bears);
    let n = g
        .legal_actions()
        .into_iter()
        .find_map(|a| match a {
            Action::Activate(x, n) if x == cods => Some(n),
            _ => None,
        })
        .expect("the attach ability");
    act(&mut g, Action::Activate(cods, n));
    act(&mut g, Action::Target(obj(lox)));
    act(&mut g, Action::Target(obj(lions)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(lox).attached_to.map(|x| x.0), Some(lions));
    // Ward {2} on player 0's commander: player 1's Lightning Bolt is countered unless they pay.
    let bello = g.commanders[0].expect("a commander");
    untap_lands(&mut g, 0);
    act(&mut g, Action::Cast(bello));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bello).zone, Zone::Battlefield);
    let shock = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(shock));
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, Action::PassPriority);
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(obj(bello)));
    resolve_all(&mut g, &[Action::No]);
    assert_eq!(g.obj(bello).zone, Zone::Battlefield);
    assert_eq!(g.obj(bello).damage, 0, "countered by ward");
}

// ---- Excalibur, Sword of Eden ----

#[test]
fn excalibur_costs_less_per_historic_mana_value_and_equips_only_legendaries() {
    let mut g = table();
    put(&mut g, 0, "Loxodon Warhammer"); // 3
    put(&mut g, 0, "Hammer of Nazahn"); // 4
    let cid_ = put(&mut g, 0, "Cid, Freeflier Pilot"); // 2, legendary
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ex = hand(&mut g, 0, "Excalibur, Sword of Eden");
    assert_eq!(
        cast_cost(&mut g, ex),
        12 - 9 - 1,
        "{{12}} less 9, less Cid's {{1}}"
    );
    resolve_all(&mut g, &[Action::Target(obj(bears)), Action::No]); // the Hammer's trigger
    untap_lands(&mut g, 0);
    let n = equip_ability(&g, ex).expect("equip");
    act(&mut g, Action::Activate(ex, n));
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Target(obj(cid_))));
    assert!(
        !legal.contains(&Action::Target(obj(bears))),
        "legendary creatures only"
    );
    act(&mut g, Action::Target(obj(cid_)));
    resolve_all(&mut g, &[]);
    assert_eq!(pt(&g, cid_), (12, 2));
    assert!(kw(&g, cid_, Keywords::VIGILANCE));
}

// ---- Hexplate Wallbreaker ----

#[test]
fn hexplate_wallbreaker_for_mirrodin_and_an_extra_combat() {
    let mut g = table();
    let hex = hand(&mut g, 0, "Hexplate Wallbreaker");
    play(&mut g, hex, &[], &[]);
    let rebel = g.obj(hex).attached_to.expect("attached to the Rebel").0;
    assert_eq!(g.def_of(rebel).name, "Rebel");
    assert_eq!(pt(&g, rebel), (4, 4));
    let bears = ready(&mut g, 0, "Grizzly Bears");
    equip_to(&mut g, hex, bears);
    attack(&mut g, &[bears]);
    resolve_all(&mut g, &[]);
    assert!(!g.obj(bears).tapped, "untapped");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    resolve_all(&mut g, &[]);
    assert!(g.obj(bears).tapped, "the second combat: no untap");
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[1].life, 40 - 4 - 4);
}

// ---- Buster Sword ----

#[test]
fn buster_sword_draws_then_casts_a_spell_free_up_to_the_damage() {
    let mut g = table();
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let sword = put(&mut g, 0, "Buster Sword");
    equip_to(&mut g, sword, bears);
    assert_eq!(pt(&g, bears), (5, 4));
    let lions = hand(&mut g, 0, "Savannah Lions");
    let lib = g.players[0].library.len();
    attack(&mut g, &[bears]);
    advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(_)));
    assert_eq!(g.players[0].library.len(), lib - 1, "drew first");
    let lands = untapped_lands(&g, 0);
    act(&mut g, Action::Cast(lions));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(lions).zone, Zone::Battlefield);
    assert_eq!(untapped_lands(&g, 0), lands, "free");
}

// ---- Nahiri, Forged in Fury ----

#[test]
fn nahiri_has_affinity_and_exiles_playable_top_cards_equipment_free() {
    let mut g = table();
    put(&mut g, 0, "Loxodon Warhammer");
    let hammer = put(&mut g, 0, "Hammer of Nazahn");
    let nahiri = hand(&mut g, 0, "Nahiri, Forged in Fury");
    assert_eq!(cast_cost(&mut g, nahiri), 6 - 2, "affinity for Equipment");
    resolve_all(&mut g, &[]);
    let bears = ready(&mut g, 0, "Grizzly Bears");
    equip_to(&mut g, hammer, bears);
    let top = library(&mut g, 0, "Buster Sword");
    attack(&mut g, &[bears]);
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(top).zone, Zone::Exile);
    advance(&mut g, |g| g.step == Step::Main2);
    assert!(g.legal_actions().contains(&Action::Cast(top)));
    assert_eq!(cast_cost(&mut g, top), 0, "Equipment free");
    resolve_all(&mut g, &[Action::Target(obj(bears)), Action::No]); // the Hammer's trigger
    assert_eq!(g.obj(top).zone, Zone::Battlefield);
}

// ---- Akiri, Fearless Voyager ----

#[test]
fn akiri_draws_on_equipped_attacks_and_unattaches_for_indestructible() {
    let mut g = table();
    let akiri = put(&mut g, 0, "Akiri, Fearless Voyager");
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let lox = put(&mut g, 0, "Loxodon Warhammer");
    equip_to(&mut g, lox, bears);
    let lib = g.players[0].library.len();
    attack(&mut g, &[bears]);
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].library.len(), lib - 1);
    advance(&mut g, |g| g.step == Step::Main2);
    untap_lands(&mut g, 0);
    act(&mut g, Action::Activate(akiri, 0));
    resolve_all(&mut g, &[Action::Pick(lox)]);
    assert_eq!(g.obj(lox).attached_to, None);
    assert!(g.obj(bears).tapped && kw(&g, bears, Keywords::INDESTRUCTIBLE));
}

#[test]
fn akiri_doesnt_draw_for_unequipped_attackers() {
    let mut g = table();
    put(&mut g, 0, "Akiri, Fearless Voyager");
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let lib = g.players[0].library.len();
    attack(&mut g, &[bears]);
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].library.len(), lib);
}

// ---- Ardenn, Intrepid Archaeologist ----

#[test]
fn ardenn_attaches_any_number_at_the_beginning_of_combat() {
    let mut g = table();
    put(&mut g, 0, "Ardenn, Intrepid Archaeologist");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    let a = put(&mut g, 0, "Loxodon Warhammer");
    let b = put(&mut g, 0, "Hammer of Nazahn");
    let c = put(&mut g, 0, "Buster Sword");
    equip_to(&mut g, c, lions);
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[Action::Pick(a), Action::Pick(b), Action::No]);
    assert_eq!(g.obj(a).attached_to.map(|x| x.0), Some(bears));
    assert_eq!(g.obj(b).attached_to.map(|x| x.0), Some(bears));
    assert_eq!(g.obj(c).attached_to.map(|x| x.0), Some(lions), "not chosen");
}

// ---- Inventory Management ----

#[test]
fn inventory_management_attaches_each_where_you_choose() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    let a = put(&mut g, 0, "Loxodon Warhammer");
    let b = put(&mut g, 0, "Hammer of Nazahn");
    equip_to(&mut g, b, bears);
    let im = hand(&mut g, 0, "Inventory Management");
    play(&mut g, im, &[], &[Action::Pick(lions), Action::Pick(lions)]);
    assert_eq!(g.obj(a).attached_to.map(|x| x.0), Some(lions));
    assert_eq!(g.obj(b).attached_to.map(|x| x.0), Some(lions));
}

// ---- Forge Anew ----

#[test]
fn forge_anew_returns_equipment_and_equips_free_at_instant_speed() {
    let mut g = table();
    let lox = grave(&mut g, 0, "Loxodon Warhammer");
    let forge = hand(&mut g, 0, "Forge Anew");
    play(&mut g, forge, &[], &[Action::Target(obj(lox))]);
    assert_eq!(g.obj(lox).zone, Zone::Battlefield);
    let bears = put(&mut g, 0, "Grizzly Bears");
    // A spell on the stack: equip at instant speed during your turn.
    let shock = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(shock));
    act(&mut g, Action::Target(Target::Player(1)));
    let n = equip_ability(&g, lox).expect("equip at instant speed");
    assert_eq!(
        equip(&mut g, lox, n, bears),
        0,
        "the first equip on your turn: {{0}}"
    );
    assert_eq!(g.obj(lox).attached_to.map(|x| x.0), Some(bears));
}

// ---- Firion, Wild Rose Warrior ----

#[test]
fn firion_copies_entering_equipment_cheaper_until_the_next_upkeep() {
    let mut g = table();
    put(&mut g, 0, "Firion, Wild Rose Warrior");
    let bears = put(&mut g, 0, "Grizzly Bears"); // summoning sick
    let lox = hand(&mut g, 0, "Loxodon Warhammer");
    play(&mut g, lox, &[], &[]);
    let copy = g
        .permanents(0)
        .find(|&x| g.def_of(x).name == "Loxodon Warhammer" && g.is_token(x))
        .expect("a token copy");
    let n = equip_ability(&g, copy).expect("equip");
    assert_eq!(equip(&mut g, copy, n, bears), 1, "Equip {{3}} less {{2}}");
    assert!(kw(&g, bears, Keywords::HASTE), "equipped: haste");
    advance(&mut g, |g| g.active == 1 && g.step == Step::Main1);
    assert_ne!(
        g.obj(copy).zone,
        Zone::Battlefield,
        "sacrificed at the next upkeep"
    );
    assert_eq!(g.obj(lox).zone, Zone::Battlefield);
}

// ---- Halvar, God of Battle // Sword of the Realms ----

#[test]
fn halvar_gives_double_strike_and_moves_equipment_each_combat() {
    let mut g = table();
    put(&mut g, 0, "Halvar, God of Battle // Sword of the Realms");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    let lox = put(&mut g, 0, "Loxodon Warhammer");
    equip_to(&mut g, lox, bears);
    assert!(kw(&g, bears, Keywords::DOUBLE_STRIKE) && !kw(&g, lions, Keywords::DOUBLE_STRIKE));
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    act(&mut g, Action::Target(obj(lox)));
    act(&mut g, Action::Target(obj(lions)));
    resolve_all(&mut g, &[Action::Yes]);
    assert_eq!(g.obj(lox).attached_to.map(|x| x.0), Some(lions));
    assert!(kw(&g, lions, Keywords::DOUBLE_STRIKE));
}

#[test]
fn sword_of_the_realms_is_the_back_face_and_returns_its_creature() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let sword = hand(&mut g, 0, "Halvar, God of Battle // Sword of the Realms");
    untap_lands(&mut g, 0);
    act(&mut g, Action::CastModal(sword, 1));
    resolve_all(&mut g, &[]);
    assert_eq!(g.def_of(sword).name, "Sword of the Realms");
    let n = equip_ability(&g, sword).expect("equip");
    assert_eq!(equip(&mut g, sword, n, bears), 2, "Equip {{1}}{{W}}");
    assert_eq!(pt(&g, bears), (4, 2));
    assert!(kw(&g, bears, Keywords::VIGILANCE));
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    play(&mut g, bolt, &[obj(bears)], &[]);
    assert_eq!(g.obj(bears).zone, Zone::Hand, "returned to its owner's hand");
}
