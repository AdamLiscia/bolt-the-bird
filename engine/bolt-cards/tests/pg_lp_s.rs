//! Mac lane S: Light-Paws, Emperor's Voice (NL 160, aura voltron). One behavior test per card.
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

/// A Commander game on the CMD pool at player 0's first main phase on turn 3, five of each basic
/// for both players.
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

/// Untaps the lands of the player with priority, then casts `card` and resolves (common::play).
fn play(g: &mut Game, card: ObjId, kicked: bool, targets: &[Target], answers: &[Action]) {
    let p = g.obj(card).controller;
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    for l in lands {
        g.objects[l.0 as usize].tapped = false;
    }
    common::play(g, card, kicked, targets, answers);
}

/// Casts Aura `card` from hand onto `target`, then resolves everything with `answers`.
fn enchant(g: &mut Game, card: &str, target: ObjId, answers: &[Action]) -> ObjId {
    let p = match g.pending {
        Pending::Priority(p) => p,
        _ => panic!("no priority: {:?}", g.pending),
    };
    let a = hand(g, p, card);
    play(g, a, false, &[obj(target)], answers);
    assert_eq!(g.obj(a).zone, Zone::Battlefield, "{card} resolved");
    assert_eq!(g.obj(a).attached_to.map(|x| x.0), Some(target));
    a
}

/// Casts Lightning Bolt at the opponent and leaves it on the stack, so only instant-speed spells
/// can be cast.
fn opt_on_stack(g: &mut Game) {
    let bolt = hand(g, 0, "Lightning Bolt");
    act(g, Action::Cast(bolt));
    act(g, Action::Target(Target::Player(1)));
    assert!(!g.items.is_empty());
}

fn kw(g: &Game, c: ObjId, k: Keywords) -> bool {
    g.keywords(c).has(k)
}

fn pt(g: &Game, c: ObjId) -> (i32, i32) {
    (g.power(c), g.toughness(c))
}

fn can_target(g: &mut Game, spell: ObjId, t: ObjId) -> bool {
    if !g.legal_actions().contains(&Action::Cast(spell)) {
        return false;
    }
    let snapshot = g.clone();
    act(g, Action::Cast(spell));
    let ok = g.legal_actions().contains(&Action::Target(obj(t)));
    *g = snapshot;
    ok
}

fn wrath(g: &mut Game) {
    let w = hand(g, 0, "Wrath of God");
    play(g, w, false, &[], &[]);
}

#[test]
fn battle_mastery_gives_double_strike() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    enchant(&mut g, "Battle Mastery", bears, &[]);
    assert!(kw(&g, bears, Keywords::DOUBLE_STRIKE));
    assert_eq!(pt(&g, bears), (2, 2));
}

#[test]
fn gift_of_granite_has_flash_and_gives_plus_zero_plus_two() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    opt_on_stack(&mut g);
    let gift = hand(&mut g, 0, "Gift of Granite");
    assert!(g.legal_actions().contains(&Action::Cast(gift)), "flash");
    play(&mut g, gift, false, &[obj(bears)], &[]);
    assert_eq!(pt(&g, bears), (2, 4));
}

#[test]
fn indomitable_will_has_flash_and_gives_plus_one_plus_two() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    opt_on_stack(&mut g);
    let will = hand(&mut g, 0, "Indomitable Will");
    assert!(g.legal_actions().contains(&Action::Cast(will)), "flash");
    play(&mut g, will, false, &[obj(bears)], &[]);
    assert_eq!(pt(&g, bears), (3, 4));
}

#[test]
fn stoneskin_has_flash_and_gives_plus_zero_plus_ten() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    opt_on_stack(&mut g);
    let skin = hand(&mut g, 0, "Stoneskin");
    assert!(g.legal_actions().contains(&Action::Cast(skin)), "flash");
    play(&mut g, skin, false, &[obj(bears)], &[]);
    assert_eq!(pt(&g, bears), (2, 12));
}

#[test]
fn hyena_umbra_pumps_gives_first_strike_and_saves_its_creature() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let umbra = enchant(&mut g, "Hyena Umbra", bears, &[]);
    assert_eq!(pt(&g, bears), (3, 3));
    assert!(kw(&g, bears, Keywords::FIRST_STRIKE));
    wrath(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield, "umbra armor");
    assert_eq!(g.obj(umbra).zone, Zone::Graveyard);
}

