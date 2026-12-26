//! Cards push 5, lane meta4: the cards core lane meta4's pieces unlock (src/scripts/w5_meta4.rs).
//! Helpers copied from handoff/push4/test_helpers.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step, Target, Zone,
};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

fn supported(name: &str) {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with `k` of each basic land. Every priority stop is visible.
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
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

/// Player 0 with exactly these lands (no others), two seats unless `n`.
fn with_lands(n: usize, lands: &[&str]) -> Game {
    let mut g = game_with(n, 0);
    for l in lands {
        put(&mut g, 0, l);
    }
    g
}

/// A permanent for `p`, there since before this turn (no summoning sickness, didn't enter now).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.objects[x.0 as usize].counters
}

fn tapped(g: &Game, x: ObjId) -> bool {
    g.objects[x.0 as usize].tapped
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !tapped(g, x))
        .count()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

/// Resolves everything on the stack, answering targets and decisions with `f`.
fn run(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(
            g.pending,
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_)
        )
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

/// Answers the first target offered of `want` (else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

fn obj(x: ObjId) -> Target {
    Target::Object(x)
}

/// The objects offered as targets now.
fn object_targets(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Object(x)) => Some(x),
            _ => None,
        })
        .collect()
}

fn cast(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Casts `card` paying its object cost with `objs` (the first named, the rest picked), then
/// resolves with `f`.
fn cast_with(g: &mut Game, card: ObjId, objs: &[ObjId], f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastWith(card, objs[0]));
    for &x in &objs[1..] {
        act(g, Action::Pick(x));
    }
    run(g, f);
}

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Picks `want` whenever it's offered (else the first legal answer).
fn prefer(want: Action) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&want) {
            want
        } else {
            l[0]
        }
    }
}

fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn can_activate(g: &Game, id: ObjId, n: usize) -> bool {
    g.legal_actions().contains(&Action::Activate(id, n))
}

/// Passes until `done` (no attacks or blocks; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// Declares the attackers (at seat 1) and stops with priority in the declare attackers step.
fn attack(g: &mut Game, who: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, 1)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

// ---- converge ----

// ---- object costs ----

#[test]
fn deadly_precision_sacrifices_an_artifact_or_creature_or_pays_four() {
    let mut g = game_with(2, 2);
    let orni = put(&mut g, 0, "Ornithopter");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let foe = put(&mut g, 1, "Grizzly Bears");
    let dp = hand(&mut g, 0, "Deadly Precision");
    let land = g.permanents(0).find(|&x| g.types_of(x).land).unwrap();
    assert!(legal(&g, Action::Cast(dp)));
    assert!(legal(&g, Action::CastWith(dp, orni)) && legal(&g, Action::CastWith(dp, bears)));
    assert!(!legal(&g, Action::CastWith(dp, land)));
    let before = untapped_lands(&g, 0);
    cast_with(&mut g, dp, &[orni], pick(vec![obj(foe)]));
    assert_eq!(zone(&g, foe), Zone::Graveyard);
    assert_eq!(zone(&g, orni), Zone::Graveyard);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(before - untapped_lands(&g, 0), 1, "only {{B}}");
}

#[test]
fn stir_up_trouble_pays_four_when_nothing_is_sacrificed() {
    let mut g = game_with(2, 2);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let foe = put(&mut g, 1, "Grizzly Bears");
    let st = hand(&mut g, 0, "Stir Up Trouble");
    let before = untapped_lands(&g, 0);
    cast(&mut g, st, pick(vec![obj(foe)]));
    assert_eq!(zone(&g, foe), Zone::Graveyard);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(before - untapped_lands(&g, 0), 5, "{{B}} and {{4}}");
}

