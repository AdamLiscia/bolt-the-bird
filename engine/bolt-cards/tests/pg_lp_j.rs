//! Mac lane J, Jetmir, Nexus of Revels (Adam, NL 225): one behaviour test (or more) per card, the
//! engine pieces in game/lp_j.rs.
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Decision, Game, Keywords, ObjId, Outcome, Pending, Step, Target, Zone};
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

/// The CMD pool's token definition named `name` (the first one).
fn token_def(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .defs
        .iter()
        .position(|d| d.token && d.name == name)
        .unwrap_or_else(|| panic!("no {name} token"))
}

/// A Commander game on the CMD pool (99 Plains each), at player 0's first main phase on turn 3:
/// `lands` for player 0, five of each basic for player 1.
fn game(lands: &[&str]) -> Game {
    let plains = vec![cid("Plains"); 99];
    let mut g = Game::new_commander(
        set("CMD").unwrap().defs.clone(),
        [&plains, &plains],
        [cid("Bello, Bard of the Brambles"), cid("Ms. Bumbleflower")],
        7,
        0,
    );
    g.auto_pass = false;
    for &l in lands {
        put(&mut g, 0, l);
    }
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for _ in 0..5 {
            put(&mut g, 1, land);
        }
    }
    g.start_turn(3, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    g
}

/// Five of each basic for both players.
fn table() -> Game {
    let mut lands = Vec::new();
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        lands.extend([land; 5]);
    }
    game(&lands)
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

/// A ready token from the CMD pool's token definitions.
fn token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, token_def(name), Zone::Battlefield);
    g.objects[c.0 as usize].since_turn = 0;
    c
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

/// Casts `name` from `p`'s hand with these targets and answers, then passes until the stack is
/// empty.
fn cast(g: &mut Game, p: usize, name: &str, targets: &[Target], answers: &[Action]) -> ObjId {
    let c = hand(g, p, name);
    act(g, Action::Cast(c));
    for &t in targets {
        act(g, Action::Target(t));
    }
    resolve_all(g, answers);
    c
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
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

/// Player 0 attacks with `attackers`, then the game runs until player 0's second main phase.
fn attack(g: &mut Game, attackers: &[ObjId]) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

/// Starts player 0's turn `turn` and passes to its first main phase (the game may end on the way).
fn next_turn(g: &mut Game, turn: u32) {
    g.start_turn(turn, 0);
    while g.result.is_none() && g.step != Step::Main1 {
        act(g, Action::PassPriority);
    }
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

fn pt(g: &Game, c: ObjId) -> (i32, i32) {
    (g.power(c), g.toughness(c))
}

fn attackers(g: &Game) -> Vec<ObjId> {
    g.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone())
}

#[test]
fn every_lane_lp_j_card_is_supported() {
    for &name in bolt_cards::scripts::PG_LP_J_SCRIPTED {
        supported(name);
    }
}

// ---- Anim Pakal, Thousandth Moon ----

#[test]
fn anim_pakal_grows_and_makes_that_many_attacking_gnomes() {
    let mut g = table();
    let pakal = ready(&mut g, 0, "Anim Pakal, Thousandth Moon");
    g.objects[pakal.0 as usize].counters = 1;
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let life = g.players[1].life;
    attack(&mut g, &[bears]);
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(pakal).counters, 2, "a +1/+1 counter first");
    let gnomes = tokens(&g, 0, "Gnome");
    assert_eq!(gnomes.len(), 2, "X is the counters after it got one");
    for &gn in &gnomes {
        assert!(g.obj(gn).tapped, "tapped");
        assert!(attackers(&g).contains(&gn), "and attacking");
        assert!(g.types_of(gn).artifact && g.types_of(gn).creature);
        assert_eq!(pt(&g, gn), (1, 1));
    }
    assert!(!attackers(&g).contains(&pakal), "Anim Pakal itself stayed home");
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[1].life, life - 4, "the Bears and two Gnomes");
}