#[test]
fn felidar_umbra_gives_lifelink_moves_to_your_creature_and_saves_it() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let umbra = enchant(&mut g, "Felidar Umbra", bears, &[]);
    assert!(kw(&g, bears, Keywords::LIFELINK));
    act(&mut g, Action::Activate(umbra, 0));
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Target(obj(lions))));
    assert!(
        !legal.contains(&Action::Target(obj(theirs))),
        "a creature you control"
    );
    act(&mut g, Action::Target(obj(lions)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(umbra).attached_to.map(|x| x.0), Some(lions));
    assert!(kw(&g, lions, Keywords::LIFELINK) && !kw(&g, bears, Keywords::LIFELINK));
    wrath(&mut g);
    assert_eq!(g.obj(lions).zone, Zone::Battlefield, "umbra armor");
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(umbra).zone, Zone::Graveyard);
}

#[test]
fn military_discipline_gives_first_strike_this_turn_and_plus_one_power() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    opt_on_stack(&mut g);
    let md = hand(&mut g, 0, "Military Discipline");
    assert!(g.legal_actions().contains(&Action::Cast(md)), "flash");
    play(&mut g, md, false, &[obj(bears)], &[]);
    assert_eq!(pt(&g, bears), (3, 2));
    assert!(kw(&g, bears, Keywords::FIRST_STRIKE));
    advance(&mut g, |g| g.active == 1 && g.step == Step::Main1);
    assert!(!kw(&g, bears, Keywords::FIRST_STRIKE), "until end of turn");
    assert_eq!(pt(&g, bears), (3, 2));
}

#[test]
fn triclopean_sight_untaps_and_gives_vigilance() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].tapped = true;
    enchant(&mut g, "Triclopean Sight", bears, &[]);
    assert!(!g.obj(bears).tapped, "untapped");
    assert_eq!(pt(&g, bears), (3, 3));
    assert!(kw(&g, bears, Keywords::VIGILANCE));
}

#[test]
fn sentinels_mark_gives_lifelink_only_when_cast_in_your_main_phase() {
    let mut g = table();
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let lions = ready(&mut g, 0, "Savannah Lions");
    enchant(&mut g, "Sentinel's Mark", bears, &[]);
    assert_eq!(pt(&g, bears), (3, 4));
    assert!(kw(&g, bears, Keywords::VIGILANCE) && kw(&g, bears, Keywords::LIFELINK));
    advance(&mut g, |g| {
        g.step == Step::BeginCombat && g.pending == Pending::Priority(0)
    });
    enchant(&mut g, "Sentinel's Mark", lions, &[]);
    assert_eq!(pt(&g, lions), (3, 3)); // a 2/1
    assert!(kw(&g, lions, Keywords::VIGILANCE));
    assert!(!kw(&g, lions, Keywords::LIFELINK), "not cast in a main phase");
}

#[test]
fn on_serras_wings_makes_it_legendary_with_flying_vigilance_lifelink() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Grizzly Bears");
    assert!(!g.types_of(bears).legendary);
    let wings = enchant(&mut g, "On Serra's Wings", bears, &[]);
    assert!(g.types_of(bears).legendary && g.types_of(bears).creature);
    assert!(!g.types_of(other).legendary);
    assert_eq!(pt(&g, bears), (3, 3));
    for k in [Keywords::FLYING, Keywords::VIGILANCE, Keywords::LIFELINK] {
        assert!(kw(&g, bears, k));
    }
    // Moved off: no longer legendary.
    let lions = put(&mut g, 0, "Savannah Lions");
    g.objects[wings.0 as usize].attached_to = Some((lions, g.obj(lions).zcc));
    assert!(!g.types_of(bears).legendary && g.types_of(lions).legendary);
}

#[test]
fn guardians_magemark_pumps_each_enchanted_creature_you_control() {
    let mut g = table();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let plain = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    enchant(&mut g, "Guardian's Magemark", a, &[]);
    assert_eq!(pt(&g, a), (3, 3));
    enchant(&mut g, "Gift of Granite", b, &[]);
    enchant(&mut g, "Battle Mastery", theirs, &[]);
    assert_eq!(pt(&g, b), (3, 5));
    assert_eq!(pt(&g, plain), (2, 2));
    assert_eq!(pt(&g, theirs), (2, 2), "creatures you control");
}

#[test]
fn armored_ascension_counts_plains_and_gives_flying() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    enchant(&mut g, "Armored Ascension", bears, &[]);
    assert_eq!(pt(&g, bears), (7, 7), "five Plains");
    assert!(kw(&g, bears, Keywords::FLYING));
    put(&mut g, 0, "Plains");
    assert_eq!(pt(&g, bears), (8, 8));
}

