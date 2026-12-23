//! Push 4 core, lane targets: target lists (src/game/w4c_targets.rs; CR 115.3, 601.2c, 601.2d, 608.2b).

use std::sync::Arc;

use bolt_core::{
    Ability, Action, CardDef, Color, CommanderOptions, Controller, Effect, Filter, Game, Keywords, ManaCost,
    ObjId, Pending, Step, Target, Trigger, W4cTargetsCount, W4cTargetsDivide, W4cTargetsEffect,
    W4cTargetsRule, W4cTargetsTotal, When, Zone,
};

const MOUNTAIN: usize = 0;
const BEAR: usize = 1; // 2/2 {1}{R}
const OGRE: usize = 2; // 5/5 {4}{R}
const RELIC: usize = 3; // {3} artifact, Zombie
const CARD: usize = 4; // the card under test
const PLAIN_SPLIT: usize = 5; // 3 damage divided among up to three target creatures
const PLAIN_TWO: usize = 6; // up to one target creature, up to one target artifact
const CHIEF: usize = 7; // everyone's commander, which nobody can cast
const DEFS: usize = 8;

const NONE: W4cTargetsRule = W4cTargetsRule::NONE;
const ARTIFACT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    artifacts: true,
    ..Filter::ANY
};
const YOUR_GRAVE: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    graveyard: Some(false),
    controller: Controller::You,
    ..Filter::ANY
};

fn with(f: Filter, w4c: W4cTargetsRule) -> Filter {
    Filter { w4c, ..f }
}

fn up_to(targets: Vec<Filter>, effects: Vec<Effect>) -> Ability {
    let mut a = Ability::new(targets, effects);
    a.min_targets = Some(0);
    a
}

fn divided(f: Filter, n: usize) -> Ability {
    up_to(vec![f; n], vec![Effect::DividedDamage])
}

fn defs(card: CardDef) -> Vec<CardDef> {
    let k = Keywords::NONE;
    let mut chief = CardDef::creature("Chief", "{W}{W}", 2, 2, k);
    chief.types.legendary = true;
    let mut relic = CardDef::creature("Relic", "{3}", 0, 1, k);
    relic.types.creature = false;
    relic.types.artifact = true;
    relic.subtypes = vec!["Zombie".into()];
    let mut split = divided(Filter::CREATURE, 3);
    split.divide = 3;
    let two = up_to(
        vec![Filter::CREATURE, ARTIFACT],
        vec![Effect::Destroy(0), Effect::Destroy(1)],
    );
    let v = vec![
        CardDef::basic_land("Mountain", Color::Red),
        CardDef::creature("Bear", "{1}{R}", 2, 2, k),
        CardDef::creature("Ogre", "{4}{R}", 5, 5, k),
        relic,
        card,
        CardDef::spell("Split", "{R}", true, split),
        CardDef::spell("Two", "{R}", true, two),
        chief,
    ];
    assert_eq!(v.len(), DEFS);
    v
}

