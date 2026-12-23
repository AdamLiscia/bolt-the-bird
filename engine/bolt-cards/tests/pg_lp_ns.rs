//! Mac lane NS: engine-wide mechanisms for parked cards (Selfless Squire, Feather, miracle). Tests per
//! card and mechanism (engine pieces in game/lp_ns.rs).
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
fn every_lane_lp_ns_card_is_supported() {
    let s = set("CMD").unwrap();
    let missing: Vec<&str> = bolt_cards::scripts::PG_LP_NS_SCRIPTED
        .iter()
        .copied()
        .filter(|&n| !s.supported[cid(n)])
        .collect();
    assert!(missing.is_empty(), "unsupported: {missing:?}");
}

// ---- Damage to a player prevented (Selfless Squire) ----

/// Turn 4, player 1 attacks with `attacker`; player 0 sacrifices `frog` (Spore Frog: prevent all
/// combat damage this turn) and, if given, blocks with `blocker`. Ends in player 1's second main.
fn fogged_attack(g: &mut Game, attacker: ObjId, frog: ObjId, blocker: Option<ObjId>) {
    turn(g, 4, 1);
    attack_with(g, 1, &[attacker]);
    advance(g, |g| g.pending == Pending::Priority(0));
    act(g, Action::Activate(frog, 0));
    advance(g, |g| g.items.is_empty() && g.pending == Pending::Priority(1));
    // No declare blockers decision when player 0 has no creature to block with.
    advance(g, |g| {
        g.pending == Pending::DeclareBlockers(0) || g.step == Step::CombatDamage
    });
    if g.pending == Pending::DeclareBlockers(0) {
        if let Some(b) = blocker {
            act(g, Action::Block { blocker: b, attacker });
        }
        act(g, Action::FinishBlocks);
    }
    advance(g, |g| g.step == Step::Main2);
}

#[test]
fn selfless_squire_grows_by_combat_damage_a_fog_prevents() {
    let mut g = table();
    let squire = ready(&mut g, 0, "Selfless Squire");
    let frog = ready(&mut g, 0, "Spore Frog");
    let theirs = ready(&mut g, 1, "Colossal Dreadmaw");
    fogged_attack(&mut g, theirs, frog, None);
    assert_eq!(g.players[0].life, 40, "prevented");
    assert_eq!(g.obj(squire).counters, 6, "that many +1/+1 counters");
    assert_eq!(pt(&g, squire), (7, 7));
}

#[test]
fn selfless_squire_counts_only_the_prevented_part() {
    let mut g = table();
    let squire = ready(&mut g, 0, "Selfless Squire");
    put(&mut g, 0, "Gisela, Blade of Goldnight");
    turn(&mut g, 4, 1);
    opponent_casts(&mut g, "Lightning Bolt", &[Target::Player(0)], None, &[]);
    // 3 damage: half, rounded up, is prevented (2); 1 is dealt.
    assert_eq!(g.players[0].life, 39);
    assert_eq!(g.obj(squire).counters, 2);
}

#[test]
fn selfless_squire_ignores_prevented_damage_to_your_creatures() {
    let mut g = table();
    let squire = ready(&mut g, 0, "Selfless Squire");
    let frog = ready(&mut g, 0, "Spore Frog");
    let wall = ready(&mut g, 0, "Grizzly Bears");
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    fogged_attack(&mut g, theirs, frog, Some(wall));
    assert_eq!(g.obj(wall).zone, Zone::Battlefield);
    assert_eq!(g.obj(wall).damage, 0, "prevented");
    assert_eq!(g.obj(squire).counters, 0, "damage to a creature doesn't count");
}

