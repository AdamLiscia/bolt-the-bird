//! Mac lane O, RuricMo's goad deck (NL 1602, Nelly Borca, Impulsive Accuser): one behavior test per
//! card (engine pieces in game/lp_o.rs).
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj, play, resolve_all};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

fn supported(name: &str) {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
}

/// A token definition in the CMD pool by name (the last one of that name).
fn token_def(name: &str) -> usize {
    let s = set("CMD").unwrap();
    (0..s.defs.len())
        .rev()
        .find(|&i| s.defs[i].token && s.defs[i].name == name)
        .unwrap_or_else(|| panic!("no {name} token"))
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

/// A creature that has been under `p`'s control since the start of the turn.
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

/// `name` put onto the battlefield under `p`'s control attached to `on`.
fn enchant(g: &mut Game, p: usize, name: &str, on: ObjId) -> ObjId {
    let a = hand(g, p, name);
    let z = g.obj(on).zcc;
    assert!(g.put_aura_attached(a, on, z, p), "{name} attaches");
    a
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&c| g.def_of(c).token && g.def_of(c).name == name)
        .collect()
}

fn untap_lands(g: &mut Game, p: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    for l in lands {
        g.objects[l.0 as usize].tapped = false;
    }
}

fn decision(g: &Game) -> Decision {
    match (&g.pending, &g.decision) {
        (Pending::Decide(_), Some(d)) => d.clone(),
        _ => panic!("no decision pending: {:?}", g.pending),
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

/// Player `p` (the active player) declares these attackers, then finishes.
fn attack_with(g: &mut Game, p: usize, attackers: &[ObjId]) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(p));
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

/// Whether `p` (the active player) may declare `x` as an attacker this combat: passes to the
/// declare attackers step (skipped when nothing can attack) or the second main phase.
fn can_attack(g: &mut Game, p: usize, x: ObjId) -> bool {
    advance(g, |g| {
        g.pending == Pending::DeclareAttackers(p) || g.step == Step::Main2
    });
    g.pending == Pending::DeclareAttackers(p) && g.legal_actions().contains(&Action::Attack(x))
}

/// Player 1 casts `name` on their own turn (it must be their main phase with priority) and
/// passes; player 0 may respond with `response` (cast, with its targets), then everything
/// resolves with `answers`.
fn opponent_casts(
    g: &mut Game,
    name: &str,
    targets: &[Target],
    response: Option<(ObjId, &[Target])>,
    answers: &[Action],
) {
    let c = hand(g, 1, name);
    act(g, Action::Cast(c));
    for &t in targets {
        act(g, Action::Target(t));
    }
    if let Some((r, ts)) = response {
        act(g, Action::PassPriority);
        assert_eq!(g.pending, Pending::Priority(0));
        act(g, Action::Cast(r));
        for &t in ts {
            act(g, Action::Target(t));
        }
    }
    resolve_all(g, answers);
}

/// Starts `p`'s turn `turn` and passes to its first main phase.
fn turn(g: &mut Game, turn: u32, p: usize) {
    g.start_turn(turn, p);
    advance(g, |g| g.result.is_some() || g.step == Step::Main1);
}

/// Activates ability `n` of `src` with these targets and answers, then resolves the stack.
fn activate(g: &mut Game, src: ObjId, n: usize, targets: &[Target], answers: &[Action]) {
    act(g, Action::Activate(src, n));
    for &t in targets {
        act(g, Action::Target(t));
    }
    resolve_all(g, answers);
}

fn cast(g: &mut Game, p: usize, name: &str, targets: &[Target], answers: &[Action]) -> ObjId {
    let c = hand(g, p, name);
    play(g, c, false, targets, answers);
    c
}

#[test]
fn every_lane_lp_o_card_is_supported() {
    let s = set("CMD").unwrap();
    let missing: Vec<&str> = bolt_cards::scripts::PG_LP_O_SCRIPTED
        .iter()
        .copied()
        .filter(|&n| !s.supported[cid(n)])
        .collect();
    assert!(missing.is_empty(), "unsupported: {missing:?}");
}

// ---- Lands ----

#[test]
fn access_tunnel_makes_a_small_creature_unblockable() {
    let mut g = table();
    let tunnel = put(&mut g, 0, "Access Tunnel");
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let big = ready(&mut g, 0, "Colossal Dreadmaw");
    act(&mut g, Action::Activate(tunnel, 0));
    assert!(g.legal_actions().contains(&Action::Target(obj(bears))));
    assert!(
        !g.legal_actions().contains(&Action::Target(obj(big))),
        "power 6: not a legal target"
    );
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[]);
    assert!(g.keywords(bears).has(Keywords::UNBLOCKABLE));
    assert!(g.obj(tunnel).tapped);
}