#[test]
fn lightning_axe_discards_a_card_or_pays_five() {
    let mut g = game_with(2, 2);
    let foe = put(&mut g, 1, "Grizzly Bears");
    let foe2 = put(&mut g, 1, "Grizzly Bears");
    let axe = hand(&mut g, 0, "Lightning Axe");
    let opt = hand(&mut g, 0, "Opt");
    let before = untapped_lands(&g, 0);
    cast_with(&mut g, axe, &[opt], pick(vec![obj(foe)]));
    assert_eq!(zone(&g, opt), Zone::Graveyard, "discarded");
    assert_eq!(zone(&g, foe), Zone::Graveyard);
    assert_eq!(before - untapped_lands(&g, 0), 1);
    let axe = hand(&mut g, 0, "Lightning Axe");
    let before = untapped_lands(&g, 0);
    cast(&mut g, axe, pick(vec![obj(foe2)]));
    assert_eq!(zone(&g, foe2), Zone::Graveyard);
    assert_eq!(before - untapped_lands(&g, 0), 6, "{{R}} and {{5}}");
}

#[test]
fn countersculpt_beholds_a_jace_or_pays_one_and_empowers_jace() {
    let mut g = game_with(2, 3);
    let jace = hand(&mut g, 0, "Jace Beleren");
    let div = hand(&mut g, 0, "Divination");
    let cs = hand(&mut g, 0, "Countersculpt");
    act(&mut g, Action::Cast(div));
    run_to_priority(&mut g);
    assert!(legal(&g, Action::CastWith(cs, jace)) && legal(&g, Action::Cast(cs)));
    let before = untapped_lands(&g, 0);
    act(&mut g, Action::CastWith(cs, jace));
    while matches!(g.pending, Pending::ChooseTarget(_)) {
        let a = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::Target(Target::Object(x)) if *x == div))
            .unwrap();
        act(&mut g, a);
    }
    run(&mut g, first);
    assert_eq!(before - untapped_lands(&g, 0), 2, "only {{U}}{{U}}");
    assert_eq!(zone(&g, div), Zone::Graveyard, "countered");
    assert_eq!(zone(&g, jace), Zone::Hand, "beheld, not moved");
    let tok = tokens(&g, 0, "Jace");
    assert_eq!(tok.len(), 1);
    assert_eq!(g.objects[tok[0].0 as usize].loyalty, 1);
}

/// Passes nothing: answers any target or decision of the top spell with the first choice, until
/// player 0 has priority again.
fn run_to_priority(g: &mut Game) {
    while !matches!(g.pending, Pending::Priority(0)) {
        let a = first(g);
        act(g, a);
    }
}

#[test]
fn lava_dart_flashback_sacrifices_a_mountain_four_seats() {
    let mut g = game_with(4, 1);
    let dart = graveyard(&mut g, 0, "Lava Dart");
    let mountain = g.permanents(0).find(|&x| g.has_subtype(x, "Mountain")).unwrap();
    assert!(!legal(&g, Action::CastFlashback(dart)));
    assert!(legal(&g, Action::CastWith(dart, mountain)));
    let before = life(&g);
    act(&mut g, Action::CastWith(dart, mountain));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        let a = Action::Target(Target::Player(2));
        if l.contains(&a) {
            a
        } else {
            l[0]
        }
    });
    let after = life(&g);
    assert_eq!(after[2], before[2] - 1);
    assert_eq!((after[0], after[1], after[3]), (before[0], before[1], before[3]));
    assert_eq!(zone(&g, mountain), Zone::Graveyard);
    assert_eq!(zone(&g, dart), Zone::Exile);
}

#[test]
fn twinned_vision_draws_one_from_hand_and_two_with_flashback_and_a_discard() {
    let mut g = game_with(2, 2);
    let tv = hand(&mut g, 0, "Twinned Vision");
    let n = hand_len(&g, 0);
    cast(&mut g, tv, first);
    assert_eq!(hand_len(&g, 0), n - 1 + 1);
    assert_eq!(zone(&g, tv), Zone::Graveyard);
    let opt = hand(&mut g, 0, "Opt");
    assert!(!legal(&g, Action::CastFlashback(tv)));
    let n = hand_len(&g, 0);
    let before = untapped_lands(&g, 0);
    cast_with(&mut g, tv, &[opt], first);
    assert_eq!(zone(&g, opt), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n - 1 + 2);
    assert_eq!(zone(&g, tv), Zone::Exile);
    assert_eq!(before - untapped_lands(&g, 0), 3);
}