/// An `n`-seat game at player 0's main phase, turn 3, with twelve Mountains each.
fn game(card: CardDef, n: usize) -> Game {
    let library = vec![MOUNTAIN; 60];
    let decks: Vec<&[usize]> = (0..n).map(|_| library.as_slice()).collect();
    let chiefs: Vec<&[usize]> = (0..n).map(|_| &[CHIEF][..]).collect();
    let options = CommanderOptions {
        starting_life: 40,
        ..CommanderOptions::default()
    };
    let mut g = Game::new_commander_seats(Arc::new(defs(card)), &decks, &chiefs, options, 7, 0);
    g.auto_pass = false;
    for p in 0..n {
        for _ in 0..12 {
            put(&mut g, p, MOUNTAIN);
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn spell_game(cost: &str, ability: Ability, n: usize) -> (Game, ObjId) {
    let mut g = game(CardDef::spell("Card", cost, true, ability), n);
    let c = g.add_card(0, CARD, Zone::Hand);
    (g, c)
}

fn act(g: &mut Game, a: Action) {
    g.apply(a)
        .unwrap_or_else(|e| panic!("{e}; legal: {:?}", g.legal_actions()));
}

fn put(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn t(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

/// The targets offered now, and whether choosing may stop.
fn offered(g: &Game) -> (Vec<Target>, bool) {
    assert!(matches!(g.pending, Pending::ChooseTarget(_)), "{:?}", g.pending);
    let l = g.legal_actions();
    let targets = l
        .iter()
        .filter_map(|a| match *a {
            Action::Target(t) => Some(t),
            _ => None,
        })
        .collect();
    (targets, l.contains(&Action::No))
}

fn objects(xs: &[ObjId]) -> Vec<Target> {
    xs.iter().map(|&x| Target::Object(x)).collect()
}

fn resolve(g: &mut Game) {
    while !g.items.is_empty() {
        act(g, Action::PassPriority);
    }
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn fight(rule: W4cTargetsRule) -> Ability {
    Ability::new(
        vec![
            Filter::CREATURE.controlled_by(Controller::You),
            with(Filter::CREATURE, rule),
        ],
        vec![Effect::FightBetween { a: 0, b: 1 }],
    )
}

const ANOTHER: W4cTargetsRule = W4cTargetsRule {
    other_than: Some(0),
    ..NONE
};

// ---- "another target" ----

#[test]
fn another_target_is_never_the_first_one() {
    let (mut g, c) = spell_game("{R}", fight(ANOTHER), 2);
    let mine = put(&mut g, 0, BEAR);
    let second = put(&mut g, 0, OGRE);
    let theirs = put(&mut g, 1, BEAR);
    act(&mut g, Action::Cast(c));
    assert_eq!(offered(&g), (objects(&[mine, second]), false));
    act(&mut g, t(mine));
    assert_eq!(offered(&g), (objects(&[second, theirs]), false));
    act(&mut g, t(theirs));
    resolve(&mut g);
    assert_eq!(
        (zone(&g, mine), zone(&g, theirs)),
        (Zone::Graveyard, Zone::Graveyard)
    );
}

#[test]
fn another_target_needs_two_objects_to_cast() {
    let (mut g, c) = spell_game("{R}", fight(ANOTHER), 2);
    put(&mut g, 0, BEAR);
    assert!(
        !g.legal_actions().contains(&Action::Cast(c)),
        "one creature: no pair"
    );
    put(&mut g, 1, BEAR);
    assert!(g.legal_actions().contains(&Action::Cast(c)));
}

#[test]
fn without_the_rule_the_slots_may_overlap() {
    let (mut g, c) = spell_game("{R}", fight(NONE), 2);
    let mine = put(&mut g, 0, BEAR);
    act(&mut g, Action::Cast(c));
    act(&mut g, t(mine));
    assert_eq!(offered(&g).0, objects(&[mine]), "two \"target\" words (CR 115.3)");
}

#[test]
fn the_first_target_leaves_one_for_another_target() {
    // "Target creature. Another target creature you control": the only one of yours can't be first.
    let a = Ability::new(
        vec![
            Filter::CREATURE,
            with(Filter::CREATURE.controlled_by(Controller::You), ANOTHER),
        ],
        vec![Effect::FightBetween { a: 0, b: 1 }],
    );
    let (mut g, c) = spell_game("{R}", a, 2);
    put(&mut g, 0, BEAR);
    let theirs = put(&mut g, 1, BEAR);
    act(&mut g, Action::Cast(c));
    assert_eq!(offered(&g).0, objects(&[theirs]));
}

#[test]
fn another_target_player_at_four_seats() {
    let reveal = W4cTargetsEffect::RevealTopsLoseOthersManaValue { a: 0, b: 1 };
    let a = Ability::new(
        vec![Filter::PLAYER, with(Filter::PLAYER, ANOTHER)],
        vec![Effect::LaneW4cTargets(reveal)],
    );
    let (mut g, c) = spell_game("{R}", a, 4);
    let top = g.add_card(2, OGRE, Zone::Library);
    let other = g.add_card(3, BEAR, Zone::Library);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Player(2)));
    let rest = [0, 1, 3].map(Target::Player).to_vec();
    assert_eq!(offered(&g), (rest, false));
    act(&mut g, Action::Target(Target::Player(3)));
    resolve(&mut g);
    let life: Vec<i32> = (0..4).map(|p| g.players[p].life).collect();
    assert_eq!(life, [40, 40, 38, 35], "each loses the other's mana value");
    assert_eq!((zone(&g, top), zone(&g, other)), (Zone::Hand, Zone::Hand));
}

// ---- "up to X" ----

fn counted(f: Filter, at_most: W4cTargetsCount) -> Ability {
    let f = with(f, W4cTargetsRule { at_most, ..NONE });
    up_to(vec![f; 6], (0..6).map(Effect::Destroy).collect())
}

#[test]
fn up_to_x_counts_opponents() {
    for n in [2, 4] {
        let (mut g, c) = spell_game("{R}", counted(Filter::CREATURE, W4cTargetsCount::Opponents), n);
        let bears: Vec<ObjId> = (0..5).map(|_| put(&mut g, n - 1, BEAR)).collect();
        act(&mut g, Action::Cast(c));
        for &b in &bears[..n - 1] {
            assert!(offered(&g).1, "\"up to\": may stop");
            act(&mut g, t(b));
        }
        assert_eq!(offered(&g), (vec![], true), "{n} seats: no more than {}", n - 1);
        act(&mut g, Action::No);
        resolve(&mut g);
        let dead = bears.iter().filter(|&&b| zone(&g, b) == Zone::Graveyard).count();
        assert_eq!(dead, n - 1);
    }
}

#[test]
fn up_to_x_counts_a_subtype_as_targets_are_chosen() {
    let a = counted(Filter::CREATURE, W4cTargetsCount::YouControl("Zombie"));
    let (mut g, c) = spell_game("{R}", a, 2);
    let relics = [put(&mut g, 0, RELIC), put(&mut g, 0, RELIC)];
    put(&mut g, 1, RELIC); // not yours
    let bears: Vec<ObjId> = (0..3).map(|_| put(&mut g, 1, BEAR)).collect();
    act(&mut g, Action::Cast(c));
    act(&mut g, t(bears[0]));
    act(&mut g, t(bears[1]));
    assert_eq!(offered(&g), (vec![], true));
    act(&mut g, Action::No);
    // Fewer now, but the number was fixed on casting (CR 601.2c): both are still destroyed.
    g.objects[relics[0].0 as usize].controller = 1;
    resolve(&mut g);
    assert_eq!(
        (zone(&g, bears[0]), zone(&g, bears[1])),
        (Zone::Graveyard, Zone::Graveyard)
    );
}

#[test]
fn a_trigger_reads_the_x_and_kicks_its_permanent_entered_with() {
    for (cost, kick, rule, x) in [
        (
            "{X}{R}",
            None,
            W4cTargetsRule {
                total: W4cTargetsTotal::ManaValueAtMostX,
                ..NONE
            },
            4,
        ),
        (
            "{R}",
            Some("{1}"),
            W4cTargetsRule {
                at_most: W4cTargetsCount::TimesKicked,
                ..NONE
            },
            2,
        ),
    ] {
        let mut d = CardDef::creature("Card", cost, 1, 1, Keywords::NONE);
        d.mana_ext.multikicker = kick.and_then(ManaCost::parse);
        d.triggers.push(Trigger {
            when: When::Enters,
            ability: up_to(
                vec![with(Filter::CREATURE.controlled_by(Controller::Opponent), rule); 6],
                (0..6).map(Effect::Destroy).collect(),
            ),
        });
        let mut g = game(d, 2);
        let bears: Vec<ObjId> = (0..3).map(|_| put(&mut g, 1, BEAR)).collect(); // mana value 2 each
        let c = g.add_card(0, CARD, Zone::Hand);
        act(&mut g, Action::CastX(c, x));
        while !matches!(g.pending, Pending::ChooseTarget(_)) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, t(bears[0]));
        act(&mut g, t(bears[1]));
        assert_eq!(offered(&g), (vec![], true), "two at most: X {x} of {cost}");
        act(&mut g, Action::No);
        resolve(&mut g);
        assert_eq!(zone(&g, bears[2]), Zone::Battlefield);
    }
}

// ---- totals and names ----

fn returned(rule: W4cTargetsRule) -> Ability {
    let back = Effect::LaneW4cTargets(W4cTargetsEffect::ReturnTargets);
    up_to(vec![with(YOUR_GRAVE, rule); 5], vec![back])
}

#[test]
fn total_power_and_total_mana_value() {
    for total in [
        W4cTargetsTotal::PowerAtMost(7),
        W4cTargetsTotal::ManaValueAtMost(7),
    ] {
        let (mut g, c) = spell_game("{R}", returned(W4cTargetsRule { total, ..NONE }), 2);
        let ogres = [0; 2].map(|_| g.add_card(0, OGRE, Zone::Graveyard)); // 5 of either
        let bears = [0; 2].map(|_| g.add_card(0, BEAR, Zone::Graveyard)); // 2 of either
        act(&mut g, Action::Cast(c));
        assert_eq!(offered(&g).0.len(), 4);
        act(&mut g, t(ogres[0]));
        assert_eq!(offered(&g), (objects(&bears), true));
        act(&mut g, t(bears[0]));
        assert_eq!(offered(&g), (vec![], true));
        act(&mut g, Action::No);
        resolve(&mut g);
        let on = |x| zone(&g, x) == Zone::Battlefield;
        assert_eq!(
            [on(ogres[0]), on(ogres[1]), on(bears[0]), on(bears[1])],
            [true, false, true, false]
        );
    }
}

#[test]
fn different_names() {
    let rule = W4cTargetsRule {
        different_names: true,
        ..NONE
    };
    let (mut g, c) = spell_game("{R}", returned(rule), 2);
    let ogre = g.add_card(0, OGRE, Zone::Graveyard);
    let bears = [0; 2].map(|_| g.add_card(0, BEAR, Zone::Graveyard));
    act(&mut g, Action::Cast(c));
    act(&mut g, t(bears[1]));
    assert_eq!(offered(&g), (objects(&[ogre]), true));
}

// ---- division (CR 601.2d) ----

#[test]
fn x_divided_gives_each_target_at_least_one() {
    let rule = W4cTargetsRule {
        divide: W4cTargetsDivide::X,
        ..NONE
    };
    let mut g = {
        let mut d = CardDef::spell("Card", "{R}", true, divided(with(Filter::CREATURE, rule), 6));
        d.mana_ext.pay_x_life = true;
        game(d, 2)
    };
    let c = g.add_card(0, CARD, Zone::Hand);
    let ogres: Vec<ObjId> = (0..3).map(|_| put(&mut g, 1, OGRE)).collect();
    act(&mut g, Action::CastX(c, 2));
    act(&mut g, t(ogres[0]));
    act(&mut g, t(ogres[1]));
    assert_eq!(offered(&g), (vec![], true), "2 damage: two targets at most");
    act(&mut g, Action::No);
    assert_eq!(g.legal_actions(), [Action::Amount(1)]);
    act(&mut g, Action::Amount(1));
    assert_eq!(g.players[0].life, 38);
    // One target gone: the other still gets just its share (CR 608.2b).
    g.objects[ogres[0].0 as usize].zcc += 1;
    resolve(&mut g);
    let damage = |x: ObjId| g.objects[x.0 as usize].damage;
    assert_eq!([damage(ogres[0]), damage(ogres[1])], [0, 1]);
}

#[test]
fn x_divided_with_no_targets_or_no_x() {
    let rule = W4cTargetsRule {
        divide: W4cTargetsDivide::GreatestPowerYouControl,
        ..NONE
    };
    let (mut g, c) = spell_game("{R}", divided(with(Filter::CREATURE, rule), 6), 2);
    let theirs = put(&mut g, 1, OGRE);
    act(&mut g, Action::Cast(c));
    assert_eq!(offered(&g), (vec![], true), "you control no creature: X is 0");
    act(&mut g, Action::No);
    resolve(&mut g);
    let c = g.add_card(0, CARD, Zone::Hand);
    put(&mut g, 0, BEAR);
    put(&mut g, 0, OGRE);
    act(&mut g, Action::Cast(c));
    act(&mut g, t(theirs));
    act(&mut g, Action::No);
    resolve(&mut g);
    assert_eq!(zone(&g, theirs), Zone::Graveyard, "all 5 to the one target");
}

// ---- skipping a word ----

fn two_words() -> Ability {
    let first = with(
        Filter::CREATURE,
        W4cTargetsRule {
            skippable: true,
            ..NONE
        },
    );
    up_to(
        vec![first, ARTIFACT],
        vec![Effect::Destroy(0), Effect::Destroy(1), Effect::ExileSourceSpell],
    )
}

#[test]
fn the_first_word_can_be_skipped() {
    let (mut g, c) = spell_game("{R}", two_words(), 2);
    let (bear, relic) = (put(&mut g, 1, BEAR), put(&mut g, 1, RELIC));
    act(&mut g, Action::Cast(c));
    assert_eq!(offered(&g), (objects(&[bear]), true));
    act(&mut g, Action::No);
    assert_eq!(offered(&g), (objects(&[relic]), true));
    act(&mut g, t(relic));
    resolve(&mut g);
    assert_eq!(
        (zone(&g, bear), zone(&g, relic)),
        (Zone::Battlefield, Zone::Graveyard)
    );
    assert_eq!(zone(&g, c), Zone::Exile);
}

#[test]
fn skipping_every_word_still_resolves() {
    let (mut g, c) = spell_game("{R}", two_words(), 2);
    put(&mut g, 1, BEAR);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::No);
    act(&mut g, Action::No);
    assert!(
        g.items[0].targets.is_empty(),
        "no targets, so none are illegal (CR 608.2b)"
    );
    resolve(&mut g);
    assert_eq!(zone(&g, c), Zone::Exile);
}

#[test]
fn a_skipped_word_doesnt_save_a_spell_with_no_legal_target() {
    let (mut g, c) = spell_game("{R}", two_words(), 2);
    let relic = put(&mut g, 1, RELIC);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::No);
    act(&mut g, t(relic));
    g.objects[relic.0 as usize].zcc += 1;
    resolve(&mut g);
    assert_eq!(
        zone(&g, c),
        Zone::Graveyard,
        "its only target is illegal: it doesn't resolve"
    );
}

// ---- the hooks change nothing for other cards ----

/// Plays `play` in a game with the lane's gate off and on, and compares every offer made.
fn same_with_the_gate_on(play: impl Fn(&mut Game, &mut Vec<Vec<Action>>)) {
    let mut seen: Vec<Vec<Vec<Action>>> = Vec::new();
    for on in [false, true] {
        let mut g = game(CardDef::creature("Card", "{X}{R}", 1, 1, Keywords::NONE), 2);
        assert!(!g.w4ct.on, "no card here has a rule");
        g.w4ct.on = on;
        let mut offers = Vec::new();
        play(&mut g, &mut offers);
        offers.push(g.legal_actions());
        seen.push(offers);
    }
    assert_eq!(seen[0], seen[1]);
}

#[test]
fn a_plain_division_is_unchanged() {
    same_with_the_gate_on(|g, offers| {
        let ogres = [0; 4].map(|_| put(g, 1, OGRE));
        let c = g.add_card(0, PLAIN_SPLIT, Zone::Hand);
        offers.push(g.legal_actions());
        for a in [
            Action::Cast(c),
            t(ogres[0]),
            t(ogres[1]),
            Action::No,
            Action::Amount(2),
        ] {
            act(g, a);
            offers.push(g.legal_actions());
        }
        resolve(g);
        let damage = ogres.map(|x| g.objects[x.0 as usize].damage);
        assert_eq!(damage, [2, 1, 0, 0]);
    });
}

#[test]
fn stopping_at_a_plain_word_is_unchanged() {
    same_with_the_gate_on(|g, offers| {
        put(g, 1, BEAR);
        let relic = put(g, 1, RELIC);
        let c = g.add_card(0, PLAIN_TWO, Zone::Hand);
        act(g, Action::Cast(c));
        offers.push(g.legal_actions());
        act(g, Action::No);
        assert!(g.items[0].targets.is_empty() && g.pending == Pending::Priority(0));
        resolve(g);
        assert_eq!(zone(g, relic), Zone::Battlefield);
    });
}

#[test]
fn a_plain_permanent_entering_is_unchanged() {
    same_with_the_gate_on(|g, offers| {
        let c = g.add_card(0, CARD, Zone::Hand);
        offers.push(g.legal_actions());
        act(g, Action::CastX(c, 3));
        resolve(g);
        assert_eq!((zone(g, c), g.objects[c.0 as usize].x), (Zone::Battlefield, 3));
    });
}

// ---- changing targets (CR 115.7) ----

fn redirect() -> CardDef {
    let spell = Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        spells: true,
        single_target: true,
        ..Filter::ANY
    };
    CardDef::spell(
        "Redirect",
        "{R}",
        true,
        Ability::new(vec![spell], vec![Effect::ChangeTargets(0)]),
    )
}