#[test]
fn furycalm_snarl_enters_tapped_without_a_mountain_or_plains_to_reveal() {
    let mut g = table();
    for c in g.players[0].hand.clone() {
        g.objects[c.0 as usize].zone = Zone::Exile;
    }
    g.players[0].hand.clear();
    let snarl = hand(&mut g, 0, "Furycalm Snarl");
    act(&mut g, Action::PlayLand(snarl));
    resolve_all(&mut g, &[]);
    assert!(g.obj(snarl).tapped);
    let mut h = table();
    let snarl = hand(&mut h, 0, "Furycalm Snarl");
    hand(&mut h, 0, "Mountain");
    act(&mut h, Action::PlayLand(snarl));
    while matches!(h.pending, Pending::Decide(_)) {
        act(&mut h, Action::Yes);
    }
    assert!(!h.obj(snarl).tapped, "revealed a Mountain");
}

#[test]
fn needle_spires_becomes_a_double_striking_red_and_white_elemental() {
    let mut g = table();
    let spires = put(&mut g, 0, "Needle Spires");
    assert!(!g.types_of(spires).creature);
    activate(&mut g, spires, 0, &[], &[]);
    assert!(g.types_of(spires).creature && g.types_of(spires).land);
    assert_eq!(pt(&g, spires), (2, 1));
    assert!(g.keywords(spires).has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn scavenger_grounds_sacrifices_a_desert_to_exile_all_graveyards() {
    let mut g = table();
    let grounds = put(&mut g, 0, "Scavenger Grounds");
    let mine = grave(&mut g, 0, "Grizzly Bears");
    let theirs = grave(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::ActivateWith(grounds, 0, grounds));
    resolve_all(&mut g, &[]);
    assert_eq!(zone(&g, mine), Zone::Exile);
    assert_eq!(zone(&g, theirs), Zone::Exile);
    assert_eq!(zone(&g, grounds), Zone::Exile, "the sacrificed Desert too");
}

#[test]
fn slayers_stronghold_pumps_and_grants_vigilance_and_haste() {
    let mut g = table();
    let hold = put(&mut g, 0, "Slayers' Stronghold");
    let bears = put(&mut g, 0, "Grizzly Bears");
    activate(&mut g, hold, 0, &[obj(bears)], &[]);
    assert_eq!(pt(&g, bears), (4, 2));
    assert!(g.keywords(bears).has(Keywords::VIGILANCE.with(Keywords::HASTE)));
    attack_with(&mut g, 0, &[bears]);
    assert!(!g.obj(bears).tapped, "vigilance");
}

#[test]
fn throne_of_the_high_city_makes_you_the_monarch() {
    let mut g = table();
    let throne = put(&mut g, 0, "Throne of the High City");
    activate(&mut g, throne, 0, &[], &[]);
    assert_eq!(g.monarch.map(|m| m.0), Some(0));
    assert_eq!(zone(&g, throne), Zone::Graveyard);
}

// ---- Goad ----

#[test]
fn disrupt_decorum_goads_only_the_opponents_creatures() {
    let mut g = table();
    let mine = ready(&mut g, 0, "Grizzly Bears");
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    cast(&mut g, 0, "Disrupt Decorum", &[], &[]);
    assert!(g.is_goaded(theirs));
    assert!(!g.is_goaded(mine));
    // On their turn it must attack.
    turn(&mut g, 4, 1);
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(1));
    assert!(!g.legal_actions().contains(&Action::FinishAttacks));
}

#[test]
fn shiny_impetus_pumps_goads_and_makes_treasure_for_its_controller() {
    let mut g = table();
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    enchant(&mut g, 0, "Shiny Impetus", theirs);
    assert_eq!(pt(&g, theirs), (4, 4));
    assert!(g.is_goaded(theirs));
    turn(&mut g, 4, 1);
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(1));
    assert!(!g.legal_actions().contains(&Action::FinishAttacks));
    act(&mut g, Action::Attack(theirs));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.items.is_empty() && g.step == Step::DeclareAttackers);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1, "the Aura's controller");
    assert!(tokens(&g, 1, "Treasure").is_empty());
}