#[test]
fn anim_pakal_ignores_an_attack_by_gnomes_alone() {
    let mut g = table();
    let pakal = ready(&mut g, 0, "Anim Pakal, Thousandth Moon");
    let gnome = token(&mut g, 0, "Gnome");
    attack(&mut g, &[gnome]);
    assert!(g.items.is_empty(), "no trigger");
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.obj(pakal).counters, 0);
    assert_eq!(tokens(&g, 0, "Gnome").len(), 1);
}

#[test]
fn anim_pakal_attacking_itself_counts_as_a_non_gnome() {
    let mut g = table();
    let pakal = ready(&mut g, 0, "Anim Pakal, Thousandth Moon");
    let gnome = token(&mut g, 0, "Gnome");
    attack(&mut g, &[pakal, gnome]);
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(pakal).counters, 1);
    assert_eq!(tokens(&g, 0, "Gnome").len(), 2, "one new Gnome");
}

// ---- Assemble the Legion ----

#[test]
fn assemble_the_legion_musters_more_hasty_soldiers_each_upkeep() {
    let mut g = table();
    let legion = put(&mut g, 0, "Assemble the Legion");
    next_turn(&mut g, 5);
    assert_eq!(g.obj(legion).kind_counters, 1, "a muster counter");
    let soldiers = tokens(&g, 0, "Soldier");
    assert_eq!(soldiers.len(), 1);
    let s = soldiers[0];
    assert!(g.keywords(s).has(Keywords::HASTE));
    assert_eq!(g.colors_of(s), [true, false, false, true, false], "red and white");
    assert_eq!(pt(&g, s), (1, 1));
    next_turn(&mut g, 7);
    assert_eq!(g.obj(legion).kind_counters, 2);
    assert_eq!(tokens(&g, 0, "Soldier").len(), 3, "one, then two more");
}

// ---- Awakening Zone ----

#[test]
fn awakening_zone_may_make_an_eldrazi_spawn_each_upkeep() {
    let mut g = table();
    put(&mut g, 0, "Awakening Zone");
    g.start_turn(5, 0);
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    act(&mut g, Action::Yes);
    advance(&mut g, |g| g.step == Step::Main1);
    let spawn = tokens(&g, 0, "Eldrazi Spawn");
    assert_eq!(spawn.len(), 1);
    assert_eq!(pt(&g, spawn[0]), (0, 1));
    assert!(
        g.def_of(spawn[0]).sac_for_mana,
        "Sacrifice this token: Add {{C}}."
    );
    g.start_turn(7, 0);
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    act(&mut g, Action::No);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(tokens(&g, 0, "Eldrazi Spawn").len(), 1, "declined");
}

// ---- Cryptolith Rite ----

fn mana_colors(g: &Game, id: ObjId) -> Vec<[bool; 5]> {
    g.mana_sources(0)
        .into_iter()
        .filter(|&(x, _)| x == id)
        .map(|(_, m)| m.colors)
        .collect()
}

#[test]
fn cryptolith_rite_lets_your_creatures_tap_for_any_color() {
    let mut g = game(&[]);
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    assert!(mana_colors(&g, bears).is_empty());
    assert!(!g.legal_actions().contains(&Action::Cast(bolt)));
    put(&mut g, 0, "Cryptolith Rite");
    assert_eq!(mana_colors(&g, bears), [[true; 5]]);
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    assert!(mana_colors(&g, theirs).is_empty(), "creatures you control");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    resolve_all(&mut g, &[]);
    assert!(g.obj(bears).tapped, "paid with the Bears");
}

// ---- Deranged Hermit ----

#[test]
fn deranged_hermit_makes_four_squirrels_and_pumps_every_squirrel() {
    let mut g = table();
    let theirs = token(&mut g, 1, "Squirrel");
    let hermit = cast(&mut g, 0, "Deranged Hermit", &[], &[]);
    let squirrels = tokens(&g, 0, "Squirrel");
    assert_eq!(squirrels.len(), 4);
    for &s in &squirrels {
        assert_eq!(pt(&g, s), (2, 2));
    }
    assert_eq!(pt(&g, theirs), (2, 2), "Squirrel creatures: anyone's");
    assert_eq!(pt(&g, hermit), (1, 1), "an Elf");
    // Echo: not paid, so it's sacrificed and the Squirrels shrink.
    g.start_turn(5, 0);
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    act(&mut g, Action::No);
    resolve_all(&mut g, &[]);
    assert_eq!(zone(&g, hermit), Zone::Graveyard);
    assert_eq!(pt(&g, squirrels[0]), (1, 1));
}

