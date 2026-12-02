//! Mac lane S, round 15: Galadriel (NL 470). One behavior test per card.
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Decision, Game, ManaSource, ObjId, Pending, Step, Target, Zone};
use common::{act, obj, play, resolve_all};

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

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count()
}

fn untap_all_lands(g: &mut Game, p: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    for l in lands {
        g.objects[l.0 as usize].tapped = false;
    }
}

fn tap_all_lands(g: &mut Game, p: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    for l in lands {
        g.objects[l.0 as usize].tapped = true;
    }
}

/// Activates ability `n` of `id` with these targets, then passes until the stack is empty.
fn activate(g: &mut Game, id: ObjId, n: usize, targets: &[Target], answers: &[Action]) {
    act(g, Action::Activate(id, n));
    for &t in targets {
        act(g, Action::Target(t));
    }
    resolve_all(g, answers);
}

fn decision(g: &Game) -> Decision {
    match (&g.pending, &g.decision) {
        (Pending::Decide(_), Some(d)) => d.clone(),
        _ => panic!("no decision pending: {:?}", g.pending),
    }
}

fn pool(g: &Game, p: usize) -> Vec<ManaSource> {
    g.players[p].pool.clone()
}

fn one_color(c: usize) -> ManaSource {
    ManaSource::of(&[bolt_core::Color::ALL[c]])
}

/// Cards on top of `p`'s library, the first named on top.
fn on_top(g: &mut Game, p: usize, names: &[&str]) -> Vec<ObjId> {
    let ids: Vec<ObjId> = names
        .iter()
        .rev()
        .map(|n| g.add_card(p, cid(n), Zone::Library))
        .collect();
    ids.into_iter().rev().collect()
}

fn pass_to_decision(g: &mut Game) {
    while !matches!(g.pending, Pending::Decide(_)) {
        act(g, Action::PassPriority);
    }
}

fn count_named(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).count()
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

/// Player 0 attacks with `attackers` this turn.
fn attack_with(g: &mut Game, attackers: &[ObjId]) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

#[test]
fn arwen_gives_each_other_creature_counters_equal_to_her_toughness() {
    let mut g = table();
    let arwen = put(&mut g, 0, "Arwen, Weaver of Hope");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    play(&mut g, bears, false, &[], &[]);
    assert_eq!(g.obj(bears).counters, 1, "Arwen is a 2/1");
    g.objects[arwen.0 as usize].counters = 2; // now 4/3
    let lions = hand(&mut g, 0, "Savannah Lions");
    play(&mut g, lions, false, &[], &[]);
    assert_eq!(g.obj(lions).counters, 3);
    let theirs = g.add_card(1, cid("Grizzly Bears"), Zone::Battlefield);
    assert_eq!(g.obj(theirs).counters, 0, "only yours");
}

#[test]
fn aura_mutation_destroys_an_enchantment_and_makes_saprolings_per_its_mana_value() {
    let mut g = table();
    let ench = put(&mut g, 1, "Phyrexian Arena"); // mana value 3
    let bears = put(&mut g, 1, "Grizzly Bears");
    let am = hand(&mut g, 0, "Aura Mutation");
    act(&mut g, Action::Cast(am));
    assert!(
        !g.legal_actions().contains(&Action::Target(obj(bears))),
        "an enchantment"
    );
    act(&mut g, Action::Target(obj(ench)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(ench).zone, Zone::Graveyard);
    assert_eq!(count_named(&g, 0, "Saproling"), 3);
}

#[test]
fn brigid_makes_a_kithkin_transforms_for_g_and_taps_for_x_of_either_color() {
    let mut g = table();
    let brigid = hand(&mut g, 0, "Brigid, Clachan's Heart // Brigid, Doun's Mind");
    play(&mut g, brigid, false, &[], &[]);
    assert_eq!(count_named(&g, 0, "Kithkin"), 1);
    put(&mut g, 0, "Grizzly Bears");
    // Next turn's first main phase: pay {G} to transform.
    g.start_turn(5, 0);
    pass_to_decision(&mut g);
    assert_eq!(g.legal_actions(), vec![Action::Yes, Action::No]);
    act(&mut g, Action::Yes);
    resolve_all(&mut g, &[]);
    assert!(g.obj(brigid).transformed, "Brigid, Doun's Mind");
    assert_eq!(
        count_named(&g, 0, "Kithkin"),
        1,
        "only entering or becoming the front face"
    );
    // Two other creatures: X = 2 of either color.
    g.players[0].pool.clear();
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Activate(brigid, 0)) && legal.contains(&Action::Activate(brigid, 1)));
    act(&mut g, Action::Activate(brigid, 1));
    assert_eq!(pool(&g, 0), vec![one_color(0); 2], "X white");
}

