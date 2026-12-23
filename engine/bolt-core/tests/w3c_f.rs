//! Cards push 3, core lane F: keyword triggers (game/w3c_f.rs), on small made-up cards.

mod common;

use std::sync::Arc;

use bolt_core::{
    Ability, Action, CardDef, Color, Effect, Filter, Game, Keywords, ManaCost, ObjId, Pending, Step, Target,
    Trigger, W3cFEffect, When, Zone,
};
use common::act;

const PLAINS: usize = 0;
const FILLER: usize = 1;
const SQUADDIE: usize = 2;
const COPIER: usize = 3;

fn w(e: W3cFEffect) -> Effect {
    Effect::LaneW3cF(e)
}

fn on(d: &mut CardDef, when: When, targets: Vec<Filter>, effects: Vec<Effect>) {
    d.triggers.push(Trigger {
        when,
        ability: Ability::new(targets, effects),
    });
}

fn defs() -> Arc<Vec<CardDef>> {
    let k = Keywords::NONE;
    let mut squaddie = CardDef::creature("Squaddie", "{W}", 1, 1, k);
    squaddie.mana_ext.multikicker = ManaCost::parse("{2}");
    squaddie.mana_ext.w3c_f.squad = true;
    on(
        &mut squaddie,
        When::W3cFSquadEnters,
        vec![],
        vec![w(W3cFEffect::SquadCopies)],
    );
    let spell = Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        spells: true,
        ..Filter::ANY
    };
    let copier = CardDef::spell(
        "Copier",
        "{W}",
        true,
        Ability::new(vec![spell], vec![Effect::CopyTargetSpell(0)]),
    );
    Arc::new(vec![
        CardDef::basic_land("Plains", Color::White),
        CardDef::creature("Filler", "{9}{W}", 5, 5, k),
        squaddie,
        copier,
    ])
}