// ---- Spells and the rest ----

#[test]
fn mob_verdict_hits_the_opponent_and_their_creatures_and_draws() {
    let mut g = table();
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    let mine = ready(&mut g, 0, "Grizzly Bears");
    let before = g.players[0].hand.len();
    cast(&mut g, 0, "Mob Verdict", &[], &[]);
    assert_eq!(g.players[1].life, 38);
    assert_eq!(g.players[0].life, 40);
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    assert_eq!(zone(&g, mine), Zone::Battlefield);
    assert_eq!(g.players[0].hand.len(), before + 1, "one vote: one card");
}

#[test]
fn soul_snare_exiles_a_creature_attacking_you() {
    let mut g = table();
    let snare = put(&mut g, 0, "Soul Snare");
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    turn(&mut g, 4, 1);
    attack_with(&mut g, 1, &[theirs]);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    act(&mut g, Action::Activate(snare, 0));
    act(&mut g, Action::Target(obj(theirs)));
    advance(&mut g, |g| g.items.is_empty());
    assert_eq!(zone(&g, theirs), Zone::Exile);
    assert_eq!(zone(&g, snare), Zone::Graveyard);
}

#[test]
fn wall_of_omens_draws_on_entering_and_cant_attack() {
    let mut g = table();
    let before = g.players[0].hand.len();
    let wall = cast(&mut g, 0, "Wall of Omens", &[], &[]);
    assert_eq!(g.players[0].hand.len(), before + 1);
    g.objects[wall.0 as usize].since_turn = 0;
    assert!(!can_attack(&mut g, 0, wall), "defender");
}

#[test]
fn windborn_muse_taxes_each_attacker() {
    let mut g = table();
    put(&mut g, 0, "Windborn Muse");
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    turn(&mut g, 4, 1);
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(1));
    let untapped = |g: &Game| {
        g.permanents(1)
            .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
            .count()
    };
    let before = untapped(&g);
    act(&mut g, Action::Attack(theirs));
    assert_eq!(untapped(&g), before - 2, "paid {{2}}");
}

// ---- Goad and suspect ----

#[test]
fn agitator_ant_lets_each_player_grow_a_creature_and_goads_it() {
    let mut g = table();
    put(&mut g, 0, "Agitator Ant");
    let mine = ready(&mut g, 0, "Grizzly Bears");
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(g.pending, Pending::Decide(0));
    act(&mut g, Action::Pick(mine));
    assert_eq!(g.pending, Pending::Decide(1));
    act(&mut g, Action::Pick(theirs));
    assert_eq!(pt(&g, mine), (4, 4));
    assert_eq!(pt(&g, theirs), (4, 4));
    assert!(g.is_goaded(mine) && g.is_goaded(theirs));
}

#[test]
fn agitator_ant_goads_nothing_for_a_player_who_declines() {
    let mut g = table();
    put(&mut g, 0, "Agitator Ant");
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    // Player 0 controls the Ant (a creature): asked first, declines.
    act(&mut g, Action::No);
    act(&mut g, Action::No);
    assert_eq!(pt(&g, theirs), (2, 2));
    assert!(!g.is_goaded(theirs));
}

#[test]
fn bloodthirsty_blade_moves_onto_an_opposing_creature_and_goads_it() {
    let mut g = table();
    let blade = put(&mut g, 0, "Bloodthirsty Blade");
    let mine = ready(&mut g, 0, "Grizzly Bears");
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(blade, 0));
    assert!(
        !g.legal_actions().contains(&Action::Target(obj(mine))),
        "an opponent's creature only"
    );
    act(&mut g, Action::Target(obj(theirs)));
    resolve_all(&mut g, &[]);
    assert_eq!(pt(&g, theirs), (4, 2));
    assert!(g.is_goaded(theirs));
    assert_eq!(g.obj(blade).controller, 0);
}