#[test]
fn damning_verdict_destroys_only_creatures_without_counters() {
    let mut g = table();
    let plain = put(&mut g, 0, "Grizzly Bears");
    let countered = put(&mut g, 1, "Grizzly Bears");
    g.objects[countered.0 as usize].counters = 1;
    let stunned = put(&mut g, 1, "Savannah Lions");
    g.objects[stunned.0 as usize].stun = 1;
    let dv = hand(&mut g, 0, "Damning Verdict");
    play(&mut g, dv, false, &[], &[]);
    assert_eq!(g.obj(plain).zone, Zone::Graveyard);
    assert_eq!(g.obj(countered).zone, Zone::Battlefield);
    assert_eq!(g.obj(stunned).zone, Zone::Battlefield, "any kind of counter");
}

#[test]
fn danny_pink_mentors_a_lesser_attacker_and_draws_on_first_counters() {
    let mut g = table();
    let danny = ready(&mut g, 0, "Danny Pink");
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let big = ready(&mut g, 0, "Colossal Dreadmaw");
    let hand0 = g.players[0].hand.len();
    attack_with(&mut g, &[danny, bears, big]);
    // Mentor's target: an attacking creature with power less than 4.
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Target(obj(bears))));
    assert!(!legal.contains(&Action::Target(obj(big))) && !legal.contains(&Action::Target(obj(danny))));
    act(&mut g, Action::Target(obj(bears)));
    advance(&mut g, |g| {
        g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
    assert_eq!(g.obj(bears).counters, 1);
    assert_eq!(
        g.players[0].hand.len(),
        hand0 + 1,
        "the Bears' first counters this turn"
    );
}

#[test]
fn elven_chorus_casts_creatures_from_the_top_and_makes_creatures_tap_for_any_color() {
    let mut g = table();
    let top = on_top(&mut g, 0, &["Grizzly Bears"]);
    assert!(!g.legal_actions().contains(&Action::Cast(top[0])));
    put(&mut g, 0, "Elven Chorus");
    assert!(
        g.legal_actions().contains(&Action::Cast(top[0])),
        "a creature spell from the top"
    );
    // No lands untapped: two creatures tap for {1}{G}.
    ready(&mut g, 0, "Savannah Lions");
    ready(&mut g, 0, "Savannah Lions");
    tap_all_lands(&mut g, 0);
    assert!(
        g.legal_actions().contains(&Action::Cast(top[0])),
        "paid by creatures"
    );
    act(&mut g, Action::Cast(top[0]));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(top[0]).zone, Zone::Battlefield);
}

#[test]
fn gala_greeters_offers_each_mode_once_each_turn() {
    let mut g = table();
    let gg = put(&mut g, 0, "Gala Greeters");
    let life = g.players[0].life;
    let b1 = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(b1));
    pass_to_decision(&mut g);
    assert_eq!(
        g.legal_actions(),
        vec![Action::Mode(0), Action::Mode(1), Action::Mode(2)]
    );
    act(&mut g, Action::Mode(1));
    resolve_all(&mut g, &[]);
    let t = g
        .permanents(0)
        .find(|&x| g.def_of(x).name == "Treasure")
        .expect("Treasure");
    assert!(g.obj(t).tapped);
    let b2 = hand(&mut g, 0, "Savannah Lions");
    act(&mut g, Action::Cast(b2));
    pass_to_decision(&mut g);
    assert_eq!(
        g.legal_actions(),
        vec![Action::Mode(0), Action::Mode(2)],
        "not chosen this turn"
    );
    act(&mut g, Action::Mode(2));
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].life, life + 2);
    assert_eq!(g.obj(gg).counters, 0);
}

#[test]
fn galadhrim_ambush_makes_elf_warriors_per_attacker_and_stops_non_elf_damage() {
    let mut g = table();
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let lions = ready(&mut g, 0, "Savannah Lions");
    let ga = hand(&mut g, 0, "Galadhrim Ambush");
    attack_with(&mut g, &[bears, lions]);
    let life = g.players[1].life;
    act(&mut g, Action::Cast(ga));
    while !g.items.is_empty() {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(count_named(&g, 0, "Elf Warrior"), 2);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(
        g.players[1].life, life,
        "non-Elf creatures' combat damage is prevented"
    );
}

#[test]
fn galadriel_offers_mana_counters_or_scry_draw_once_each_turn() {
    let mut g = table();
    let gal = put(&mut g, 0, "Galadriel, Light of Valinor");
    let b1 = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(b1));
    pass_to_decision(&mut g);
    act(&mut g, Action::Mode(1));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(gal).counters, 1);
    assert_eq!(g.obj(b1).counters, 1);
    let n = g.players[0].hand.len();
    let b2 = hand(&mut g, 0, "Savannah Lions");
    act(&mut g, Action::Cast(b2));
    pass_to_decision(&mut g);
    assert!(!g.legal_actions().contains(&Action::Mode(1)));
    act(&mut g, Action::Mode(2));
    while matches!(g.pending, Pending::Decide(_)) || !g.items.is_empty() {
        let a = match g.pending {
            Pending::Decide(_) => g.legal_actions()[0], // the scry's answers
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    assert_eq!(g.players[0].hand.len(), n + 1, "drew one");
    let b3 = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(b3));
    pass_to_decision(&mut g);
    assert_eq!(g.legal_actions(), vec![Action::Mode(0)]);
    act(&mut g, Action::Mode(0));
    resolve_all(&mut g, &[]);
    assert_eq!(pool(&g, 0), vec![one_color(4); 3]);
}