#[test]
fn selfless_squire_enters_and_prevents_all_damage_to_you_this_turn() {
    let mut g = table();
    let theirs = ready(&mut g, 1, "Colossal Dreadmaw");
    let squire = hand(&mut g, 0, "Selfless Squire");
    turn(&mut g, 4, 1);
    attack_with(&mut g, 1, &[theirs]);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    act(&mut g, Action::Cast(squire)); // flash
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[0].life, 40);
    assert_eq!(g.obj(squire).counters, 6);
    // Noncombat damage this turn is prevented too.
    advance(&mut g, |g| g.pending == Pending::Priority(1));
    opponent_casts(&mut g, "Lightning Bolt", &[Target::Player(0)], None, &[]);
    assert_eq!(g.players[0].life, 40);
    assert_eq!(g.obj(squire).counters, 9);
}

#[test]
fn nothing_triggers_without_a_squire_on_your_side() {
    let mut g = table();
    // The attacker's Squire: the prevented damage would have been dealt to player 0, not to its
    // controller.
    let theirs_squire = ready(&mut g, 1, "Selfless Squire");
    let frog = ready(&mut g, 0, "Spore Frog");
    let theirs = ready(&mut g, 1, "Colossal Dreadmaw");
    fogged_attack(&mut g, theirs, frog, None);
    assert_eq!(g.players[0].life, 40);
    assert_eq!(g.obj(theirs_squire).counters, 0);
    assert!(g.items.is_empty() && g.triggered.is_empty());
}

// ---- Feather, Radiant Arbiter ----

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count()
}

/// Feather and a Grizzly Bears for player 0, a Grizzly Bears for player 1; player 0 casts Giant
/// Growth on Feather, and the trigger is waiting for `Decision::LpNsFeatherCopies`.
fn feather_growth() -> (Game, ObjId, ObjId, ObjId) {
    let mut g = table();
    let feather = ready(&mut g, 0, "Feather, Radiant Arbiter");
    let mine = ready(&mut g, 0, "Grizzly Bears");
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    let growth = hand(&mut g, 0, "Giant Growth");
    act(&mut g, Action::Cast(growth));
    act(&mut g, Action::Target(Target::Object(feather)));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    (g, feather, mine, theirs)
}

#[test]
fn feather_offers_each_other_creature_the_spell_could_target() {
    let (g, feather, mine, theirs) = feather_growth();
    assert_eq!(
        decision(&g),
        Decision::LpNsFeatherCopies {
            feather,
            chosen: vec![]
        }
    );
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Pick(mine)) && legal.contains(&Action::Pick(theirs)));
    assert!(!legal.contains(&Action::Pick(feather)), "other creatures");
    assert!(!legal.contains(&Action::Yes), "nothing chosen yet");
    assert!(legal.contains(&Action::No));
}

#[test]
fn feather_copies_nothing_when_you_choose_no_creatures() {
    let (mut g, feather, mine, theirs) = feather_growth();
    resolve_all(&mut g, &[Action::No]);
    assert_eq!(pt(&g, feather), (7, 6));
    assert_eq!(pt(&g, mine), (2, 2));
    assert_eq!(pt(&g, theirs), (2, 2));
    assert_eq!(tapped_lands(&g, 0), 1, "only Giant Growth was paid for");
}

#[test]
fn feather_copies_once_for_one_creature_and_charges_two() {
    let (mut g, feather, mine, theirs) = feather_growth();
    resolve_all(&mut g, &[Action::Pick(mine), Action::Yes]);
    assert_eq!(pt(&g, feather), (7, 6), "the original still targets Feather");
    assert_eq!(pt(&g, mine), (5, 5), "the copy targets that creature");
    assert_eq!(pt(&g, theirs), (2, 2));
    assert_eq!(tapped_lands(&g, 0), 3);
}

#[test]
fn feather_copies_once_for_each_creature_chosen_paying_for_each() {
    let (mut g, feather, mine, theirs) = feather_growth();
    resolve_all(&mut g, &[Action::Pick(mine), Action::Pick(theirs), Action::Yes]);
    assert_eq!(pt(&g, feather), (7, 6));
    assert_eq!(pt(&g, mine), (5, 5));
    assert_eq!(pt(&g, theirs), (5, 5), "any creature the spell could target");
    assert_eq!(tapped_lands(&g, 0), 5);
}