#[test]
fn havoc_eater_goads_and_grows_by_that_power() {
    let mut g = table();
    let wurm = ready(&mut g, 1, "Colossal Dreadmaw");
    let eater = cast(&mut g, 0, "Havoc Eater", &[], &[Action::Target(obj(wurm))]);
    assert!(g.is_goaded(wurm));
    assert_eq!(pt(&g, eater), (3 + 6, 3 + 6));
}

#[test]
fn hot_pursuit_suspects_and_goads_while_it_remains() {
    let mut g = table();
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    let hp = cast(&mut g, 0, "Hot Pursuit", &[], &[Action::Target(obj(theirs))]);
    assert!(g.lpo_suspected(theirs));
    assert!(g.keywords(theirs).has(Keywords::MENACE), "suspected: menace");
    assert!(g.is_goaded(theirs));
    // Turns later it's still goaded while Hot Pursuit remains.
    turn(&mut g, 7, 0);
    assert!(g.is_goaded(theirs));
    assert_eq!(zone(&g, hp), Zone::Battlefield);
}

#[test]
fn a_suspected_creature_cant_block() {
    let mut g = table();
    let mine = ready(&mut g, 0, "Grizzly Bears");
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    cast(&mut g, 0, "Hot Pursuit", &[], &[Action::Target(obj(theirs))]);
    attack_with(&mut g, 0, &[mine]);
    // The declare blockers step is skipped when nothing can block.
    advance(&mut g, |g| {
        g.pending == Pending::DeclareBlockers(1) || g.step == Step::Main2
    });
    assert!(!g
        .legal_actions()
        .iter()
        .any(|a| matches!(a, Action::Block { blocker: b, .. } if *b == theirs)));
}

#[test]
fn nelly_borca_suspects_on_attack_and_goads_every_suspected_creature() {
    let mut g = table();
    let nelly = ready(&mut g, 0, "Nelly Borca, Impulsive Accuser");
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::Attack(nelly));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    act(&mut g, Action::Target(obj(theirs)));
    advance(&mut g, |g| g.items.is_empty());
    assert!(g.lpo_suspected(theirs));
    assert!(g.is_goaded(theirs));
    assert!(!g.obj(nelly).tapped, "vigilance");
}

#[test]
fn ransom_note_surveils_then_goads() {
    let mut g = table();
    let note = cast(&mut g, 0, "Ransom Note", &[], &[Action::No]);
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    activate(&mut g, note, 1, &[obj(theirs)], &[]);
    assert!(g.is_goaded(theirs));
    assert_eq!(zone(&g, note), Zone::Graveyard);
}

#[test]
fn ransom_note_cloaks_the_top_card_face_down_and_draws() {
    let mut g = table();
    let note = put(&mut g, 0, "Ransom Note");
    let top = *g.players[0].library.last().unwrap();
    activate(&mut g, note, 0, &[], &[]);
    assert_eq!(zone(&g, top), Zone::Battlefield);
    assert!(g.obj(top).face_down);
    assert_eq!(pt(&g, top), (2, 2));
    let note2 = put(&mut g, 0, "Ransom Note");
    let before = g.players[0].hand.len();
    activate(&mut g, note2, 2, &[], &[]);
    assert_eq!(g.players[0].hand.len(), before + 1);
}

#[test]
fn redemption_arc_makes_it_indestructible_and_goaded_and_can_exile_it() {
    let mut g = table();
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    let arc = enchant(&mut g, 0, "Redemption Arc", theirs);
    assert!(g.keywords(theirs).has(Keywords::INDESTRUCTIBLE));
    assert!(g.is_goaded(theirs));
    activate(&mut g, arc, 0, &[], &[]);
    assert_eq!(zone(&g, theirs), Zone::Exile);
}

#[test]
fn spectacular_showdown_gives_double_strike_and_goads() {
    let mut g = table();
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    cast(&mut g, 0, "Spectacular Showdown", &[obj(theirs)], &[]);
    assert!(g.keywords(theirs).has(Keywords::DOUBLE_STRIKE));
    assert!(g.is_goaded(theirs));
}