#[test]
fn irenicuss_vile_duplication_copies_your_creature_nonlegendary_with_flying() {
    let mut g = table();
    let gal = put(&mut g, 0, "Danny Pink"); // legendary
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let ivd = hand(&mut g, 0, "Irenicus's Vile Duplication");
    act(&mut g, Action::Cast(ivd));
    assert!(!g.legal_actions().contains(&Action::Target(obj(theirs))));
    act(&mut g, Action::Target(obj(gal)));
    resolve_all(&mut g, &[]);
    let copy = g
        .permanents(0)
        .find(|&x| x != gal && g.def_of(x).name == "Danny Pink")
        .expect("the copy");
    assert_eq!(
        g.obj(gal).zone,
        Zone::Battlefield,
        "not legendary: no legend rule"
    );
    assert!(g.keywords(copy).has(bolt_core::Keywords::FLYING));
    g.start_turn(5, 0);
    assert!(g.keywords(copy).has(bolt_core::Keywords::FLYING), "for good");
}

#[test]
fn moonshaker_cavalry_gives_flying_and_plus_x_by_creature_count() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let mc = hand(&mut g, 0, "Moonshaker Cavalry");
    play(&mut g, mc, false, &[], &[]);
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 4), "two creatures");
    assert!(g.keywords(bears).has(bolt_core::Keywords::FLYING));
    assert_eq!(g.power(theirs), 2);
}

#[test]
fn ozolith_adds_one_more_counter_puts_counters_and_cycles() {
    let mut g = table();
    let oz = ready(&mut g, 0, "Ozolith, the Shattered Spire");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(oz, 0));
    assert!(!g.legal_actions().contains(&Action::Target(obj(theirs))));
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bears).counters, 2, "one plus one");
    let oz2 = hand(&mut g, 0, "Ozolith, the Shattered Spire");
    let n = g.players[0].hand.len();
    act(&mut g, Action::Activate(oz2, 1));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(oz2).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), n);
}

#[test]
fn secure_the_wastes_makes_x_warriors() {
    let mut g = table();
    let st = hand(&mut g, 0, "Secure the Wastes");
    act(&mut g, Action::CastX(st, 3));
    resolve_all(&mut g, &[]);
    assert_eq!(count_named(&g, 0, "Warrior"), 3);
}

#[test]
fn wave_goodbye_bounces_creatures_without_plus_counters() {
    let mut g = table();
    let plain = put(&mut g, 0, "Grizzly Bears");
    let kept = put(&mut g, 1, "Grizzly Bears");
    g.objects[kept.0 as usize].counters = 1;
    let theirs = put(&mut g, 1, "Savannah Lions");
    let wg = hand(&mut g, 0, "Wave Goodbye");
    play(&mut g, wg, false, &[], &[]);
    assert_eq!(g.obj(plain).zone, Zone::Hand);
    assert_eq!(g.obj(theirs).zone, Zone::Hand);
    assert_eq!(g.obj(kept).zone, Zone::Battlefield);
}

#[test]
fn wolverine_riders_makes_elf_warriors_each_upkeep_and_gains_per_elf_toughness() {
    let mut g = table();
    put(&mut g, 0, "Wolverine Riders");
    g.start_turn(4, 1);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(count_named(&g, 0, "Elf Warrior"), 1, "the opponent's upkeep too");
    let life = g.players[0].life;
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(count_named(&g, 0, "Elf Warrior"), 2);
    assert_eq!(g.players[0].life, life + 1, "the Elf Warrior token's toughness");
    let life = g.players[0].life;
    let bears = hand(&mut g, 0, "Grizzly Bears");
    play(&mut g, bears, false, &[], &[]);
    assert_eq!(g.players[0].life, life, "not an Elf");
}