#[test]
fn cartouche_of_solidarity_makes_a_white_warrior_with_vigilance() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let cart = hand(&mut g, 0, "Cartouche of Solidarity");
    assert!(!can_target(&mut g, cart, theirs), "enchant creature you control");
    enchant(&mut g, "Cartouche of Solidarity", bears, &[]);
    assert_eq!(pt(&g, bears), (3, 3));
    assert!(kw(&g, bears, Keywords::FIRST_STRIKE));
    let warrior = g
        .permanents(0)
        .find(|&x| g.def_of(x).token && g.def_of(x).name == "Warrior")
        .expect("the token");
    assert_eq!(pt(&g, warrior), (1, 1));
    assert_eq!(g.colors_of(warrior), [true, false, false, false, false]);
    assert!(kw(&g, warrior, Keywords::VIGILANCE));
}

#[test]
fn indestructibility_enchants_a_creature_or_artifact_and_survives_wrath() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 0, "Sol Ring");
    let card = hand(&mut g, 0, "Indestructibility");
    assert!(can_target(&mut g, card, ring), "enchant permanent");
    let aura = enchant(&mut g, "Indestructibility", ring, &[]);
    assert!(kw(&g, ring, Keywords::INDESTRUCTIBLE));
    assert_eq!(g.obj(aura).zone, Zone::Battlefield, "stays on the artifact");
    enchant(&mut g, "Indestructibility", bears, &[]);
    wrath(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
}

#[test]
fn timely_ward_has_flash_only_when_it_targets_a_commander() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    // Sorcery timing: any creature.
    let ward = hand(&mut g, 0, "Timely Ward");
    assert!(can_target(&mut g, ward, bears));
    // Instant speed with no commander out: not castable.
    opt_on_stack(&mut g);
    assert!(!g.legal_actions().contains(&Action::Cast(ward)));
    resolve_all(&mut g, &[]);
    let bello = g.commanders[0].expect("a commander");
    act(&mut g, Action::Cast(bello));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bello).zone, Zone::Battlefield);
    opt_on_stack(&mut g);
    assert!(
        g.legal_actions().contains(&Action::Cast(ward)),
        "flash for a commander"
    );
    act(&mut g, Action::Cast(ward));
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Target(obj(bello))));
    assert!(
        !legal.contains(&Action::Target(obj(bears))),
        "only a commander at instant speed"
    );
    act(&mut g, Action::Target(obj(bello)));
    resolve_all(&mut g, &[]);
    assert!(kw(&g, bello, Keywords::INDESTRUCTIBLE));
    wrath(&mut g);
    assert_eq!(g.obj(bello).zone, Zone::Battlefield);
}

#[test]
fn mask_of_law_and_grace_gives_protection_from_black_and_red() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    enchant(&mut g, "Mask of Law and Grace", bears, &[]);
    let blade = hand(&mut g, 0, "Doom Blade");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let growth = hand(&mut g, 0, "Giant Growth");
    assert!(!can_target(&mut g, blade, bears));
    assert!(!can_target(&mut g, bolt, bears));
    assert!(can_target(&mut g, growth, bears));
}

#[test]
fn shield_of_duty_and_reason_gives_protection_from_green_and_blue() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    enchant(&mut g, "Shield of Duty and Reason", bears, &[]);
    let growth = hand(&mut g, 0, "Giant Growth");
    let blade = hand(&mut g, 0, "Doom Blade");
    assert!(!can_target(&mut g, growth, bears));
    assert!(can_target(&mut g, blade, bears));
    let will = hand(&mut g, 0, "Indomitable Will"); // white
    assert!(can_target(&mut g, will, bears));
}

#[test]
fn chains_of_custody_exiles_until_it_leaves_and_gives_ward() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 1, "Sol Ring");
    let chains = enchant(&mut g, "Chains of Custody", bears, &[Action::Target(obj(ring))]);
    assert_eq!(g.obj(ring).zone, Zone::Exile);
    assert!(g.def_of(chains).enchanted_ward.is_some());
    let blade = hand(&mut g, 0, "Doom Blade");
    play(&mut g, blade, false, &[obj(bears)], &[]);
    assert_eq!(g.obj(chains).zone, Zone::Graveyard);
    assert!(
        g.permanents(1).any(|x| g.def_of(x).name == "Sol Ring"),
        "returned"
    );
}