#[test]
fn spectacular_showdown_overloaded_hits_every_creature() {
    let mut g = table();
    let mine = ready(&mut g, 0, "Grizzly Bears");
    let theirs = ready(&mut g, 1, "Llanowar Elves");
    let c = hand(&mut g, 0, "Spectacular Showdown");
    play(&mut g, c, true, &[], &[]);
    for x in [mine, theirs] {
        assert!(g.keywords(x).has(Keywords::DOUBLE_STRIKE));
        assert!(g.is_goaded(x));
    }
}

#[test]
fn vengeful_ancestor_goads_and_pings_goaded_attackers_controllers() {
    let mut g = table();
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    cast(
        &mut g,
        0,
        "Vengeful Ancestor",
        &[],
        &[Action::Target(obj(theirs))],
    );
    assert!(g.is_goaded(theirs));
    turn(&mut g, 4, 1);
    attack_with(&mut g, 1, &[theirs]);
    advance(&mut g, |g| g.items.is_empty() && g.step == Step::DeclareAttackers);
    assert_eq!(g.players[1].life, 39, "1 damage to its controller");
}

#[test]
fn immortal_obligation_returns_their_creature_goaded_and_unable_to_attack_you() {
    let mut g = table();
    let dead = grave(&mut g, 1, "Grizzly Bears");
    let mine = ready(&mut g, 0, "Grizzly Bears");
    cast(&mut g, 0, "Immortal Obligation", &[obj(dead)], &[]);
    assert_eq!(zone(&g, dead), Zone::Battlefield);
    assert_eq!(g.obj(dead).controller, 1);
    assert!(g.is_goaded(dead));
    g.objects[dead.0 as usize].since_turn = 0;
    // It can't block your creatures.
    attack_with(&mut g, 0, &[mine]);
    advance(&mut g, |g| {
        g.pending == Pending::DeclareBlockers(1) || g.step == Step::Main2
    });
    assert!(!g
        .legal_actions()
        .iter()
        .any(|a| matches!(a, Action::Block { blocker: b, .. } if *b == dead)));
    // And it can't attack you (two players: at all), goaded or not.
    turn(&mut g, 4, 1);
    assert!(!can_attack(&mut g, 1, dead));
}

#[test]
fn take_the_bait_untaps_goads_and_prevents_combat_damage() {
    let mut g = table();
    let theirs = ready(&mut g, 1, "Colossal Dreadmaw");
    let bait = hand(&mut g, 0, "Take the Bait");
    assert!(
        !g.legal_actions().contains(&Action::Cast(bait)),
        "not on your own turn"
    );
    turn(&mut g, 4, 1);
    attack_with(&mut g, 1, &[theirs]);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    act(&mut g, Action::Cast(bait));
    advance(&mut g, |g| g.items.is_empty());
    assert!(!g.obj(theirs).tapped, "untapped");
    assert!(g.is_goaded(theirs));
    // The additional combat: goaded, it must attack again.
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(1));
    assert!(!g.legal_actions().contains(&Action::FinishAttacks));
    act(&mut g, Action::Attack(theirs));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[0].life, 40, "combat damage to you prevented");
}

// ---- Attack restrictions ----

#[test]
fn vow_of_duty_stops_the_creature_attacking_you() {
    let mut g = table();
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    enchant(&mut g, 0, "Vow of Duty", theirs);
    assert_eq!(pt(&g, theirs), (4, 4));
    assert!(g.keywords(theirs).has(Keywords::VIGILANCE));
    turn(&mut g, 4, 1);
    assert!(!can_attack(&mut g, 1, theirs));
}

#[test]
fn vow_of_lightning_on_your_own_creature_leaves_it_free_to_attack() {
    let mut g = table();
    let mine = ready(&mut g, 0, "Grizzly Bears");
    enchant(&mut g, 0, "Vow of Lightning", mine);
    assert!(g.keywords(mine).has(Keywords::FIRST_STRIKE));
    assert!(can_attack(&mut g, 0, mine));
}

#[test]
fn orzhov_advokist_stops_the_opponent_who_takes_counters_from_attacking() {
    let mut g = table();
    put(&mut g, 0, "Orzhov Advokist");
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    g.start_turn(5, 0);
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    act(&mut g, Action::No);
    act(&mut g, Action::Pick(theirs));
    assert_eq!(pt(&g, theirs), (4, 4));
    advance(&mut g, |g| g.step == Step::Main1);
    turn(&mut g, 6, 1);
    assert!(!can_attack(&mut g, 1, theirs));
}