/// `n` seats at player 0's first main phase on turn 3, `lands` Plains each.
fn game(n: usize, lands: usize) -> Game {
    let mut g = Game::empty(defs(), 1, 0);
    g.n_players = n as u8;
    g.multi_combat = n > 2;
    g.auto_pass = false;
    for p in 0..n {
        for _ in 0..10 {
            g.add_card(p, FILLER, Zone::Library);
        }
        for _ in 0..lands {
            put(&mut g, p, PLAINS);
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn put(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn count(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).count()
}

/// Resolves everything, answering choices with `f`.
fn run(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 300, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

// ---- Squad (CR 702.157) ----

#[test]
fn squad_makes_one_copy_per_payment() {
    let mut g = game(2, 5);
    let c = g.add_card(0, SQUADDIE, Zone::Hand);
    let l = g.legal_actions();
    assert!(l.contains(&Action::CastX(c, 2)) && !l.contains(&Action::CastX(c, 3)));
    act(&mut g, Action::CastX(c, 2));
    run(&mut g, first);
    assert_eq!(count(&g, 0, "Squaddie"), 3);
    // The copies had nothing paid: they bring none of their own (CR 702.157a).
    assert_eq!(g.permanents(0).filter(|&x| g.is_token(x)).count(), 2);
}

#[test]
fn a_copied_squad_spell_keeps_its_payments() {
    // CR 707.10: a copy of a spell copies the costs paid for it.
    let mut g = game(2, 6);
    let c = g.add_card(0, SQUADDIE, Zone::Hand);
    let copy = g.add_card(0, COPIER, Zone::Hand);
    act(&mut g, Action::CastX(c, 2));
    act(&mut g, Action::Cast(copy));
    run(&mut g, |g| {
        let t = Action::Target(Target::Object(c));
        if g.legal_actions().contains(&t) {
            t
        } else {
            first(g)
        }
    });
    assert_eq!(count(&g, 0, "Squaddie"), 6);
}

#[test]
fn squad_can_be_paid_for_a_spell_cast_free() {
    // CR 118.9d: additional costs are still paid when the mana cost isn't.
    let mut g = game(2, 4);
    let c = g.add_card(0, SQUADDIE, Zone::Hand);
    g.objects[c.0 as usize].cast_free = true;
    let l = g.legal_actions();
    assert!(l.contains(&Action::CastX(c, 2)) && !l.contains(&Action::CastX(c, 3)));
    act(&mut g, Action::CastX(c, 2));
    run(&mut g, first);
    assert_eq!(count(&g, 0, "Squaddie"), 3);
}

// ---- Made-up cards for the other keywords ----

/// The first of `extra`'s cards in `game_of`.
const X: usize = 4;

/// As `game`, with these cards too (`X`, `X + 1`, ...).
fn game_of(n: usize, lands: usize, extra: Vec<CardDef>) -> Game {
    let mut g = game(n, lands);
    let mut all = defs().to_vec();
    all.extend(extra);
    g.defs = Arc::new(all).into();
    g
}

fn creature(name: &str, power: i32, triggers: Vec<(When, Vec<Filter>, Vec<Effect>)>) -> CardDef {
    let mut d = CardDef::creature(name, "{W}", power, 4, Keywords::NONE);
    for (when, targets, effects) in triggers {
        on(&mut d, when, targets, effects);
    }
    d
}

/// The opponent used as "the chosen one": not next to seat 0 at four seats.
fn far(n: usize) -> usize {
    n / 2
}

fn card(g: &mut Game, p: usize, def: usize, zone: Zone) -> ObjId {
    // `add_card` reads the definition, so this lane's gate opens as in a real game.
    g.add_card(p, def, zone)
}

/// Casts `def` for player 0, answering with `f`.
fn cast(g: &mut Game, def: usize, f: impl FnMut(&Game) -> Action) -> ObjId {
    let c = card(g, 0, def, Zone::Hand);
    act(g, Action::Cast(c));
    run(g, f);
    c
}

/// The first of `want` that's legal, else the first legal action.
fn prefer(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn attack(g: &mut Game, who: &[ObjId], q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    for &c in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

fn counter() -> Vec<Effect> {
    vec![Effect::CountersSelf { n: 1 }]
}

// ---- Valiant (CR 207.2c) ----

#[test]
fn valiant_triggers_for_its_controllers_first_targeting_each_turn() {
    for n in [2, 4] {
        let poke = CardDef::spell(
            "Poke",
            "{W}",
            true,
            Ability::new(
                vec![Filter::CREATURE],
                vec![Effect::Pump {
                    slot: 0,
                    power: 0,
                    toughness: 1,
                }],
            ),
        );
        let mouse = creature("Mouse", 1, vec![(When::W3cFValiant, vec![], counter())]);
        let mut g = game_of(n, 5, vec![poke, mouse]);
        let c = put(&mut g, 0, X + 1);
        let at = Action::Target(Target::Object(c));
        let theirs = card(&mut g, far(n), X, Zone::Hand);
        while g.pending != Pending::Priority(far(n)) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::Cast(theirs));
        run(&mut g, prefer(vec![at]));
        assert_eq!(g.obj(c).counters, 0, "{n} seats");
        for _ in 0..2 {
            while g.pending != Pending::Priority(0) {
                act(&mut g, Action::PassPriority);
            }
            cast(&mut g, X, prefer(vec![at]));
            assert_eq!(g.obj(c).counters, 1);
        }
    }
}

// ---- Celebration, revolt (CR 207.2c) ----

#[test]
fn revolt_counts_only_your_permanents_leaving() {
    for n in [2, 4] {
        for owner in [0, far(n)] {
            let bolt = CardDef::spell(
                "Kill",
                "{W}",
                true,
                Ability::new(vec![Filter::CREATURE], vec![Effect::Destroy(0)]),
            );
            let mut rebel = creature(
                "Rebel",
                1,
                vec![(When::EndStep { your_turn_only: true }, vec![], counter())],
            );
            rebel.triggers[0].ability.condition = Some(bolt_core::Condition::W3cFRevolt);
            let mut g = game_of(n, 3, vec![bolt, rebel]);
            let c = put(&mut g, 0, X + 1);
            let gone = put(&mut g, owner, FILLER);
            cast(&mut g, X, prefer(vec![Action::Target(Target::Object(gone))]));
            while g.step != Step::End {
                let a = match g.pending {
                    Pending::DeclareAttackers(_) => Action::FinishAttacks,
                    _ => Action::PassPriority,
                };
                act(&mut g, a);
            }
            run(&mut g, first);
            assert_eq!(g.obj(c).counters, i32::from(owner == 0), "{n} seats");
        }
    }
}

#[test]
fn celebration_needs_two_nonland_permanents_this_turn() {
    let mut party = creature("Party", 1, vec![(When::Attacks, vec![], counter())]);
    party.triggers[0].ability.condition = Some(bolt_core::Condition::W3cFCelebration);
    for guests in [1, 2] {
        let mut g = game_of(2, 5, vec![party.clone(), creature("Guest", 1, vec![])]);
        let c = put(&mut g, 0, X);
        let before = g.w3cf.entered[0];
        assert!(
            before.1 < 2 || before.0 != g.turn,
            "put there by the test, not this turn's"
        );
        g.w3cf.entered = Default::default();
        for _ in 0..guests {
            cast(&mut g, X + 1, first);
        }
        attack(&mut g, &[c], 1);
        run(&mut g, first);
        assert_eq!(g.obj(c).counters, i32::from(guests == 2));
    }
}

// ---- Exploit (CR 702.110) ----

#[test]
fn exploit_may_sacrifice_a_creature_and_then_has_exploited() {
    let exploiter = creature(
        "Exploiter",
        1,
        vec![
            (When::W3cFExploitEnters, vec![], vec![w(W3cFEffect::Exploit)]),
            (When::W3cFExploits, vec![], counter()),
        ],
    );
    for yes in [true, false] {
        let mut g = game_of(2, 3, vec![exploiter.clone()]);
        let food = put(&mut g, 0, FILLER);
        let theirs = put(&mut g, 1, FILLER);
        let mut offered = Vec::new();
        let c = cast(&mut g, X, |g| {
            offered = g.legal_actions();
            if yes {
                Action::Pick(food)
            } else {
                Action::No
            }
        });
        assert_eq!(offered, vec![Action::Pick(food), Action::Pick(c), Action::No]);
        assert_eq!(g.obj(food).zone == Zone::Graveyard, yes);
        assert_eq!(g.obj(theirs).zone, Zone::Battlefield);
        assert_eq!(g.obj(c).counters, i32::from(yes));
    }
}

// ---- Battalion (CR 207.2c) ----

#[test]
fn battalion_needs_two_other_attackers() {
    for n in [2, 4] {
        for others in [1, 2] {
            let leader = creature("Leader", 1, vec![(When::W3cFBattalion, vec![], counter())]);
            let mut g = game_of(n, 0, vec![leader]);
            let c = put(&mut g, 0, X);
            let home = put(&mut g, 0, X);
            let mut who = vec![c];
            who.extend((0..others).map(|_| put(&mut g, 0, FILLER)));
            attack(&mut g, &who, far(n));
            run(&mut g, first);
            assert_eq!(g.obj(c).counters, i32::from(others == 2), "{n} seats");
            assert_eq!(g.obj(home).counters, 0, "it has to attack itself");
        }
    }
}

// ---- Encore (CR 702.141) ----

#[test]
fn encore_makes_one_hasty_token_per_opponent_that_must_attack_them() {
    for n in [2, 4] {
        // The effect alone, off a death trigger; the activated ability is on the real cards.
        let mut ghost = creature(
            "Ghost",
            1,
            vec![(When::Dies, vec![], vec![w(W3cFEffect::Encore)])],
        );
        ghost.activated.clear();
        let kill = CardDef::spell(
            "Kill",
            "{W}",
            true,
            Ability::new(vec![Filter::CREATURE], vec![Effect::Destroy(0)]),
        );
        let mut g = game_of(n, 3, vec![ghost, kill]);
        let c = put(&mut g, 0, X);
        cast(&mut g, X + 1, prefer(vec![Action::Target(Target::Object(c))]));
        let made: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
        assert_eq!(made.len(), n - 1);
        assert!(made.iter().all(|&t| g.keywords(t).has(Keywords::HASTE)));
        while !matches!(g.pending, Pending::DeclareAttackers(_)) {
            act(&mut g, Action::PassPriority);
        }
        let l = g.legal_actions();
        assert!(!l.contains(&Action::FinishAttacks), "they attack if able");
        let mut hit: Vec<usize> = l
            .iter()
            .filter_map(|a| match *a {
                Action::AttackPlayer(_, q) => Some(q),
                Action::Attack(_) => Some(1),
                _ => None,
            })
            .collect();
        hit.sort();
        assert_eq!(hit, (1..n).collect::<Vec<_>>(), "each at its own opponent only");
    }
}

// ---- Training (CR 702.149) ----

#[test]
fn training_needs_a_stronger_attacker_beside_it() {
    for (other, grows) in [(1, 0), (2, 1)] {
        let trainee = creature("Trainee", 1, vec![(When::W3cFTraining, vec![], counter())]);
        let mut g = game_of(2, 0, vec![trainee, creature("Mentor", other, vec![])]);
        let c = put(&mut g, 0, X);
        let m = put(&mut g, 0, X + 1);
        attack(&mut g, &[c, m], 1);
        run(&mut g, first);
        assert_eq!(g.obj(c).counters, grows, "beside power {other}");
    }
}

// ---- Connive (CR 701.50) ----

#[test]
fn a_creature_connives_for_its_controller_and_then_has_connived() {
    for n in [2, 4] {
        for owner in [0, far(n)] {
            let spell = CardDef::spell(
                "Scheme",
                "{W}",
                true,
                Ability::new(vec![Filter::CREATURE], vec![w(W3cFEffect::Connive { slot: 0 })]),
            );
            let boss = creature(
                "Boss",
                1,
                vec![(When::W3cFYourCreatureConnives, vec![], counter())],
            );
            let mut g = game_of(n, 3, vec![spell, boss]);
            let c = put(&mut g, owner, FILLER);
            let boss = put(&mut g, 0, X + 1);
            let junk = card(&mut g, owner, FILLER, Zone::Hand);
            let libs: Vec<usize> = (0..n).map(|p| g.players[p].library.len()).collect();
            cast(&mut g, X, |g| match g.pending {
                Pending::Decide(p) => {
                    assert_eq!(p, owner, "its controller discards");
                    Action::Pick(junk)
                }
                _ => Action::Target(Target::Object(c)),
            });
            for (p, lib) in libs.iter().enumerate() {
                assert_eq!(lib - g.players[p].library.len(), usize::from(p == owner));
            }
            assert_eq!((g.obj(c).counters, g.obj(junk).zone), (1, Zone::Graveyard));
            assert_eq!(g.obj(boss).counters, i32::from(owner == 0));
        }
    }
}

// ---- Offering (CR 702.48) ----

#[test]
fn offering_is_optional_reduces_the_cost_and_gives_flash() {
    let mut patron = CardDef::creature("Patron", "{4}{W}{W}", 6, 6, Keywords::NONE);
    patron.mana_ext.w3c_f.offering = Some(bolt_core::Offering::Subtype("Rat"));
    let mut rat = CardDef::creature("Rat", "{1}{W}", 1, 1, Keywords::NONE);
    rat.subtypes = vec!["Rat".into()];
    for lands in [3, 4, 6] {
        let mut g = game_of(2, lands, vec![patron.clone(), rat.clone()]);
        let r = put(&mut g, 0, X + 1);
        let other = put(&mut g, 0, FILLER);
        let c = card(&mut g, 0, X, Zone::Hand);
        let l = g.legal_actions();
        assert_eq!(l.contains(&Action::CastWith(c, r)), lands >= 4);
        assert_eq!(l.contains(&Action::Cast(c)), lands >= 6);
        assert!(!l.contains(&Action::CastWith(c, other)));
        while g.step != Step::BeginCombat || g.pending != Pending::Priority(0) {
            act(&mut g, Action::PassPriority);
        }
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Cast(c)));
        assert_eq!(l.contains(&Action::CastWith(c, r)), lands >= 4);
        if lands >= 4 {
            act(&mut g, Action::CastWith(c, r));
            assert_eq!(g.obj(r).zone, Zone::Graveyard);
            run(&mut g, first);
            assert_eq!(g.obj(c).zone, Zone::Battlefield);
            assert_eq!(g.permanents(0).filter(|&x| g.obj(x).tapped).count(), 4);
        }
    }
}

#[test]
fn offerings_hybrid_symbols_come_off_as_the_half_that_takes_more() {
    // CR 702.48c, 118.7e: colored mana comes off mana of that color, what's left over off
    // generic. (the spell's cost, the sacrificed Rat's, lands that pay the rest, lands of
    // another color that don't)
    type Case<'a> = (&'a str, &'a str, &'a [Color], Option<&'a [Color]>);
    let cases: [Case; 5] = [
        // Only the second half of the pair helps: {B} comes off, {1} is left.
        ("{1}{B}", "{W/B}", &[Color::White], None),
        // Only the first does.
        ("{1}{W}", "{W/B}", &[Color::Black], None),
        // Nothing generic for the {W} half to take: the {B} half takes it all.
        ("{B}", "{W/B}", &[], None),
        // Two symbols, each as the half that helps: {1} is left.
        ("{1}{W}{B}", "{W/B}{W/B}", &[Color::Red], None),
        // Neither half is in the cost: generic, and the {R} is still to pay.
        ("{1}{R}", "{W/B}", &[Color::Red], Some(&[Color::White])),
    ];
    let colors = [Color::White, Color::Black, Color::Red];
    for (cost, offered, pays, short) in cases {
        let mut patron = CardDef::creature("Patron", cost, 6, 6, Keywords::NONE);
        patron.mana_ext.w3c_f.offering = Some(bolt_core::Offering::Subtype("Rat"));
        let mut rat = CardDef::creature("Rat", offered, 1, 1, Keywords::NONE);
        rat.subtypes = vec!["Rat".into()];
        let castable = |lands: &[Color]| {
            let mut extra = vec![patron.clone(), rat.clone()];
            extra.extend(colors.map(|c| CardDef::basic_land("Land", c)));
            let mut g = game_of(2, 0, extra);
            let r = put(&mut g, 0, X + 1);
            for land in lands {
                let k = colors.iter().position(|c| c == land).unwrap();
                put(&mut g, 0, X + 2 + k);
            }
            let c = card(&mut g, 0, X, Zone::Hand);
            let a = Action::CastWith(c, r);
            if !g.legal_actions().contains(&a) {
                return false;
            }
            act(&mut g, a);
            run(&mut g, first);
            assert_eq!(g.obj(c).zone, Zone::Battlefield);
            true
        };
        assert!(castable(pays), "{cost} less {offered}");
        if let Some((_, fewer)) = pays.split_last() {
            assert!(!castable(fewer), "{cost} less {offered} isn't free");
        }
        if let Some(short) = short {
            assert!(!castable(short), "{cost} less {offered}: the color stays");
        }
    }
}

// ---- Backup (CR 702.165) ----

#[test]
fn backup_lends_what_is_printed_below_it_to_another_creature() {
    let backup = w(W3cFEffect::Backup {
        slot: 0,
        n: 2,
        keywords: Keywords::FLYING,
    });
    let helper = creature(
        "Helper",
        1,
        vec![
            (When::Enters, vec![Filter::CREATURE], vec![backup]),
            (When::Attacks, vec![], counter()),
        ],
    );
    for other in [true, false] {
        let mut g = game_of(2, 3, vec![helper.clone()]);
        let c = put(&mut g, 0, FILLER);
        let h = card(&mut g, 0, X, Zone::Hand);
        act(&mut g, Action::Cast(h));
        let on = if other { c } else { h };
        run(&mut g, prefer(vec![Action::Target(Target::Object(on))]));
        assert_eq!(g.obj(on).counters, 2);
        assert_eq!(g.keywords(c).has(Keywords::FLYING), other);
        attack(&mut g, &[c], 1);
        run(&mut g, first);
        assert_eq!(g.obj(c).counters, if other { 3 } else { 0 });
    }
}

// ---- Demonstrate (CR 702.144) ----

#[test]
fn demonstrate_copies_for_you_and_the_opponent_you_choose() {
    for n in [2, 4] {
        for yes in [true, false] {
            let mut study = CardDef::spell(
                "Study",
                "{W}",
                false,
                Ability::new(
                    vec![],
                    vec![Effect::Draw {
                        who: bolt_core::Who::You,
                        n: 1,
                    }],
                ),
            );
            on(
                &mut study,
                When::YouCastThis,
                vec![],
                vec![w(W3cFEffect::Demonstrate)],
            );
            let mut g = game_of(n, 3, vec![study]);
            let libs: Vec<usize> = (0..n).map(|p| g.players[p].library.len()).collect();
            let say = if yes { Action::Yes } else { Action::No };
            let mut asked = Vec::new();
            cast(&mut g, X, |g| {
                asked.push(g.pending);
                let l = g.legal_actions();
                assert!(!l.contains(&Action::ChoosePlayer(0)));
                prefer(vec![say, Action::ChoosePlayer(far(n))])(g)
            });
            assert!(asked.iter().all(|p| *p == Pending::Decide(0)));
            assert_eq!(asked.len(), if yes && n > 2 { 2 } else { 1 });
            for (p, lib) in libs.iter().enumerate() {
                let drew = match p {
                    0 => 1 + usize::from(yes),
                    _ => usize::from(yes && p == far(n)),
                };
                assert_eq!(lib - g.players[p].library.len(), drew, "seat {p} of {n}");
            }
        }
    }
}