/// As `spell_game`, with a Redirect in place of the plain two-word spell.
fn redirect_game(ability: Ability) -> (Game, ObjId, ObjId) {
    let mut g = game(CardDef::spell("Card", "{R}", true, ability), 2);
    let mut defs = (*g.defs).clone();
    defs[PLAIN_TWO] = redirect();
    g.defs = Arc::new(defs);
    let c = g.add_card(0, CARD, Zone::Hand);
    let r = g.add_card(0, PLAIN_TWO, Zone::Hand);
    (g, c, r)
}

#[test]
fn a_skipped_word_leaves_a_single_target_to_change() {
    let (mut g, c, r) = redirect_game(two_words());
    let relics = [put(&mut g, 1, RELIC), put(&mut g, 1, RELIC)];
    put(&mut g, 1, BEAR);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::No);
    act(&mut g, t(relics[0]));
    act(&mut g, Action::Cast(r));
    assert_eq!(
        offered(&g).0,
        objects(&[c]),
        "one target: the skipped word has none"
    );
    act(&mut g, t(c));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert_eq!(
        g.legal_actions(),
        [t(relics[1]), Action::No],
        "the skipped slot isn't offered a new target"
    );
    act(&mut g, t(relics[1]));
    resolve(&mut g);
    assert_eq!(
        (zone(&g, relics[0]), zone(&g, relics[1])),
        (Zone::Battlefield, Zone::Graveyard)
    );
}