#[test]
fn mine_collapse_sacrifices_a_mountain_only_on_your_turn() {
    let mut g = game_with(2, 1);
    let foe = put(&mut g, 1, "Grizzly Bears");
    let mc = hand(&mut g, 0, "Mine Collapse");
    let mountain = g.permanents(0).find(|&x| g.has_subtype(x, "Mountain")).unwrap();
    let before = untapped_lands(&g, 0);
    cast_with(&mut g, mc, &[mountain], pick(vec![obj(foe)]));
    assert_eq!(zone(&g, foe), Zone::Graveyard);
    assert_eq!(zone(&g, mountain), Zone::Graveyard);
    assert_eq!(
        before - 1,
        untapped_lands(&g, 0),
        "only the Mountain went; nothing tapped"
    );
    let mc = hand(&mut g, 0, "Mine Collapse");
    let mountain = put(&mut g, 0, "Mountain");
    advance(&mut g, |g| {
        g.active == 1 && matches!(g.pending, Pending::Priority(0))
    });
    assert!(!legal(&g, Action::CastWith(mc, mountain)));
}

#[test]
fn familiars_ruse_returns_a_creature_to_counter() {
    let mut g = game_with(2, 3);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let div = hand(&mut g, 0, "Divination");
    let fr = hand(&mut g, 0, "Familiar's Ruse");
    act(&mut g, Action::Cast(div));
    run_to_priority(&mut g);
    assert!(!legal(&g, Action::Cast(fr)), "the creature is required");
    assert!(legal(&g, Action::CastWith(fr, bears)));
    cast_with(&mut g, fr, &[bears], first);
    assert_eq!(zone(&g, bears), Zone::Hand);
    assert_eq!(zone(&g, div), Zone::Graveyard);
}

#[test]
fn analyze_the_pollen_collects_evidence_eight_for_a_creature() {
    let mut g = game_with(2, 3);
    let dread = graveyard(&mut g, 0, "Colossal Dreadmaw");
    let div = graveyard(&mut g, 0, "Divination");
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let atp = hand(&mut g, 0, "Analyze the Pollen");
    // Plain: a basic land only.
    let atp2 = hand(&mut g, 0, "Analyze the Pollen");
    cast(&mut g, atp2, prefer(Action::Pick(bears)));
    assert_eq!(zone(&g, bears), Zone::Library, "no creature without evidence");
    // Collect evidence: Dreadmaw (6) alone isn't enough, Divination (3) more is.
    act(&mut g, Action::CastWith(atp, dread));
    assert!(matches!(g.decision, Some(Decision::PayWithObjects { .. })));
    act(&mut g, Action::Pick(div));
    run(&mut g, prefer(Action::Pick(bears)));
    assert_eq!(zone(&g, bears), Zone::Hand);
    assert_eq!((zone(&g, dread), zone(&g, div)), (Zone::Exile, Zone::Exile));
}

#[test]
fn allosaurus_rider_exiles_two_green_cards_instead_of_its_cost() {
    let mut g = game_with(2, 1);
    let rider = hand(&mut g, 0, "Allosaurus Rider");
    let gg = hand(&mut g, 0, "Giant Growth");
    let elves = hand(&mut g, 0, "Llanowar Elves");
    let before = untapped_lands(&g, 0);
    cast_with(&mut g, rider, &[gg, elves], first);
    assert_eq!(zone(&g, rider), Zone::Battlefield);
    assert_eq!((zone(&g, gg), zone(&g, elves)), (Zone::Exile, Zone::Exile));
    assert_eq!(untapped_lands(&g, 0), before);
    let lands = g.permanents(0).filter(|&x| g.types_of(x).land).count() as i32;
    assert_eq!((g.power(rider), g.toughness(rider)), (1 + lands, 1 + lands));
}