#[test]
fn feather_offers_only_as_many_creatures_as_you_can_pay_for() {
    let mut g = table();
    let feather = ready(&mut g, 0, "Feather, Radiant Arbiter");
    let mine = ready(&mut g, 0, "Grizzly Bears");
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    // Three untapped lands: Giant Growth, then one {2}.
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    let keep = [lands[0], lands[5], lands[10]]; // a Plains, an Island and a Swamp
    for &l in &lands {
        if !keep.contains(&l) {
            g.objects[l.0 as usize].tapped = true;
        }
    }
    let forest = put(&mut g, 0, "Forest");
    let growth = hand(&mut g, 0, "Giant Growth");
    act(&mut g, Action::Cast(growth));
    act(&mut g, Action::Target(Target::Object(feather)));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert!(g.obj(forest).tapped);
    act(&mut g, Action::Pick(mine));
    let legal = g.legal_actions();
    assert!(
        !legal.contains(&Action::Pick(theirs)),
        "no mana for a second {{2}}"
    );
    assert_eq!(legal, vec![Action::Yes, Action::No]);
    resolve_all(&mut g, &[Action::Yes]);
    assert_eq!(pt(&g, mine), (5, 5));
}

#[test]
fn feather_ignores_spells_that_target_another_creature() {
    let mut g = table();
    let feather = ready(&mut g, 0, "Feather, Radiant Arbiter");
    let mine = ready(&mut g, 0, "Grizzly Bears");
    cast(&mut g, 0, "Giant Growth", &[Target::Object(mine)], &[]);
    assert_eq!(pt(&g, mine), (5, 5));
    assert_eq!(pt(&g, feather), (4, 3));
}

#[test]
fn feather_copies_an_aura_into_a_token_attached_to_the_chosen_creature() {
    let mut g = table();
    let feather = ready(&mut g, 0, "Feather, Radiant Arbiter");
    let mine = ready(&mut g, 0, "Grizzly Bears");
    cast(
        &mut g,
        0,
        "Stoneskin",
        &[Target::Object(feather)],
        &[Action::Pick(mine), Action::Yes],
    );
    assert_eq!(pt(&g, feather), (4, 13));
    assert_eq!(
        pt(&g, mine),
        (2, 12),
        "the copy became a token Aura on that creature"
    );
    assert!(g
        .permanents(0)
        .any(|x| g.def_of(x).name == "Stoneskin" && g.obj(x).copy_token));
}

// ---- Miracle (Entreat the Angels) ----

/// `name` on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Library);
    assert_eq!(g.players[p].library.last(), Some(&c));
    c
}

/// Passes (as `advance` does) until a decision is pending or `done`.
fn until_decision(g: &mut Game, done: impl Fn(&Game) -> bool) {
    advance(g, |g| {
        matches!(g.pending, Pending::Decide(_) | Pending::FreeCast(_)) || done(g)
    });
}

/// Reveal answered; the trigger resolves into the cast window, where the card is cast for its
/// miracle cost with X = `x`, and everything resolves.
fn miracle_cast(g: &mut Game, entreat: ObjId, x: u8) {
    until_decision(g, |_| false);
    assert!(matches!(g.pending, Pending::FreeCast(0)), "{:?}", g.pending);
    assert_eq!(
        g.legal_actions(),
        vec![Action::PassPriority, Action::CastAlternative(entreat)],
        "only the miracle cast"
    );
    act(g, Action::CastAlternative(entreat));
    assert!(matches!(decision(g), Decision::ChooseCastX { card, .. } if card == entreat));
    act(g, Action::Amount(x));
    assert_eq!(g.obj(entreat).zone, Zone::Stack);
    advance(g, |g| g.items.is_empty());
}