// ---- Epic Struggle ----

#[test]
fn epic_struggle_wins_with_twenty_creatures_at_upkeep() {
    let mut g = table();
    put(&mut g, 0, "Epic Struggle");
    for _ in 0..19 {
        put(&mut g, 0, "Grizzly Bears");
    }
    next_turn(&mut g, 5);
    assert!(g.result.is_none(), "nineteen creatures");
    put(&mut g, 0, "Grizzly Bears");
    next_turn(&mut g, 7);
    assert_eq!(g.result, Some(Outcome::Winner(0)));
}

// ---- Glare of Subdual ----

#[test]
fn glare_of_subdual_taps_your_creature_to_tap_an_artifact_or_creature() {
    let mut g = table();
    let glare = put(&mut g, 0, "Glare of Subdual");
    let elf = put(&mut g, 0, "Llanowar Elves"); // summoning sick: still fine
    let bears = ready(&mut g, 1, "Grizzly Bears");
    let ring = put(&mut g, 1, "Sol Ring");
    assert!(g.legal_actions().contains(&Action::ActivateWith(glare, 0, elf)));
    act(&mut g, Action::ActivateWith(glare, 0, elf));
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[]);
    assert!(g.obj(elf).tapped && g.obj(bears).tapped);
    let elf2 = put(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::ActivateWith(glare, 0, elf2));
    act(&mut g, Action::Target(obj(ring)));
    resolve_all(&mut g, &[]);
    assert!(g.obj(ring).tapped, "an artifact");
    assert!(
        !g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::ActivateWith(x, 0, _) if *x == glare)),
        "no untapped creature left to tap"
    );
}

// ---- Hour of Reckoning ----

#[test]
fn hour_of_reckoning_is_convoked_and_destroys_only_nontoken_creatures() {
    let mut g = game(&["Plains", "Plains", "Plains"]);
    let squirrels: Vec<ObjId> = (0..4).map(|_| token(&mut g, 0, "Squirrel")).collect();
    let mine = ready(&mut g, 0, "Grizzly Bears");
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    let their_token = token(&mut g, 1, "Squirrel");
    let hour = hand(&mut g, 0, "Hour of Reckoning");
    g.objects[mine.0 as usize].tapped = true; // so only the Squirrels can convoke
    assert!(
        g.legal_actions().contains(&Action::Cast(hour)),
        "three Plains and four creatures"
    );
    act(&mut g, Action::Cast(hour));
    resolve_all(&mut g, &[]);
    assert_eq!(zone(&g, mine), Zone::Graveyard);
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    assert_eq!(zone(&g, their_token), Zone::Battlefield);
    for &s in &squirrels {
        assert_eq!(zone(&g, s), Zone::Battlefield, "tokens survive");
        assert!(g.obj(s).tapped, "tapped to convoke");
    }
}

// ---- Jetmir, Nexus of Revels ----

#[test]
fn jetmir_grows_your_team_at_three_six_and_nine_creatures() {
    let mut g = table();
    let jetmir = ready(&mut g, 0, "Jetmir, Nexus of Revels");
    let theirs: Vec<ObjId> = (0..9).map(|_| ready(&mut g, 1, "Grizzly Bears")).collect();
    assert_eq!(pt(&g, jetmir), (5, 4), "alone");
    let mut bears = vec![ready(&mut g, 0, "Grizzly Bears")];
    assert_eq!(pt(&g, bears[0]), (2, 2), "two creatures");
    bears.push(ready(&mut g, 0, "Grizzly Bears"));
    let b = bears[0];
    assert_eq!(pt(&g, b), (3, 2), "three: +1/+0");
    assert!(g.keywords(b).has(Keywords::VIGILANCE));
    assert!(!g.keywords(b).has(Keywords::TRAMPLE));
    for _ in 0..3 {
        bears.push(ready(&mut g, 0, "Grizzly Bears"));
    }
    assert_eq!(pt(&g, b), (4, 2), "six: +2/+0");
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
    assert!(!g.keywords(b).has(Keywords::DOUBLE_STRIKE));
    for _ in 0..3 {
        bears.push(ready(&mut g, 0, "Grizzly Bears"));
    }
    assert_eq!(pt(&g, b), (5, 2), "nine: +3/+0");
    assert_eq!(pt(&g, jetmir), (8, 4), "Jetmir too");
    assert!(g.keywords(b).has(Keywords::DOUBLE_STRIKE));
    for &t in &theirs {
        assert_eq!(pt(&g, t), (2, 2), "creatures you control");
        assert!(!g.keywords(t).has(Keywords::VIGILANCE));
    }
}