// ---- March ----

#[test]
fn march_of_otherworldly_light_exiles_white_cards_for_two_less() {
    let mut g = game_with(2, 1);
    let foe = put(&mut g, 1, "Mind Stone");
    let m = hand(&mut g, 0, "March of Otherworldly Light");
    let lions = hand(&mut g, 0, "Savannah Lions");
    let before = untapped_lands(&g, 0);
    assert!(legal(&g, Action::CastX(m, 2)));
    act(&mut g, Action::CastX(m, 2));
    act(&mut g, Action::Pick(lions));
    run(&mut g, pick(vec![obj(foe)]));
    assert_eq!(zone(&g, foe), Zone::Exile);
    assert_eq!(zone(&g, lions), Zone::Exile);
    assert_eq!(before - untapped_lands(&g, 0), 1, "only {{W}}");
}

#[test]
fn march_of_wretched_sorrow_deals_x_and_gains_x() {
    let mut g = game_with(2, 1);
    let foe = put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "March of Wretched Sorrow");
    let duress = hand(&mut g, 0, "Duress");
    let before = life(&g)[0];
    act(&mut g, Action::CastX(m, 2));
    act(&mut g, Action::Pick(duress));
    run(&mut g, pick(vec![obj(foe)]));
    assert_eq!(zone(&g, foe), Zone::Graveyard);
    assert_eq!(zone(&g, duress), Zone::Exile);
    assert_eq!(life(&g)[0], before + 2);
}

// ---- Trinisphere ----

#[test]
fn trinisphere_makes_cheap_spells_cost_three_while_untapped() {
    let mut g = game_with(2, 2);
    let t = put(&mut g, 1, "Trinisphere");
    let opt = hand(&mut g, 0, "Opt");
    let before = untapped_lands(&g, 0);
    cast(&mut g, opt, first);
    assert_eq!(before - untapped_lands(&g, 0), 3);
    g.objects[t.0 as usize].tapped = true;
    let opt = hand(&mut g, 0, "Opt");
    let before = untapped_lands(&g, 0);
    cast(&mut g, opt, first);
    assert_eq!(before - untapped_lands(&g, 0), 1);
}

// ---- lane D counts ----

#[test]
fn ravenous_cosmozoan_costs_less_per_noncreature_nonland_card() {
    let mut g = game_with(2, 2);
    for n in ["Opt", "Divination", "Sol Ring", "Grizzly Bears", "Forest"] {
        graveyard(&mut g, 0, n);
    }
    let c = hand(&mut g, 0, "Ravenous Cosmozoan");
    let before = untapped_lands(&g, 0);
    cast(&mut g, c, first);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert_eq!(before - untapped_lands(&g, 0), 3, "{{5}}{{R}} less three");
}

#[test]
fn huskburster_swarm_counts_creature_cards_in_exile_and_graveyard() {
    let mut g = game_with(2, 2);
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Llanowar Elves");
    graveyard(&mut g, 0, "Opt");
    g.add_card(0, cid("Savannah Lions"), Zone::Exile);
    g.add_card(1, cid("Savannah Lions"), Zone::Exile); // not owned
    let c = hand(&mut g, 0, "Huskburster Swarm");
    let before = untapped_lands(&g, 0);
    cast(&mut g, c, first);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert_eq!(before - untapped_lands(&g, 0), 5, "{{7}}{{B}} less three");
}

#[test]
fn hollow_one_costs_two_less_per_card_cycled_or_discarded() {
    let mut g = game_with(2, 2);
    let axe = hand(&mut g, 0, "Lightning Axe");
    let opt = hand(&mut g, 0, "Opt");
    let foe = put(&mut g, 1, "Grizzly Bears");
    cast_with(&mut g, axe, &[opt], pick(vec![obj(foe)]));
    let h2 = hand(&mut g, 0, "Hollow One");
    let h = hand(&mut g, 0, "Hollow One");
    act(&mut g, Action::Activate(h2, 0)); // cycling {2}
    run(&mut g, first);
    assert_eq!(zone(&g, h2), Zone::Graveyard);
    let before = untapped_lands(&g, 0);
    cast(&mut g, h, first);
    assert_eq!(zone(&g, h), Zone::Battlefield);
    assert_eq!(before - untapped_lands(&g, 0), 1, "{{5}} less four");
}