#[test]
fn entreat_the_angels_miracle_on_the_first_draw_of_your_turn() {
    let mut g = table();
    let entreat = on_top(&mut g, 0, "Entreat the Angels");
    g.start_turn(5, 0);
    until_decision(&mut g, |_| false);
    assert_eq!(decision(&g), Decision::LpNsMiracleReveal { card: entreat });
    assert_eq!(g.step, Step::Draw);
    act(&mut g, Action::Yes);
    let life0 = g.players[0].life;
    miracle_cast(&mut g, entreat, 3);
    assert_eq!(g.players[0].life, life0, "miracle costs no life");
    assert_eq!(tokens(&g, 0, "Angel").len(), 3, "X 4/4 Angels");
    let angel = tokens(&g, 0, "Angel")[0];
    assert_eq!(pt(&g, angel), (4, 4));
    assert!(g.keywords(angel).has(Keywords::FLYING));
    assert_eq!(tapped_lands(&g, 0), 5, "{{3}}{{W}}{{W}}: X once, not twice");
    assert_eq!(g.obj(entreat).zone, Zone::Graveyard);
}

#[test]
fn entreat_the_angels_miracle_on_the_first_draw_of_an_opponents_turn() {
    let mut g = table();
    let mists = hand(&mut g, 0, "Think Twice");
    turn(&mut g, 4, 1);
    let entreat = on_top(&mut g, 0, "Entreat the Angels");
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(0));
    act(&mut g, Action::Cast(mists));
    until_decision(&mut g, |_| false);
    assert_eq!(decision(&g), Decision::LpNsMiracleReveal { card: entreat });
    act(&mut g, Action::Yes);
    miracle_cast(&mut g, entreat, 2);
    assert_eq!(tokens(&g, 0, "Angel").len(), 2, "a sorcery, cast on their turn");
}

#[test]
fn entreat_the_angels_is_no_miracle_on_the_second_draw() {
    let mut g = table();
    let mists = hand(&mut g, 0, "Think Twice");
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Main1); // the draw step's draw: a Plains
    let entreat = on_top(&mut g, 0, "Entreat the Angels");
    act(&mut g, Action::Cast(mists));
    advance(&mut g, |g| g.items.is_empty());
    assert!(g.decision.is_none());
    assert_eq!(g.obj(entreat).zone, Zone::Hand);
    assert!(tokens(&g, 0, "Angel").is_empty());
}

#[test]
fn entreat_the_angels_stays_in_hand_if_not_revealed() {
    let mut g = table();
    let entreat = on_top(&mut g, 0, "Entreat the Angels");
    g.start_turn(5, 0);
    until_decision(&mut g, |_| false);
    assert_eq!(decision(&g), Decision::LpNsMiracleReveal { card: entreat });
    act(&mut g, Action::No);
    assert!(g.triggered.is_empty() && g.items.is_empty(), "no trigger");
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(g.obj(entreat).zone, Zone::Hand);
    assert!(tokens(&g, 0, "Angel").is_empty());
}

#[test]
fn entreat_the_angels_revealed_but_not_cast_stays_in_hand() {
    let mut g = table();
    let entreat = on_top(&mut g, 0, "Entreat the Angels");
    g.start_turn(5, 0);
    until_decision(&mut g, |_| false);
    act(&mut g, Action::Yes);
    until_decision(&mut g, |_| false);
    assert!(matches!(g.pending, Pending::FreeCast(0)));
    act(&mut g, Action::PassPriority); // declines the miracle cast
    assert_eq!(g.obj(entreat).zone, Zone::Hand);
    // Later, its normal cost only: {X}{X}{W}{W}{W}, X = 1.
    advance(&mut g, |g| g.step == Step::Main1);
    assert!(!g.legal_actions().contains(&Action::CastAlternative(entreat)));
    assert!(tokens(&g, 0, "Angel").is_empty());
}