// ---- March of Souls ----

#[test]
fn march_of_souls_replaces_each_destroyed_creature_with_a_spirit_for_its_controller() {
    let mut g = table();
    let mine = [
        ready(&mut g, 0, "Grizzly Bears"),
        ready(&mut g, 0, "Llanowar Elves"),
    ];
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    cast(&mut g, 0, "March of Souls", &[], &[]);
    assert!(mine.iter().all(|&c| zone(&g, c) == Zone::Graveyard));
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    let spirits = tokens(&g, 0, "Spirit");
    assert_eq!(spirits.len(), 2);
    assert_eq!(tokens(&g, 1, "Spirit").len(), 1);
    assert!(g.keywords(spirits[0]).has(Keywords::FLYING));
    assert_eq!(pt(&g, spirits[0]), (1, 1));
    assert_eq!(g.colors_of(spirits[0]), [true, false, false, false, false]);
}

// ---- Marisi, Breaker of the Coil ----

/// Player 0 attacks with `attacker`; the game runs until player 1 has priority in the declare
/// attackers step.
fn opponent_priority_in_combat(g: &mut Game, attacker: ObjId) {
    attack(g, &[attacker]);
    advance(g, |g| {
        g.pending == Pending::Priority(1) && g.step == Step::DeclareAttackers
    });
}

#[test]
fn marisi_stops_opponents_casting_spells_during_combat() {
    let mut g = table();
    let marisi = ready(&mut g, 0, "Marisi, Breaker of the Coil");
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    opponent_priority_in_combat(&mut g, marisi);
    assert!(!g.legal_actions().contains(&Action::Cast(bolt)));
    // Without Marisi, the same Bolt is castable then.
    let mut h = table();
    let bears = ready(&mut h, 0, "Grizzly Bears");
    let bolt = hand(&mut h, 1, "Lightning Bolt");
    opponent_priority_in_combat(&mut h, bears);
    assert!(h.legal_actions().contains(&Action::Cast(bolt)));
}

#[test]
fn marisi_leaves_spells_castable_outside_combat_and_its_controller_unaffected() {
    let mut g = table();
    ready(&mut g, 0, "Marisi, Breaker of the Coil");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    assert!(g.legal_actions().contains(&Action::Cast(bolt)), "main phase");
    let bears = ready(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[bears]);
    advance(&mut g, |g| {
        g.pending == Pending::Priority(0) && g.step == Step::DeclareAttackers
    });
    assert!(
        g.legal_actions().contains(&Action::Cast(bolt)),
        "you may, in combat"
    );
}

#[test]
fn marisi_goads_the_damaged_players_creatures() {
    let mut g = table();
    ready(&mut g, 0, "Marisi, Breaker of the Coil");
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let theirs = [
        ready(&mut g, 1, "Grizzly Bears"),
        ready(&mut g, 1, "Llanowar Elves"),
    ];
    attack(&mut g, &[bears]);
    advance(&mut g, |g| g.step == Step::Main2);
    for &t in &theirs {
        assert!(g.is_goaded(t), "goaded");
    }
    assert!(!g.is_goaded(bears));
}

#[test]
fn marisi_goads_nothing_without_combat_damage_to_a_player() {
    let mut g = table();
    let marisi = ready(&mut g, 0, "Marisi, Breaker of the Coil");
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    let _ = marisi;
    advance(&mut g, |g| g.step == Step::Main2);
    assert!(!g.is_goaded(theirs));
}

// ---- Shaman of Forgotten Ways ----