#[test]
fn gran_gran_discounts_noncreature_spells_with_three_lessons() {
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Gran-Gran");
    let div = hand(&mut g, 0, "Divination");
    let before = untapped_lands(&g, 0);
    cast(&mut g, div, first);
    assert_eq!(before - untapped_lands(&g, 0), 3);
    for _ in 0..3 {
        graveyard(&mut g, 0, "Introduction to Annihilation");
    }
    let div = hand(&mut g, 0, "Divination");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let before = untapped_lands(&g, 0);
    cast(&mut g, div, first);
    assert_eq!(before - untapped_lands(&g, 0), 2);
    let before = untapped_lands(&g, 0);
    cast(&mut g, bears, first);
    assert_eq!(before - untapped_lands(&g, 0), 2, "creature spells pay full");
}

#[test]
fn gran_gran_loots_when_it_becomes_tapped() {
    let mut g = game_with(2, 1);
    let gg = put(&mut g, 0, "Gran-Gran");
    let n = hand_len(&g, 0);
    attack(&mut g, &[gg]);
    run(&mut g, first);
    assert_eq!(hand_len(&g, 0), n, "drew one, discarded one");
    assert_eq!(g.players[0].graveyard.len(), 1);
}

#[test]
fn every_lane_w5_meta4_card_is_supported() {
    for name in bolt_cards::scripts::W5_META4_SCRIPTED {
        supported(name);
    }
    // Parked (core-meta4):
    // Deadly Cover-Up: [needs:other] collect evidence 6 exists now (W5cM4Way::May); still no "search its owner's graveyard, hand, and library for any number of cards with that name and exile them"
    // The Sackville-Bagginses: [needs:keyword-trigger] "Whenever you sacrifice a token, target opponent loses 1 life" with the may-sacrifice-another-creature-or-artifact enters trigger untested here
    // Obsidian Charmaw: [needs:cost] {1} less per land opponents control that "could produce {C}" (no could-produce test on lands' mana abilities)
    // Nethergoyf: [needs:choice] escape's "exile any number of other cards with four or more card types among them" (escape exiles the engine's picks)
    // Detective's Phoenix: [needs:zone-cast] bestow from the graveyard (collect evidence 6 exists now)
    // Damping Sphere: [needs:other] "If a land is tapped for two or more mana, it produces {C} instead"
    // Spider-Sense: [needs:other] counter target "instant spell, sorcery spell, or triggered ability" (its web-slinging fits W5cM4Way::Alternative)
    // Salvage Titan: [needs:cost] "Exile three artifact cards from your graveyard: Return this card from your graveyard to your hand." (its alternative cost fits W5cM4Way::Alternative)
    // Hearth Elemental // Stoke Genius: [needs:other] the Adventure half (its {X} less fits W5cM4Count::InstantSorceryOrAdventureCardsInYourGraveyard)
    // Sunderflock: [needs:other] "When this creature enters, if you cast it, return all non-Elemental creatures" (its {X} less fits W5cM4Count::GreatestManaValueAmongYour)
    // Abhorrent Oculus: [needs:other] manifest dread at the beginning of each opponent's upkeep (its exile-six cost fits W5cM4Way::Additional)
    // Ob Nixilis, the Adversary: [needs:copy] casualty X copy with starting loyalty X, not legendary
    // Gathering Place: [needs:other] mana ability "Activate only if this land entered this turn or if you control a basic land"
    // Halo Forager: [needs:zone-cast] pay {X}, reflexive free cast of a graveyard instant or sorcery with mana value X
    // The End: [needs:other] search graveyard, hand and library for same-name cards
    // Emptiness: [needs:other] "if {W}{W} was spent" / "if {B}{B} was spent" from a mixed pool
    // Arachne, Psionic Weaver: [needs:choice] card type chosen after looking at an opponent's hand
    // Elektra, Daughter of the Hand: [needs:cost] sneak on a creature (enters tapped and attacking)
    // Plunge into Darkness: [needs:count] sacrifice any number, pay any amount of life; entwine
    // Archive Trap: [needs:cost] "If an opponent searched their library this turn" (no search-this-turn record)
    // Mount Doom: [needs:choice] sacrifice it and a legendary artifact; choose up to two creatures
    // Solitary Cell: [needs:cost] "Discard a legendary card" activation cost
    // Hawkeye, Master Marksman: [needs:cost] "pay {1} up to three times. When you do, choose up to that many"
    // Martyr of Sands: [needs:cost] "Reveal X white cards from your hand" activation cost
    // The Enigma Jewel // Locus of Enlightenment: [needs:cost] craft with four nonlands with activated abilities; mana only for abilities
    // The Legend of Kuruk // Avatar Kuruk: [needs:token=1/1 colorless Spirit with "This token can't block or be blocked by non-Spirit creatures."] and exhaust
    // Scarlet Spider, Ben Reilly: [needs:count] enters with counters equal to the web-slung creature's mana value
    // Clay-Fired Bricks // Cosmium Kiln: [needs:cost] craft with artifact
    // Aang's Iceberg: [needs:cost] waterbend as an activation cost
    // Aang, Swift Savior // Aang and La, Ocean's Fury: [needs:cost] waterbend activation cost; airbend a spell
    // Static Prison: [needs:cost] first-main-phase "sacrifice unless you pay {E}"
    // Leonardo, Cutting Edge: [needs:cost] sneak on a creature spell
    // Secluded Starforge: [needs:cost] "Tap X untapped artifacts you control" activation cost
    // Proft, Sinister Mastermind: [needs:cost] threshold "can't cast unless seven or more cards in your graveyard"
    // Inside Information: [needs:zone-cast] play exiled cards paying life equal to mana value
}