#[test]
fn faith_unbroken_exiles_an_opponents_creature_until_it_leaves() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Savannah Lions");
    let faith = enchant(&mut g, "Faith Unbroken", bears, &[Action::Target(obj(theirs))]);
    assert_eq!(pt(&g, bears), (4, 4));
    assert_eq!(g.obj(theirs).zone, Zone::Exile);
    let blade = hand(&mut g, 0, "Doom Blade");
    play(&mut g, blade, false, &[obj(bears)], &[]);
    assert_eq!(g.obj(faith).zone, Zone::Graveyard);
    assert!(
        g.permanents(1).any(|x| g.def_of(x).name == "Savannah Lions"),
        "returned"
    );
}

#[test]
fn ossification_enchants_your_basic_land_and_exiles_a_creature() {
    let mut g = table();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let mine = g.permanents(0).find(|&x| g.def_of(x).name == "Plains").unwrap();
    let their_land = g.permanents(1).find(|&x| g.def_of(x).name == "Plains").unwrap();
    let nonbasic = put(&mut g, 0, "Command Tower");
    let card = hand(&mut g, 0, "Ossification");
    assert!(!can_target(&mut g, card, their_land), "you control");
    assert!(!can_target(&mut g, card, nonbasic), "basic");
    let os = enchant(&mut g, "Ossification", mine, &[Action::Target(obj(theirs))]);
    assert_eq!(g.obj(theirs).zone, Zone::Exile);
    assert_eq!(g.obj(os).zone, Zone::Battlefield, "stays on the land");
}

#[test]
fn detainment_spell_stops_activations_and_moves() {
    let mut g = table();
    let hexmage = ready(&mut g, 0, "Vampire Hexmage");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let activates = |g: &Game| {
        g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Activate(x, _) if *x == hexmage))
    };
    assert!(activates(&g));
    let spell = enchant(&mut g, "Detainment Spell", hexmage, &[]);
    assert!(!activates(&g));
    act(&mut g, Action::Activate(spell, 0));
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(spell).attached_to.map(|x| x.0), Some(bears));
    assert!(activates(&g));
}

#[test]
fn heliods_punishment_stops_combat_and_ends_after_four_task_counters() {
    let mut g = table();
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let elves = ready(&mut g, 0, "Llanowar Elves");
    let hp = enchant(&mut g, "Heliod's Punishment", elves, &[]);
    assert_eq!(g.obj(hp).kind_counters, 4);
    // It loses all abilities (no mana ability) but has the granted one.
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Activate(hp, 0)));
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Attack(bears)));
    assert!(!legal.contains(&Action::Attack(elves)), "can't attack");
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.pending == Pending::Priority(0)
    });
    for left in (0..4).rev() {
        g.objects[elves.0 as usize].tapped = false;
        act(&mut g, Action::Activate(hp, 0));
        resolve_all(&mut g, &[]);
        assert!(g.obj(elves).tapped);
        if left > 0 {
            assert_eq!(g.obj(hp).kind_counters, left);
        }
    }
    assert_eq!(g.obj(hp).zone, Zone::Graveyard, "destroyed with no task counters");
}

#[test]
fn heliods_punishment_creature_cant_block() {
    let mut g = table();
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    let other = ready(&mut g, 1, "Grizzly Bears");
    let mine = ready(&mut g, 0, "Savannah Lions");
    enchant(&mut g, "Heliod's Punishment", theirs, &[]);
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::Attack(mine));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    let blocks = |b: ObjId| {
        g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Block { blocker, .. } if *blocker == b))
    };
    assert!(blocks(other));
    assert!(!blocks(theirs), "can't block");
}

#[test]
fn reprobation_makes_a_0_1_coward_without_abilities() {
    let mut g = table();
    let elves = ready(&mut g, 0, "Llanowar Elves");
    enchant(&mut g, "Reprobation", elves, &[]);
    assert_eq!(pt(&g, elves), (0, 1));
    assert!(g.has_subtype(elves, "Coward") && !g.has_subtype(elves, "Elf"));
    assert!(g.types_of(elves).creature);
    assert!(!g
        .legal_actions()
        .iter()
        .any(|a| matches!(a, Action::Activate(x, _) if *x == elves)));
}

#[test]
fn temporal_isolation_gives_shadow_and_prevents_its_damage() {
    let mut g = table();
    let bears = ready(&mut g, 0, "Grizzly Bears");
    ready(&mut g, 1, "Savannah Lions");
    opt_on_stack(&mut g);
    let ti = hand(&mut g, 0, "Temporal Isolation");
    assert!(g.legal_actions().contains(&Action::Cast(ti)), "flash");
    play(&mut g, ti, false, &[obj(bears)], &[]);
    assert!(kw(&g, bears, Keywords::SHADOW));
    let life = g.players[1].life;
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[1].life, life, "its damage is prevented");
}