#[test]
fn shaman_of_forgotten_ways_makes_two_mixed_colors_for_creature_spells_only() {
    let mut g = game(&[]);
    let shaman = ready(&mut g, 0, "Shaman of Forgotten Ways");
    let rg = hand(&mut g, 0, "Zhur-Taa Druid"); // {R}{G}
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    // Abilities in WUBRG pairs: WW WU WB WR WG UU UB UR UG BB BR BG RR RG GG, then formidable.
    act(&mut g, Action::Activate(shaman, 13)); // {R}{G}
    resolve_all(&mut g, &[]);
    let legal = g.legal_actions();
    assert!(!legal.contains(&Action::Cast(bolt)), "creature spells only");
    assert!(legal.contains(&Action::Cast(rg)), "{{R}}{{G}}: {legal:?}");
    act(&mut g, Action::Cast(rg));
    resolve_all(&mut g, &[]);
    assert_eq!(zone(&g, rg), Zone::Battlefield);
}

#[test]
fn shaman_of_forgotten_ways_formidable_needs_total_power_eight() {
    let mut g = table();
    let shaman = ready(&mut g, 0, "Shaman of Forgotten Ways");
    ready(&mut g, 0, "Grizzly Bears");
    ready(&mut g, 1, "Grizzly Bears");
    ready(&mut g, 1, "Grizzly Bears");
    let formidable = Action::Activate(shaman, 15);
    assert!(!g.legal_actions().contains(&formidable), "total power 4");
    ready(&mut g, 0, "Shivan Dragon");
    assert!(g.legal_actions().contains(&formidable), "total power 9");
    act(&mut g, formidable);
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].life, 3, "three creatures");
    assert_eq!(g.players[1].life, 2, "two creatures");
}

// ---- Thunderfoot Baloth ----

#[test]
fn thunderfoot_baloth_lieutenant_needs_your_commander() {
    let mut g = table();
    let baloth = ready(&mut g, 0, "Thunderfoot Baloth");
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    assert_eq!(pt(&g, baloth), (5, 5));
    assert!(g.keywords(baloth).has(Keywords::TRAMPLE));
    assert_eq!(pt(&g, bears), (2, 2));
    assert!(!g.keywords(bears).has(Keywords::TRAMPLE));
    let bello = g.commanders[0].expect("a commander");
    act(&mut g, Action::Cast(bello));
    resolve_all(&mut g, &[]);
    assert_eq!(zone(&g, bello), Zone::Battlefield);
    assert_eq!(pt(&g, baloth), (7, 7));
    assert_eq!(pt(&g, bears), (4, 4));
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
    assert!(g.keywords(bello).has(Keywords::TRAMPLE), "the commander too");
    assert_eq!(pt(&g, theirs), (2, 2), "creatures you control");
}

#[test]
fn thunderfoot_baloth_ignores_the_opponents_commander() {
    let mut g = table();
    let baloth = ready(&mut g, 0, "Thunderfoot Baloth");
    g.start_turn(4, 1);
    advance(&mut g, |g| g.step == Step::Main1);
    let theirs = g.commanders[1].expect("a commander");
    act(&mut g, Action::Cast(theirs));
    resolve_all(&mut g, &[]);
    assert_eq!(zone(&g, theirs), Zone::Battlefield);
    assert_eq!(pt(&g, baloth), (5, 5));
}

// ---- Urabrask the Hidden ----

#[test]
fn urabrask_gives_your_creatures_haste_and_taps_opponents_entering_creatures() {
    let mut g = table();
    put(&mut g, 0, "Urabrask the Hidden");
    let fresh = cast(&mut g, 0, "Grizzly Bears", &[], &[]);
    assert!(g.keywords(fresh).has(Keywords::HASTE));
    assert!(!g.obj(fresh).tapped, "yours enter untapped");
    g.start_turn(4, 1);
    advance(&mut g, |g| g.step == Step::Main1);
    let theirs = cast(&mut g, 1, "Grizzly Bears", &[], &[]);
    assert!(g.obj(theirs).tapped, "an opponent's creature enters tapped");
    assert!(!g.keywords(theirs).has(Keywords::HASTE));
}