#[test]
fn only_lane_w5_meta4_cards_use_the_meta4_pieces() {
    let set = bolt_cards::set("CMD").unwrap();
    // Lane mod1 reuses the object costs (Silvergill Mentor, Salvage Titan).
    let mut ours: Vec<&str> = bolt_cards::scripts::W5_META4_SCRIPTED
        .iter()
        .copied()
        .chain(["Silvergill Mentor", "Salvage Titan", "Sunderflock"]) // Sunderflock: w5_stdm2
        .chain(["Hearth Elemental // Stoke Genius"]) // w5_stdm1
        .chain(["Soaring Stoneglider"]) // w5_cost1
        .chain([
            "Magmatic Insight",
            "Stomped by the Foot",
            "Silk, Web Weaver",
            "Spider-UK",
            "Spiders-Man, Heroic Horde",
            "Spider-Man India",
            "Spider-Man, Web-Slinger",
            "Spider-Man, Brooklyn Visionary",
            "Pumpkin Bombardment",
            "Vayne's Treachery",
        ]) // w5_cost2
        .collect();
    // Beam me up is meta4's flashback object cost (core lane zone1's cards).
    ours.extend(bolt_cards::scripts::W5_ZONE1_BEAM_ME_UP);
    for d in set.defs.iter() {
        let uses = std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            let text = format!(
                "{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
                f.spell,
                f.kicked_spell,
                f.modes,
                f.triggers,
                f.activated,
                f.statics,
                f.mana_ext.w3c_d,
                f.lp_pb.w5c_meta4
            );
            text.contains("W5cMeta4(")
                || text.contains("W5cM4")
                || text.contains("march_color: Some")
                || text.contains("trinisphere: true")
        });
        if uses {
            assert!(ours.contains(&d.name.as_str()), "{} uses a meta4 piece", d.name);
        }
    }
}