#[test]
fn a_plain_spells_target_changes_as_before() {
    let plain = || Ability::new(vec![Filter::CREATURE], vec![Effect::Destroy(0)]);
    let mut seen = Vec::new();
    for on in [false, true] {
        let (mut g, c, r) = redirect_game(plain());
        g.w4ct.on = on;
        let bears = [0; 3].map(|_| put(&mut g, 1, BEAR));
        act(&mut g, Action::Cast(c));
        act(&mut g, t(bears[0]));
        act(&mut g, Action::Cast(r));
        let first = g.legal_actions();
        act(&mut g, t(c));
        act(&mut g, Action::PassPriority);
        act(&mut g, Action::PassPriority);
        assert_eq!(g.legal_actions(), [t(bears[1]), t(bears[2]), Action::No]);
        seen.push((first, g.legal_actions()));
    }
    assert_eq!(seen[0], seen[1]);
}

#[test]
fn a_plain_targeted_trigger_is_unchanged() {
    for creature in [false, true] {
        let mut seen = Vec::new();
        for on in [false, true] {
            let mut d = CardDef::creature("Card", "{R}", 1, 1, Keywords::NONE);
            d.triggers.push(Trigger {
                when: When::Enters,
                ability: Ability::new(
                    vec![Filter::CREATURE.controlled_by(Controller::Opponent)],
                    vec![Effect::Destroy(0)],
                ),
            });
            let mut g = game(d, 2);
            g.w4ct.on = on;
            if creature {
                put(&mut g, 1, BEAR);
            }
            let c = g.add_card(0, CARD, Zone::Hand);
            act(&mut g, Action::Cast(c));
            while g.pending != Pending::Priority(0) || !g.items.is_empty() {
                if matches!(g.pending, Pending::ChooseTarget(_)) {
                    break;
                }
                act(&mut g, Action::PassPriority);
            }
            assert_eq!(matches!(g.pending, Pending::ChooseTarget(_)), creature);
            seen.push(g.legal_actions());
        }
        assert_eq!(seen[0], seen[1]);
    }
}