#[test]
fn kor_spiritdancer_grows_per_aura_and_may_draw_on_aura_casts() {
    let mut g = table();
    let kor = put(&mut g, 0, "Kor Spiritdancer");
    assert_eq!(pt(&g, kor), (0, 2));
    let before = g.players[0].hand.len();
    enchant(&mut g, "Gift of Granite", kor, &[Action::Yes]);
    assert_eq!(g.players[0].hand.len(), before + 1, "drew");
    assert_eq!(pt(&g, kor), (2, 6));
    let theirs = put(&mut g, 1, "Grizzly Bears");
    enchant(&mut g, "Battle Mastery", theirs, &[Action::No]);
    assert_eq!(g.players[0].hand.len(), before + 1, "declined");
    enchant(&mut g, "Battle Mastery", kor, &[Action::No]);
    assert_eq!(pt(&g, kor), (4, 8));
}

#[test]
fn sram_draws_for_aura_and_equipment_spells() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Sram, Senior Edificer");
    let before = g.players[0].hand.len();
    enchant(&mut g, "Gift of Granite", bears, &[]);
    assert_eq!(g.players[0].hand.len(), before + 1);
    let boots = hand(&mut g, 0, "Swiftfoot Boots");
    play(&mut g, boots, false, &[], &[]);
    assert_eq!(g.players[0].hand.len(), before + 2);
    let growth = hand(&mut g, 0, "Giant Growth");
    play(&mut g, growth, false, &[obj(bears)], &[]);
    assert_eq!(g.players[0].hand.len(), before + 2, "not for an instant");
}

#[test]
fn sigardas_aid_gives_auras_flash_and_attaches_entering_equipment() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Sigarda's Aid");
    opt_on_stack(&mut g);
    let bm = hand(&mut g, 0, "Battle Mastery");
    let boots = hand(&mut g, 0, "Swiftfoot Boots");
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Cast(bm)) && legal.contains(&Action::Cast(boots)));
    resolve_all(&mut g, &[]);
    act(&mut g, Action::Cast(boots));
    let mut guard = 0;
    while !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        let a = match g.pending {
            Pending::ChooseTarget(_) => Action::Target(obj(bears)),
            Pending::Decide(_) => Action::Yes,
            _ => Action::PassPriority,
        };
        act(&mut g, a);
        guard += 1;
        assert!(guard < 50);
    }
    assert_eq!(g.obj(boots).attached_to.map(|x| x.0), Some(bears));
    assert!(kw(&g, bears, Keywords::HEXPROOF) && kw(&g, bears, Keywords::HASTE));
}

#[test]
fn surge_of_salvation_gives_hexproof_and_prevents_black_and_red_damage() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    let probe = hand(&mut g, 0, "Lightning Bolt");
    assert!(can_target(&mut g, probe, bears), "before");
    let surge = hand(&mut g, 0, "Surge of Salvation");
    play(&mut g, surge, false, &[], &[]);
    assert!(kw(&g, bears, Keywords::HEXPROOF) && kw(&g, lions, Keywords::HEXPROOF));
    let shock = hand(&mut g, 0, "Lightning Bolt");
    play(&mut g, shock, false, &[obj(bears)], &[]);
    assert_eq!(g.obj(bears).damage, 0, "a red source's damage is prevented");
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    let life = g.players[0].life;
    let shock = hand(&mut g, 0, "Lightning Bolt");
    play(&mut g, shock, false, &[Target::Player(0)], &[]);
    assert_eq!(g.players[0].life, life - 3, "only creatures are protected");
    advance(&mut g, |g| {
        g.active == 1 && g.step == Step::Main1 && g.pending == Pending::Priority(1)
    });
    let shock = g.add_card(1, cid("Lightning Bolt"), Zone::Hand);
    play(&mut g, shock, false, &[obj(lions)], &[]);
    assert_eq!(g.obj(lions).zone, Zone::Graveyard, "this turn only");
}

#[test]
fn the_helper_cards_are_playable() {
    let t = set("CMD").unwrap();
    for name in [
        "Lightning Bolt",
        "Doom Blade",
        "Wrath of God",
        "Giant Growth",
        "Swiftfoot Boots",
    ] {
        assert!(t.supported[t.index_of(name).unwrap()], "{name}");
    }
}