#[test]
fn rite_of_the_raging_storm_gives_each_player_a_rager_that_cant_attack_you() {
    let mut g = table();
    put(&mut g, 0, "Rite of the Raging Storm");
    turn(&mut g, 4, 1);
    let ragers = tokens(&g, 1, "Lightning Rager");
    assert_eq!(ragers.len(), 1);
    assert_eq!(pt(&g, ragers[0]), (5, 1));
    assert!(!can_attack(&mut g, 1, ragers[0]));
    advance(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
    assert!(
        tokens(&g, 1, "Lightning Rager").is_empty(),
        "sacrificed at the end step"
    );
    let mine = tokens(&g, 0, "Lightning Rager");
    assert_eq!(mine.len(), 1);
    assert!(can_attack(&mut g, 0, mine[0]), "haste, and it may attack them");
}

#[test]
fn kazuul_makes_an_ogre_unless_the_attacker_pays() {
    let mut g = table();
    put(&mut g, 0, "Kazuul, Tyrant of the Cliffs");
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    turn(&mut g, 4, 1);
    attack_with(&mut g, 1, &[theirs]);
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(1)));
    act(&mut g, Action::No);
    advance(&mut g, |g| g.items.is_empty());
    assert_eq!(tokens(&g, 0, "Ogre").len(), 1);
}

#[test]
fn frontier_warmonger_gives_your_attackers_menace() {
    let mut g = table();
    put(&mut g, 0, "Frontier Warmonger");
    let mine = ready(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, 0, &[mine]);
    advance(&mut g, |g| g.items.is_empty() && g.step == Step::DeclareAttackers);
    assert!(g.keywords(mine).has(Keywords::MENACE));
}