// ---- control for as long as the source remains on the battlefield ----

/// A 1/1 that takes a creature as it enters, killed by damage (a state-based action): when its
/// controller next has priority, who controls the creature. `rule` makes it one of this lane's cards.
fn thief_dies(rule: W4cTargetsRule, on: bool) -> (Game, ObjId) {
    let mut d = CardDef::creature("Card", "{R}", 1, 1, Keywords::NONE);
    d.triggers.push(Trigger {
        when: When::Enters,
        ability: Ability::new(
            vec![with(Filter::CREATURE.controlled_by(Controller::Opponent), rule)],
            vec![Effect::LaneLpPa(
                bolt_core::LpPaEffect::GainControlWhileSourceOnBattlefield(0),
            )],
        ),
    });
    let mut g = game(d, 2);
    g.w4ct.on |= on;
    let ogre = put(&mut g, 1, OGRE);
    let c = g.add_card(0, CARD, Zone::Hand);
    act(&mut g, Action::Cast(c));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, t(ogre));
    resolve(&mut g);
    assert_eq!(g.objects[ogre.0 as usize].controller, 0);
    let split = g.add_card(0, PLAIN_SPLIT, Zone::Hand);
    for a in [Action::Cast(split), t(c), Action::No] {
        act(&mut g, a);
    }
    resolve(&mut g);
    assert_eq!(zone(&g, c), Zone::Graveyard);
    (g, ogre)
}

#[test]
fn control_ends_as_the_source_dies() {
    let rule = W4cTargetsRule {
        total: W4cTargetsTotal::ManaValueAtMost(6),
        ..NONE
    };
    let (g, ogre) = thief_dies(rule, false);
    assert_eq!(g.objects[ogre.0 as usize].controller, 1);
}

#[test]
fn another_cards_control_ends_when_it_did_before() {
    let [off, on] = [false, true].map(|on| {
        let (g, ogre) = thief_dies(NONE, on);
        (g.objects[ogre.0 as usize].controller, g.legal_actions())
    });
    assert_eq!(off, on);
}