#[test]
fn duelists_heritage_grants_double_strike_to_an_attacker() {
    let mut g = table();
    put(&mut g, 0, "Duelist's Heritage");
    let mine = ready(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, 0, &[mine]);
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    act(&mut g, Action::Target(obj(mine)));
    advance(&mut g, |g| g.items.is_empty() && g.step == Step::DeclareAttackers);
    assert!(g.keywords(mine).has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn curse_of_opulence_makes_gold_when_its_player_is_attacked() {
    let mut g = table();
    let curse = hand(&mut g, 0, "Curse of Opulence");
    play(&mut g, curse, false, &[Target::Player(1)], &[]);
    assert_eq!(g.obj(curse).enchanted_player, Some(1));
    let mine = ready(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, 0, &[mine]);
    advance(&mut g, |g| g.items.is_empty() && g.step == Step::DeclareAttackers);
    assert_eq!(tokens(&g, 0, "Gold").len(), 1);
}

#[test]
fn labyrinth_of_skophos_removes_an_attacker_from_combat() {
    let mut g = table();
    let lab = put(&mut g, 0, "Labyrinth of Skophos");
    let theirs = ready(&mut g, 1, "Colossal Dreadmaw");
    let idle = ready(&mut g, 1, "Grizzly Bears");
    turn(&mut g, 4, 1);
    attack_with(&mut g, 1, &[theirs]);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    untap_lands(&mut g, 0);
    act(&mut g, Action::Activate(lab, 0));
    assert!(!g.legal_actions().contains(&Action::Target(obj(idle))));
    act(&mut g, Action::Target(obj(theirs)));
    advance(&mut g, |g| g.items.is_empty());
    assert!(!attackers(&g).contains(&theirs));
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[0].life, 40);
}

#[test]
fn soul_snare_and_stalking_leonin_exile_attackers() {
    let mut g = table();
    let leonin = ready(&mut g, 0, "Stalking Leonin");
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    turn(&mut g, 4, 1);
    attack_with(&mut g, 1, &[theirs]);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    act(&mut g, Action::Activate(leonin, 0));
    act(&mut g, Action::Target(obj(theirs)));
    advance(&mut g, |g| g.items.is_empty());
    assert_eq!(zone(&g, theirs), Zone::Exile);
    assert!(g.obj(leonin).used_once);
}

// ---- Damage ----

#[test]
fn fiendish_duo_doubles_damage_to_the_opponent_from_any_source() {
    let mut g = table();
    put(&mut g, 0, "Fiendish Duo");
    cast(&mut g, 0, "Lightning Bolt", &[Target::Player(1)], &[]);
    assert_eq!(g.players[1].life, 34);
    cast(&mut g, 0, "Lightning Bolt", &[Target::Player(0)], &[]);
    assert_eq!(g.players[0].life, 37, "not to you");
}

#[test]
fn anya_grows_and_is_indestructible_when_the_opponent_is_below_half() {
    let mut g = table();
    let anya = put(&mut g, 0, "Anya, Merciless Angel");
    assert_eq!(pt(&g, anya), (4, 4));
    g.players[1].life = 20;
    assert_eq!(pt(&g, anya), (4, 4), "exactly half isn't less");
    assert!(!g.keywords(anya).has(Keywords::INDESTRUCTIBLE));
    g.players[1].life = 19;
    assert_eq!(pt(&g, anya), (7, 7));
    assert!(g.keywords(anya).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn boros_reckoner_returns_the_damage_to_any_target() {
    let mut g = table();
    let reck = put(&mut g, 0, "Boros Reckoner");
    turn(&mut g, 4, 1);
    opponent_casts(
        &mut g,
        "Lightning Bolt",
        &[obj(reck)],
        None,
        &[Action::Target(Target::Player(1))],
    );
    assert_eq!(g.players[1].life, 37);
}

#[test]
fn brash_taunter_survives_and_hits_the_opponent_and_fights() {
    let mut g = table();
    let taunter = put(&mut g, 0, "Brash Taunter");
    let wurm = ready(&mut g, 1, "Colossal Dreadmaw");
    g.objects[taunter.0 as usize].since_turn = 0;
    activate(
        &mut g,
        taunter,
        0,
        &[obj(wurm)],
        &[Action::Target(Target::Player(1))],
    );
    assert_eq!(zone(&g, taunter), Zone::Battlefield, "indestructible");
    assert_eq!(g.players[1].life, 34, "the wurm's 6 damage goes to them");
}

#[test]
fn darien_makes_soldiers_for_damage_dealt_to_you() {
    let mut g = table();
    put(&mut g, 0, "Darien, King of Kjeldor");
    turn(&mut g, 4, 1);
    opponent_casts(
        &mut g,
        "Lightning Bolt",
        &[Target::Player(0)],
        None,
        &[Action::Yes],
    );
    assert_eq!(tokens(&g, 0, "Soldier").len(), 3);
}

#[test]
fn comeuppance_prevents_and_reflects_damage() {
    let mut g = table();
    let comeuppance = hand(&mut g, 0, "Comeuppance");
    turn(&mut g, 4, 1);
    opponent_casts(
        &mut g,
        "Lightning Bolt",
        &[Target::Player(0)],
        Some((comeuppance, &[])),
        &[],
    );
    assert_eq!(g.players[0].life, 40);
    assert_eq!(g.players[1].life, 37, "noncreature source: to its controller");
}

#[test]
fn gideons_sacrifice_redirects_damage_to_the_chosen_creature() {
    let mut g = table();
    let maw = ready(&mut g, 0, "Colossal Dreadmaw");
    let sac = hand(&mut g, 0, "Gideon's Sacrifice");
    turn(&mut g, 4, 1);
    opponent_casts(
        &mut g,
        "Lightning Bolt",
        &[Target::Player(0)],
        Some((sac, &[])),
        &[Action::Pick(maw)],
    );
    assert_eq!(g.players[0].life, 40);
    assert_eq!(g.obj(maw).damage, 3);
}

#[test]
fn prisoners_dilemma_deals_four_for_silence_and_eight_for_snitch() {
    let mut g = table();
    cast(&mut g, 0, "Prisoner's Dilemma", &[], &[Action::Yes]);
    assert_eq!(g.players[1].life, 36);
    untap_lands(&mut g, 0);
    cast(&mut g, 0, "Prisoner's Dilemma", &[], &[Action::No]);
    assert_eq!(g.players[1].life, 28);
}

#[test]
fn otherworldly_escort_returns_once_as_a_spirit_detective() {
    let mut g = table();
    let escort = ready(&mut g, 0, "Otherworldly Escort");
    turn(&mut g, 4, 1);
    opponent_casts(&mut g, "Lightning Bolt", &[obj(escort)], None, &[]);
    assert_eq!(zone(&g, escort), Zone::Battlefield, "back");
    assert!(g.has_subtype(escort, "Spirit") && g.has_subtype(escort, "Detective"));
    assert!(!g.has_subtype(escort, "Human"));
    assert_eq!(g.obj(escort).kind_counters, 4);
    opponent_casts(&mut g, "Lightning Bolt", &[obj(escort)], None, &[]);
    assert_eq!(zone(&g, escort), Zone::Graveyard, "a Spirit now: it stays dead");
}

#[test]
fn otherworldly_escort_destroys_a_creature_that_dealt_damage_to_you_this_turn() {
    let mut g = table();
    let escort = ready(&mut g, 0, "Otherworldly Escort");
    g.objects[escort.0 as usize].kind_counters = 4;
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    let other = ready(&mut g, 1, "Llanowar Elves");
    turn(&mut g, 4, 1);
    attack_with(&mut g, 1, &[theirs]);
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.pending == Pending::Priority(1)
    });
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(0));
    act(&mut g, Action::Activate(escort, 0));
    assert!(!g.legal_actions().contains(&Action::Target(obj(other))));
    act(&mut g, Action::Target(obj(theirs)));
    advance(&mut g, |g| g.items.is_empty());
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    assert_eq!(g.obj(escort).kind_counters, 3);
}

// ---- The rest ----

#[test]
fn ancient_stone_idol_costs_less_per_attacker_and_leaves_a_construct() {
    let mut g = table();
    let maws = [
        ready(&mut g, 1, "Colossal Dreadmaw"),
        ready(&mut g, 1, "Colossal Dreadmaw"),
    ];
    let idol = hand(&mut g, 0, "Ancient Stone Idol");
    turn(&mut g, 4, 1);
    attack_with(&mut g, 1, &maws);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    // 25 lands, 5 untapped kinds; with two attackers it costs {8}.
    act(&mut g, Action::Cast(idol));
    advance(&mut g, |g| g.items.is_empty());
    assert_eq!(zone(&g, idol), Zone::Battlefield, "flash");
    let spent = g
        .permanents(0)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count();
    assert_eq!(spent, 8);
    // When it dies, a 6/12 Construct.
    g.objects[idol.0 as usize].damage = 12;
    advance(&mut g, |g| {
        !tokens(g, 0, "Construct").is_empty() || g.step == Step::End
    });
    let c = tokens(&g, 0, "Construct");
    assert_eq!(c.len(), 1);
    assert_eq!(pt(&g, c[0]), (6, 12));
    assert!(g.types_of(c[0]).artifact && g.keywords(c[0]).has(Keywords::TRAMPLE));
}

#[test]
fn winds_of_rath_spares_only_enchanted_creatures() {
    let mut g = table();
    let bare = ready(&mut g, 0, "Grizzly Bears");
    let dressed = ready(&mut g, 1, "Grizzly Bears");
    enchant(&mut g, 1, "Vow of Duty", dressed);
    cast(&mut g, 0, "Winds of Rath", &[], &[]);
    assert_eq!(zone(&g, bare), Zone::Graveyard);
    assert_eq!(zone(&g, dressed), Zone::Battlefield);
}

#[test]
fn trouble_in_pairs_skips_their_extra_turn_and_draws_on_their_second_spell() {
    let mut g = table();
    put(&mut g, 0, "Trouble in Pairs");
    g.extra_turns.push(1);
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
    assert_eq!(g.active, 1, "the normal turn");
    advance(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
    assert_eq!(g.active, 0, "the extra turn was skipped");
    let before = g.players[0].hand.len();
    turn(&mut g, 6, 1);
    cast(&mut g, 1, "Lightning Bolt", &[Target::Player(0)], &[]);
    cast(&mut g, 1, "Lightning Bolt", &[Target::Player(0)], &[]);
    assert_eq!(g.players[0].hand.len(), before + 1);
}

#[test]
fn smugglers_share_draws_when_the_opponent_drew_twice() {
    let mut g = table();
    put(&mut g, 0, "Smuggler's Share");
    let before = g.players[0].hand.len();
    g.draws_this_turn[1] = 2;
    advance(&mut g, |g| g.step == Step::Cleanup || g.turn == 4);
    assert_eq!(g.players[0].hand.len(), before + 1);
}
