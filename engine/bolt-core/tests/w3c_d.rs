//! Push 3 core, lane D: cost reductions and discounts (src/game/w3c_d.rs; CR 118.7, 601.2f).

use std::sync::Arc;

use bolt_core::{
    Ability, Action, Activated, CardDef, Color, CommanderOptions, Effect, Filter, Game, Keywords, ObjId,
    Pending, Step, Target, W3cDAbilities, W3cDAbilityCost, W3cDAmount, W3cDCond, W3cDCount, W3cDEffect,
    W3cDPermanents, W3cDSpellCost, W3cDSpells, W3cDWhose, Who, Zone,
};

const MOUNTAIN: usize = 0;
const BEAR: usize = 1; // 2/2 {1}{R}
const BIRD: usize = 2; // 1/1 flying
const OGRE: usize = 3; // 5/5 {4}{R}
const PLAIN: usize = 4; // {4}{R} sorcery, no cost piece
const BLAST: usize = 5; // {X}{R} sorcery
const CARD: usize = 6; // {6}{R}{R}, the spell under test
const SOURCE: usize = 7; // the permanent under test
const ZAP: usize = 8; // {3}{R} instant, destroy target creature
const DISCOUNT: usize = 9; // {R} instant, the turn change under test
const CHIEF: usize = 10; // everyone's commander, which nobody can cast
const DEFS: usize = 11;

fn draw() -> Ability {
    Ability::new(vec![], vec![Effect::Draw { who: Who::You, n: 1 }])
}

fn defs() -> Vec<CardDef> {
    let k = Keywords::NONE;
    let kill = Ability::new(vec![Filter::CREATURE], vec![Effect::Destroy(0)]);
    let mut chief = CardDef::creature("Chief", "{W}{W}", 2, 2, k);
    chief.types.legendary = true;
    let v = vec![
        CardDef::basic_land("Mountain", Color::Red),
        CardDef::creature("Bear", "{1}{R}", 2, 2, k),
        CardDef::creature("Bird", "{R}", 1, 1, Keywords::FLYING),
        CardDef::creature("Ogre", "{4}{R}", 5, 5, k),
        CardDef::spell("Plain", "{4}{R}", false, draw()),
        CardDef::spell("Blast", "{X}{R}", false, draw()),
        CardDef::spell("Card", "{6}{R}{R}", false, draw()),
        CardDef::creature("Source", "{2}", 1, 1, k),
        CardDef::spell("Zap", "{3}{R}", true, kill),
        CardDef::spell("Discount", "{R}", true, draw()),
        chief,
    ];
    assert_eq!(v.len(), DEFS);
    v
}

/// The opponent of seat 0 a test looks at: the only one, or seat 2, who isn't next to seat 0.
fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// An `n`-seat game at player 0's main phase, turn 3, `lands` Mountains each.
fn game(defs: Vec<CardDef>, n: usize, lands: usize) -> Game {
    let library = vec![MOUNTAIN; 60];
    let decks: Vec<&[usize]> = (0..n).map(|_| library.as_slice()).collect();
    let chiefs: Vec<&[usize]> = (0..n).map(|_| &[CHIEF][..]).collect();
    let options = CommanderOptions {
        starting_life: 40,
        ..CommanderOptions::default()
    };
    let mut g = Game::new_commander_seats(Arc::new(defs), &decks, &chiefs, options, 7, 0);
    g.auto_pass = false;
    if n > 2 {
        g.multi_combat = true;
    }
    for p in 0..n {
        for _ in 0..lands {
            put(&mut g, p, MOUNTAIN);
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

/// Player `q`'s next turn, at its first main phase: every turn before it is played through, cleanup
/// steps included.
fn main_of(g: &mut Game, q: usize) {
    let now = g.turn;
    while !(g.turn > now && (g.active, g.step) == (q, Step::Main1) && g.pending == Pending::Priority(q)) {
        assert!(g.turn <= now + g.n_players() as u32, "seat {q} has no turn");
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => g.legal_actions()[0],
        };
        act(g, a);
    }
}

fn with_card(amount: W3cDAmount, n: usize) -> Game {
    let mut d = defs();
    d[CARD].mana_ext.w3c_d.reduction = Some(amount);
    game(d, n, 12)
}

fn with_source(costs: &[W3cDSpellCost], n: usize) -> (Game, ObjId) {
    let mut d = defs();
    d[SOURCE].mana_ext.w3c_d.spell_costs = costs.to_vec();
    let mut g = game(d, n, 12);
    let s = put(&mut g, 0, SOURCE);
    (g, s)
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

fn untapped(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.def_of(x).types.land && !g.obj(x).tapped)
        .count()
}

/// Leaves `p` exactly `n` untapped lands.
fn leave(g: &mut Game, p: usize, n: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.def_of(x).types.land).collect();
    for (i, x) in lands.into_iter().enumerate() {
        g.objects[x.0 as usize].tapped = i >= n;
    }
}

/// The mana `p`, with priority, pays for `card` with action `a` at `targets`. With no targets, also
/// checks that it's castable with exactly that much and not with one less.
fn price_at(g: &Game, p: usize, card: ObjId, a: Action, targets: &[Target]) -> usize {
    let mut h = g.clone();
    let before = untapped(&h, p);
    act(&mut h, a);
    for &t in targets {
        act(&mut h, Action::Target(t));
    }
    assert_eq!(h.obj(card).zone, Zone::Stack);
    let n = before - untapped(&h, p);
    if targets.is_empty() {
        for (k, legal) in [(Some(n), true), (n.checked_sub(1), false)] {
            let Some(k) = k else { continue };
            let mut h = g.clone();
            leave(&mut h, p, k);
            assert_eq!(h.legal_actions().contains(&a), legal, "{k} lands");
        }
    }
    n
}

fn price(g: &mut Game, def: usize) -> usize {
    let mut h = g.clone();
    let c = h.add_card(0, def, Zone::Hand);
    price_at(&h, 0, c, Action::Cast(c), &[])
}

fn resolve(g: &mut Game) {
    while !g.items.is_empty() {
        act(g, Action::PassPriority);
    }
}

/// Casts a card from player 0's hand and resolves it.
fn play(g: &mut Game, def: usize) {
    let c = g.add_card(0, def, Zone::Hand);
    act(g, Action::Cast(c));
    resolve(g);
}

#[test]
fn a_reduction_takes_generic_mana_only() {
    // CR 118.7c: {6}{R}{R} less {9} is still {R}{R}.
    for (n, paid) in [(0, 8), (2, 6), (6, 2), (9, 2)] {
        let mut g = with_card(W3cDAmount::Flat(n), 2);
        assert_eq!(price(&mut g, CARD), paid, "{n} less");
        assert_eq!(price(&mut g, PLAIN), 5, "another spell costs what it did");
    }
}

#[test]
fn graveyard_conditions_count_the_right_cards() {
    let mut g = with_card(
        W3cDAmount::If(W3cDCond::InstantsSorceriesInYourGraveyard(3), 5),
        2,
    );
    g.add_card(0, ZAP, Zone::Graveyard);
    g.add_card(0, PLAIN, Zone::Graveyard);
    g.add_card(0, BEAR, Zone::Graveyard); // not an instant or sorcery
    g.add_card(1, ZAP, Zone::Graveyard); // not yours
    assert_eq!(price(&mut g, CARD), 8);
    g.add_card(0, ZAP, Zone::Graveyard);
    assert_eq!(price(&mut g, CARD), 3);

    for n in [2, 4] {
        let mut g = with_card(W3cDAmount::If(W3cDCond::CreatureCardsInAllGraveyards(3), 6), n);
        g.add_card(0, BEAR, Zone::Graveyard);
        g.add_card(far(n), OGRE, Zone::Graveyard);
        g.add_card(1, ZAP, Zone::Graveyard);
        assert_eq!(price(&mut g, CARD), 8);
        g.add_card(n - 1, BIRD, Zone::Graveyard); // three among everyone's
        assert_eq!(price(&mut g, CARD), 2);
    }
}

#[test]
fn different_mana_values_count_once_each() {
    let count = W3cDCount::InstantSorceryManaValuesInYourGraveyard;
    let mut g = with_card(W3cDAmount::Per(count, 2), 2);
    assert_eq!(price(&mut g, CARD), 8);
    g.add_card(0, ZAP, Zone::Graveyard); // 4
    g.add_card(0, ZAP, Zone::Graveyard); // 4 again
    g.add_card(0, OGRE, Zone::Graveyard); // a creature
    assert_eq!(price(&mut g, CARD), 6);
    g.add_card(0, PLAIN, Zone::Graveyard); // 5
    assert_eq!(price(&mut g, CARD), 4);
    g.add_card(0, BLAST, Zone::Graveyard); // 1: X is 0
    assert_eq!(price(&mut g, CARD), 2);
}

#[test]
fn board_conditions_are_your_creatures() {
    for n in [2, 4] {
        let mut g = with_card(W3cDAmount::If(W3cDCond::CreatureWithFlying, 1), n);
        put(&mut g, far(n), BIRD);
        put(&mut g, 0, BEAR);
        assert_eq!(price(&mut g, CARD), 8);
        put(&mut g, 0, BIRD);
        assert_eq!(price(&mut g, CARD), 7);

        let mut g = with_card(W3cDAmount::If(W3cDCond::CreatureWithPower(4), 3), n);
        put(&mut g, far(n), OGRE);
        let bear = put(&mut g, 0, BEAR);
        assert_eq!(price(&mut g, CARD), 8);
        g.objects[bear.0 as usize].counters = 2; // 4/4
        assert_eq!(price(&mut g, CARD), 5);
    }
}

#[test]
fn undaunted_counts_opponents() {
    for (n, paid) in [(2, 7), (3, 6), (4, 5)] {
        let mut g = with_card(W3cDAmount::Per(W3cDCount::Opponents, 1), n);
        assert_eq!(price(&mut g, CARD), paid, "{n} seats");
    }
}

#[test]
fn undaunted_doesnt_count_a_player_who_left() {
    let mut g = with_card(W3cDAmount::Per(W3cDCount::Opponents, 1), 4);
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(2));
    g.players[2].life = 0;
    act(&mut g, Action::PassPriority); // state-based actions: seat 2 loses
    while g.pending != Pending::Priority(0) || !g.items.is_empty() {
        act(&mut g, Action::PassPriority);
    }
    if g.step != Step::Main1 && g.step != Step::Main2 {
        main_of(&mut g, 0);
    }
    assert!(g.players[2].lost);
    assert_eq!(price(&mut g, CARD), 6, "two opponents left");
}

#[test]
fn half_life_is_any_players() {
    for n in [2, 4] {
        for q in [0, far(n)] {
            let mut g = with_card(W3cDAmount::If(W3cDCond::PlayerAtHalfLife, 2), n);
            g.players[q].life = 21;
            assert_eq!(price(&mut g, CARD), 8);
            g.players[q].life = 20; // half of 40
            assert_eq!(price(&mut g, CARD), 6);
        }
    }
}

#[test]
fn counters_among_players_and_permanents_all_count() {
    let mut g = with_card(
        W3cDAmount::Per(W3cDCount::CountersAmongPlayersAndPermanents, 1),
        4,
    );
    assert_eq!(price(&mut g, CARD), 8);
    let bear = put(&mut g, 2, BEAR);
    g.objects[bear.0 as usize].counters = 2;
    assert_eq!(price(&mut g, CARD), 6);
    g.objects[bear.0 as usize].keyword_counters = Keywords::FLYING.with(Keywords::REACH);
    assert_eq!(price(&mut g, CARD), 4);
    g.players[3].poison = 1;
    assert_eq!(price(&mut g, CARD), 3);
    g.players[2].energy = 5;
    assert_eq!(price(&mut g, CARD), 2, "the colored mana stays");
}

#[test]
fn modified_creatures_are_yours() {
    for n in [2, 4] {
        let count = W3cDCount::YouControl(W3cDPermanents::ModifiedCreatures);
        let mut g = with_card(W3cDAmount::Per(count, 1), n);
        for (p, paid) in [(0, 7), (0, 6), (far(n), 6)] {
            let c = put(&mut g, p, BEAR);
            g.objects[c.0 as usize].counters = 1;
            put(&mut g, p, BEAR); // unmodified
            assert_eq!(price(&mut g, CARD), paid);
        }
    }
}

#[test]
fn opponents_attacked_this_turn() {
    for n in [2, 4] {
        let mut g = with_card(W3cDAmount::Per(W3cDCount::OpponentsYouAttackedThisTurn, 1), n);
        let (a, b) = (put(&mut g, 0, BEAR), put(&mut g, 0, BEAR));
        assert_eq!(price(&mut g, CARD), 8);
        while !matches!(g.pending, Pending::DeclareAttackers(_)) {
            act(&mut g, Action::PassPriority);
        }
        // Both at the same opponent: it counts once.
        for c in [a, b] {
            if n == 2 {
                act(&mut g, Action::Attack(c));
            } else {
                act(&mut g, Action::AttackPlayer(c, 2));
            }
        }
        act(&mut g, Action::FinishAttacks);
        while g.step != Step::Main2 {
            let a = match g.pending {
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                _ => Action::PassPriority,
            };
            act(&mut g, a);
        }
        assert_eq!(price(&mut g, CARD), 7, "{n} seats");
        main_of(&mut g, 0);
        assert_eq!(price(&mut g, CARD), 8, "not last turn's");
    }
}

fn kill(slots: usize) -> Ability {
    let mut kill = Ability::new(
        vec![Filter::CREATURE; slots],
        (0..slots as u8).map(Effect::Destroy).collect(),
    );
    if slots > 1 {
        kill.min_targets = Some(0);
    }
    kill
}

fn with_kill(slots: usize, n: usize, lands: usize) -> Game {
    let mut d = defs();
    d[CARD] = CardDef::spell("Card", "{6}{R}{R}", true, kill(slots));
    d[CARD].mana_ext.w3c_d.reduction = Some(W3cDAmount::If(W3cDCond::TargetsDamagedCreature, 5));
    game(d, n, lands)
}

#[test]
fn a_target_dealt_damage_this_turn_sets_the_price() {
    // {6}{R}{R}, {5} less if it targets a creature that was dealt damage this turn.
    let mut g = with_kill(1, 2, 12);
    let (whole, hurt) = (put(&mut g, 1, OGRE), put(&mut g, 1, OGRE));
    let c = g.add_card(0, CARD, Zone::Hand);
    leave(&mut g, 0, 7);
    assert!(
        !g.legal_actions().contains(&Action::Cast(c)),
        "7 mana, no hurt creature"
    );
    g.objects[hurt.0 as usize].damage = 1;
    // Seven lands: only the hurt creature is a target it can be paid for.
    act(&mut g, Action::Cast(c));
    assert_eq!(g.legal_actions(), vec![Action::Target(Target::Object(hurt))]);
    act(&mut g, Action::Target(Target::Object(hurt)));
    assert_eq!(untapped(&g, 0), 4, "it paid 3");
    resolve(&mut g);
    assert_eq!(g.obj(hurt).zone, Zone::Graveyard);
    assert_eq!(g.obj(whole).zone, Zone::Battlefield);

    // Twelve lands: both, and the unhurt one costs 8.
    leave(&mut g, 0, 12);
    let hurt = put(&mut g, 1, OGRE);
    g.objects[hurt.0 as usize].damage = 1;
    let c = g.add_card(0, CARD, Zone::Hand);
    let a = Action::Cast(c);
    assert_eq!(price_at(&g, 0, c, a, &[Target::Object(whole)]), 8);
    assert_eq!(price_at(&g, 0, c, a, &[Target::Object(hurt)]), 3);
}

#[test]
fn optional_targets_dont_strand_an_unpayable_spell() {
    // "Up to two target creatures", {5} less if it targets a hurt one, with three lands.
    let mut g = with_kill(2, 2, 3);
    let (whole, hurt) = (put(&mut g, 1, OGRE), put(&mut g, 1, OGRE));
    let c = g.add_card(0, CARD, Zone::Hand);
    assert!(!g.legal_actions().contains(&Action::Cast(c)));
    g.objects[hurt.0 as usize].damage = 1;
    act(&mut g, Action::Cast(c));
    let l = g.legal_actions();
    assert!(!l.contains(&Action::No), "it can't be paid with no targets");
    assert!(
        l.contains(&Action::Target(Target::Object(whole))),
        "the second can still be the hurt one"
    );
    act(&mut g, Action::Target(Target::Object(whole)));
    assert_eq!(g.legal_actions(), vec![Action::Target(Target::Object(hurt))]);
    act(&mut g, Action::Target(Target::Object(hurt)));
    assert_eq!(untapped(&g, 0), 0);
    resolve(&mut g);
    assert_eq!(g.obj(whole).zone, Zone::Graveyard);
    assert_eq!(g.obj(hurt).zone, Zone::Graveyard);
}

#[test]
fn permanents_change_their_own_players_spells() {
    for n in [2, 4] {
        let cost = W3cDSpellCost::less(W3cDSpells::Creature, W3cDAmount::Flat(2));
        let (mut g, _) = with_source(&[cost], n);
        assert_eq!(price(&mut g, OGRE), 3);
        assert_eq!(price(&mut g, BEAR), 1);
        assert_eq!(price(&mut g, PLAIN), 5, "a sorcery");
        for q in 1..n {
            let theirs = g.add_card(q, OGRE, Zone::Hand);
            main_of(&mut g, q);
            assert_eq!(
                price_at(&g, q, theirs, Action::Cast(theirs), &[]),
                5,
                "seat {q}'s"
            );
        }
    }
}

#[test]
fn increases_come_before_reductions() {
    // CR 601.2f: {1}{R}, {1} more, {3} less: {R}, whichever comes first.
    let mut more = W3cDSpellCost::less(W3cDSpells::Any, W3cDAmount::Flat(1));
    more.more = true;
    let less = W3cDSpellCost::less(W3cDSpells::Any, W3cDAmount::Flat(3));
    for costs in [[more, less], [less, more]] {
        let (mut g, _) = with_source(&costs, 2);
        assert_eq!(price(&mut g, BEAR), 1);
        assert_eq!(price(&mut g, OGRE), 3);
    }
    let (mut g, _) = with_source(&[more], 2);
    assert_eq!(price(&mut g, BEAR), 3);
}

#[test]
fn opponents_and_anyones_spells() {
    for n in [2, 4] {
        for (whose, yours, theirs) in [
            (W3cDWhose::Opponents, 5, 7),
            (W3cDWhose::Anyone, 7, 7),
            (W3cDWhose::You, 7, 5),
        ] {
            let mut c = W3cDSpellCost::opponents_more(W3cDSpells::Any, W3cDAmount::Flat(2));
            c.whose = whose;
            let (mut g, _) = with_source(&[c], n);
            assert_eq!(price(&mut g, PLAIN), yours, "{whose:?}");
            for q in 1..n {
                let card = g.add_card(q, PLAIN, Zone::Hand);
                main_of(&mut g, q);
                let a = Action::Cast(card);
                assert_eq!(price_at(&g, q, card, a, &[]), theirs, "{whose:?} seat {q}");
            }
        }
    }
}

#[test]
fn an_x_cost_keeps_its_colored_mana() {
    let cost = W3cDSpellCost::less(W3cDSpells::WithX, W3cDAmount::Flat(2));
    let (mut g, _) = with_source(&[cost], 2);
    let c = g.add_card(0, BLAST, Zone::Hand);
    leave(&mut g, 0, 3);
    // {X}{R} with three lands and {2} less: X up to 4.
    let xs: Vec<u8> = (0..12)
        .filter(|&x| g.legal_actions().contains(&Action::CastX(c, x)))
        .collect();
    assert_eq!(xs, vec![0, 1, 2, 3, 4]);
    for (x, paid) in [(0, 1), (1, 1), (2, 1), (4, 3)] {
        let mut h = g.clone();
        act(&mut h, Action::CastX(c, x));
        assert_eq!(3 - untapped(&h, 0), paid, "X = {x}");
    }
}

#[test]
fn the_first_spell_each_turn_only() {
    let mut cost = W3cDSpellCost::less(W3cDSpells::Creature, W3cDAmount::Flat(3));
    cost.first_each_turn = true;
    let (mut g, _) = with_source(&[cost], 2);
    play(&mut g, PLAIN); // not a creature spell
    leave(&mut g, 0, 12);
    assert_eq!(price(&mut g, OGRE), 2);
    play(&mut g, OGRE);
    leave(&mut g, 0, 12);
    assert_eq!(price(&mut g, OGRE), 5, "the second");
    main_of(&mut g, 0);
    assert_eq!(price(&mut g, OGRE), 2, "a new turn");
}

#[test]
fn amounts_read_the_source_and_the_turn() {
    let less = |count| W3cDSpellCost::less(W3cDSpells::Any, W3cDAmount::Per(count, 1));
    let (mut g, s) = with_source(&[less(W3cDCount::PlusCountersOnSource)], 2);
    assert_eq!(price(&mut g, CARD), 8);
    g.objects[s.0 as usize].counters = 4;
    assert_eq!(price(&mut g, CARD), 4);

    for n in [2, 4] {
        let q = far(n);
        let (mut g, _) = with_source(&[less(W3cDCount::YourExperienceCounters)], n);
        g.grpd.experience[q] = 5;
        assert_eq!(price(&mut g, CARD), 8);
        g.grpd.experience[0] = 2;
        assert_eq!(price(&mut g, CARD), 6);

        let (mut g, _) = with_source(&[less(W3cDCount::LifeYouGainedThisTurn)], n);
        g.life_gained_this_turn[q] = 5;
        assert_eq!(price(&mut g, CARD), 8);
        g.life_gained_this_turn[0] = 3;
        assert_eq!(price(&mut g, CARD), 5);

        let (mut g, _) = with_source(&[less(W3cDCount::LifeOpponentsLostThisTurn)], n);
        let turn = g.turn;
        g.life_lost_turn[0] = (turn, 4); // yours doesn't count
        assert_eq!(price(&mut g, CARD), 8);
        g.life_lost_turn[q] = (turn, 2);
        assert_eq!(price(&mut g, CARD), 6);
        if n == 4 {
            g.life_lost_turn[3] = (turn, 1);
            assert_eq!(price(&mut g, CARD), 5, "every opponent's");
            g.life_lost_turn[3] = (turn - 1, 1);
        }
        g.life_lost_turn[q] = (turn - 1, 9);
        assert_eq!(price(&mut g, CARD), 8, "an earlier turn's");
    }
}

#[test]
fn spells_that_target_the_source() {
    let more = W3cDSpellCost::opponents_more(W3cDSpells::TargetsSource, W3cDAmount::Flat(2));
    let less = W3cDSpellCost::less(W3cDSpells::TargetsSource, W3cDAmount::Flat(2));
    for n in [2, 4] {
        let q = far(n);
        let (mut g, s) = with_source(&[more, less], n);
        let other = put(&mut g, 0, BEAR);
        let mine = g.add_card(0, ZAP, Zone::Hand);
        let theirs = g.add_card(q, ZAP, Zone::Hand);
        let a = Action::Cast(mine);
        assert_eq!(price_at(&g, 0, mine, a, &[Target::Object(s)]), 2);
        assert_eq!(price_at(&g, 0, mine, a, &[Target::Object(other)]), 4);
        while g.pending != Pending::Priority(q) {
            act(&mut g, Action::PassPriority);
        }
        let a = Action::Cast(theirs);
        assert_eq!(price_at(&g, q, theirs, a, &[Target::Object(s)]), 6);
        assert_eq!(price_at(&g, q, theirs, a, &[Target::Object(other)]), 4);
        // Five lands: the taxed target isn't offered.
        leave(&mut g, q, 5);
        act(&mut g, a);
        assert_eq!(g.legal_actions(), vec![Action::Target(Target::Object(other))]);
    }
}

fn with_discount(spells: W3cDSpells, amount: W3cDAmount, next: bool, fixed: bool) -> Game {
    let mut d = defs();
    let less = W3cDEffect::SpellsThisTurnLess {
        spells,
        amount,
        next,
        fixed,
    };
    d[DISCOUNT].spell = Some(Ability::new(vec![], vec![Effect::LaneW3cD(less)]));
    game(d, 2, 14)
}

#[test]
fn this_turns_discount_lasts_the_turn() {
    let mut g = with_discount(W3cDSpells::InstantOrSorcery, W3cDAmount::Flat(3), false, false);
    assert_eq!(price(&mut g, PLAIN), 5);
    play(&mut g, DISCOUNT);
    assert_eq!(price(&mut g, OGRE), 5, "a creature");
    for _ in 0..2 {
        assert_eq!(price(&mut g, PLAIN), 2);
        play(&mut g, PLAIN);
    }
    main_of(&mut g, 0);
    assert_eq!(price(&mut g, PLAIN), 5, "gone next turn");
}

#[test]
fn the_next_spells_discount_is_used_once() {
    let mut g = with_discount(W3cDSpells::InstantOrSorcery, W3cDAmount::Flat(3), true, false);
    play(&mut g, DISCOUNT);
    play(&mut g, BEAR); // not one
    assert_eq!(price(&mut g, PLAIN), 2);
    play(&mut g, PLAIN);
    leave(&mut g, 0, 14);
    assert_eq!(price(&mut g, PLAIN), 5);
}

#[test]
fn a_fixed_amount_is_counted_as_it_resolves() {
    for fixed in [false, true] {
        let amount = W3cDAmount::Per(W3cDCount::YouControl(W3cDPermanents::ModifiedCreatures), 1);
        let mut g = with_discount(W3cDSpells::Any, amount, true, fixed);
        let (a, b) = (put(&mut g, 0, BEAR), put(&mut g, 0, BEAR));
        g.objects[a.0 as usize].counters = 1;
        play(&mut g, DISCOUNT);
        g.objects[b.0 as usize].counters = 1;
        assert_eq!(price(&mut g, PLAIN), if fixed { 4 } else { 3 });
    }
}

#[test]
fn a_game_without_the_pieces_keeps_them_off() {
    let mut g = game(defs(), 2, 14);
    put(&mut g, 0, SOURCE);
    play(&mut g, PLAIN);
    assert!(!g.w3cd.on);
    assert!(g.w3cd.turn_changes.is_empty());
    assert_eq!(price(&mut g, CARD), 8);
}

/// Every hook lane D has in existing code, with an existing card at it: the same offers and prices
/// with no lane D card in the game (`w3cd.on` false) and with one that has nothing to do with it (the
/// flag on, the card in an opponent's library).
#[test]
fn existing_cards_are_unchanged_at_every_hook() {
    let build = |lane_d: bool| {
        let mut d = defs();
        let mut tax = CardDef::creature("Tax", "{1}{W}", 2, 1, Keywords::FIRST_STRIKE);
        tax.mana_ext.noncreature_spell_tax = 1;
        d.push(tax);
        let mut own = CardDef::spell("Own", "{6}{R}{R}", false, draw());
        own.reduction = Some(bolt_core::Reduction::PerArtifactYouControl);
        d.push(own);
        let mut idle = CardDef::creature("Idle", "{2}", 1, 1, Keywords::NONE);
        idle.mana_ext.w3c_d.spell_costs = vec![W3cDSpellCost::less(W3cDSpells::Any, W3cDAmount::Flat(2))];
        idle.mana_ext.w3c_d.reduction = Some(W3cDAmount::Flat(1));
        d.push(idle);
        let mut g = game(d, 2, 7);
        if lane_d {
            g.add_card(1, DEFS + 2, Zone::Library);
        }
        assert_eq!(g.w3cd.on, lane_d, "set by a lane D card's definition only");
        g
    };
    let (mut a, mut b) = (build(false), build(true));
    for g in [&mut a, &mut b] {
        put(g, 1, OGRE);
        put(g, 0, BEAR);
        put(g, 1, DEFS); // spell_cost's last increases
                         // note_def_gates, spell_cost, the X list, lifted_for_pricing, a targeted spell.
        for def in [PLAIN, OGRE, BLAST, DEFS + 1, ZAP] {
            g.add_card(0, def, Zone::Hand);
        }
    }
    // With the library card added, later objects' numbers are one higher: compare by card.
    let plain = |g: &Game| {
        g.legal_actions()
            .iter()
            .map(|a| {
                let mut s = format!("{a:?}");
                for o in (0..g.objects.len()).rev() {
                    s = s.replace(&format!("ObjId({o})"), &g.objects[o].def.to_string());
                }
                s
            })
            .collect::<Vec<_>>()
    };
    let hand = |g: &Game, def: usize| {
        *g.players[0]
            .hand
            .iter()
            .find(|&&c| g.obj(c).def == def)
            .expect("in hand")
    };
    assert_eq!(plain(&a), plain(&b), "the main phase's offers");
    for (def, paid) in [(PLAIN, 6), (OGRE, 5)] {
        for g in [&a, &b] {
            let c = hand(g, def);
            assert_eq!(price_at(g, 0, c, Action::Cast(c), &[]), paid);
        }
    }
    for x in 0..=5 {
        for g in [&a, &b] {
            let mut h = g.clone();
            act(&mut h, Action::CastX(hand(g, BLAST), x));
            assert_eq!(7 - untapped(&h, 0), 2 + x as usize, "X and Thalia's {{1}}");
        }
    }
    for g in [&mut a, &mut b] {
        let zap = hand(g, ZAP);
        act(g, Action::Cast(zap));
    }
    assert_eq!(plain(&a), plain(&b), "the targets");
    for g in [&mut a, &mut b] {
        let ogre = *g
            .battlefield
            .iter()
            .find(|&&x| g.obj(x).def == OGRE)
            .expect("the Ogre");
        act(g, Action::Target(Target::Object(ogre)));
        assert_eq!(untapped(g, 0), 2, "{{3}}{{R}} and Thalia's {{1}}");
        resolve(g);
        assert_eq!(g.obj(ogre).zone, Zone::Graveyard);
    }
    assert_eq!(plain(&a), plain(&b), "afterwards");
}

#[test]
fn a_reduction_covers_the_last_increases() {
    // CR 601.2f: {4}{R}, {1} more for Thalia, {5} less: {R}.
    let mut d = defs();
    let mut tax = CardDef::creature("Tax", "{1}{W}", 2, 1, Keywords::FIRST_STRIKE);
    tax.mana_ext.noncreature_spell_tax = 1;
    d.push(tax);
    d[SOURCE].mana_ext.w3c_d.spell_costs = vec![W3cDSpellCost::less(W3cDSpells::Any, W3cDAmount::Flat(5))];
    let mut g = game(d, 2, 12);
    put(&mut g, 0, SOURCE);
    assert_eq!(price(&mut g, PLAIN), 1);
    put(&mut g, 1, DEFS);
    assert_eq!(price(&mut g, PLAIN), 1);
    put(&mut g, 1, DEFS);
    assert_eq!(price(&mut g, PLAIN), 2);
}

#[test]
fn a_player_who_attacked_you_during_their_last_turn() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = with_card(W3cDAmount::If(W3cDCond::PlayerAttackedYouLastTurn, 2), n);
        let bear = put(&mut g, q, BEAR);
        assert_eq!(price(&mut g, CARD), 8);
        let attack = |g: &mut Game, at: usize| {
            main_of(g, q);
            while !matches!(g.pending, Pending::DeclareAttackers(_)) {
                act(g, Action::PassPriority);
            }
            act(
                g,
                if n == 2 {
                    Action::Attack(bear)
                } else {
                    Action::AttackPlayer(bear, at)
                },
            );
            act(g, Action::FinishAttacks);
        };
        if n == 4 {
            let mut h = g.clone();
            attack(&mut h, 3);
            main_of(&mut h, 0);
            assert_eq!(price(&mut h, CARD), 8, "someone else was attacked");
        }
        attack(&mut g, 0);
        main_of(&mut g, 0);
        assert_eq!(price(&mut g, CARD), 6, "{n} seats");
        // Their next turn without an attack is their last turn then.
        main_of(&mut g, q);
        main_of(&mut g, 0);
        assert_eq!(price(&mut g, CARD), 8);
    }
}

// ---- Activated abilities ----

/// A game with `SOURCE` having "{4}: Draw a card." (`less` off it) and "{4}: Destroy target
/// creature.", and `BEAR` with the static changes `costs`.
fn with_abilities(less: Option<W3cDAmount>, costs: &[W3cDAbilityCost], n: usize) -> (Game, ObjId) {
    let mut d = defs();
    let four = Activated {
        mana: bolt_core::ManaCost::parse("{4}").expect("cost"),
        ..Activated::default()
    };
    d[SOURCE].activated = vec![
        Activated {
            ability: draw(),
            w3c_d_less: less,
            ..four.clone()
        },
        Activated {
            ability: Ability::new(vec![Filter::CREATURE], vec![Effect::Destroy(0)]),
            ..four
        },
    ];
    d[BEAR].mana_ext.w3c_d.ability_costs = costs.to_vec();
    let mut g = game(d, n, 12);
    let s = put(&mut g, 0, SOURCE);
    (g, s)
}

/// What player `p` pays for ability `k` of `s`, checking it's offered with exactly that mana and not
/// with one less.
fn ability_price(g: &Game, p: usize, s: ObjId, k: usize, targets: &[ObjId]) -> usize {
    let mut h = g.clone();
    let before = untapped(&h, p);
    act(&mut h, Action::Activate(s, k));
    for &t in targets {
        act(&mut h, Action::Target(Target::Object(t)));
    }
    assert_eq!(h.items.len(), 1);
    let n = before - untapped(&h, p);
    if targets.is_empty() {
        for (k2, legal) in [(Some(n), true), (n.checked_sub(1), false)] {
            let Some(k2) = k2 else { continue };
            let mut h = g.clone();
            leave(&mut h, p, k2);
            assert_eq!(
                h.legal_actions().contains(&Action::Activate(s, k)),
                legal,
                "{k2} lands"
            );
        }
    }
    n
}

#[test]
fn an_ability_can_cost_less_by_itself() {
    let amount = W3cDAmount::If(W3cDCond::CreatureWithPower(5), 3);
    let (mut g, s) = with_abilities(Some(amount), &[], 2);
    assert_eq!(ability_price(&g, 0, s, 0, &[]), 4);
    put(&mut g, 1, OGRE); // not yours
    assert_eq!(ability_price(&g, 0, s, 0, &[]), 4);
    let ogre = put(&mut g, 0, OGRE);
    assert_eq!(ability_price(&g, 0, s, 0, &[]), 1);
    assert_eq!(
        ability_price(&g, 0, s, 1, &[ogre]),
        4,
        "its other ability doesn't"
    );
}

#[test]
fn a_permanent_changes_what_abilities_cost() {
    for n in [2, 4] {
        let q = far(n);
        let tax = W3cDAbilityCost::more(W3cDWhose::Opponents, W3cDAbilities::NonMana, 2);
        let (mut g, s) = with_abilities(None, &[tax], n);
        assert_eq!(ability_price(&g, 0, s, 0, &[]), 4);
        put(&mut g, q, BEAR);
        assert_eq!(ability_price(&g, 0, s, 0, &[]), 6, "{n} seats");
        // Not its controller's own.
        let theirs = put(&mut g, q, SOURCE);
        main_of(&mut g, q);
        assert_eq!(ability_price(&g, q, theirs, 0, &[]), 4);
    }
}

#[test]
fn a_floor_of_one_mana_is_kept_only_by_its_own_reduction() {
    let floor = W3cDAbilityCost {
        keeps_one: true,
        ..W3cDAbilityCost::less(W3cDAbilities::NonMana, W3cDAmount::Flat(9))
    };
    let (mut g, s) = with_abilities(None, &[floor], 2);
    put(&mut g, 0, BEAR);
    assert_eq!(ability_price(&g, 0, s, 0, &[]), 1);
    // CR 601.2f: the player picks the order, so the other reduction takes the last mana.
    let (mut g, s) = with_abilities(Some(W3cDAmount::Flat(1)), &[floor], 2);
    put(&mut g, 0, BEAR);
    assert_eq!(ability_price(&g, 0, s, 0, &[]), 0);
}

#[test]
fn an_ability_taxed_for_its_target_offers_only_payable_targets() {
    for n in [2, 4] {
        let q = far(n);
        let tax = W3cDAbilityCost::more(W3cDWhose::Opponents, W3cDAbilities::TargetsYour("Guard"), 2);
        let mut d = defs();
        d[OGRE].subtypes = vec!["Guard".into()];
        d[BEAR].mana_ext.w3c_d.ability_costs = vec![tax];
        d[SOURCE].activated = vec![Activated {
            mana: bolt_core::ManaCost::parse("{4}").expect("cost"),
            ability: Ability::new(vec![Filter::CREATURE], vec![Effect::Destroy(0)]),
            ..Activated::default()
        }];
        let mut g = game(d, n, 12);
        let s = put(&mut g, 0, SOURCE);
        put(&mut g, q, BEAR);
        let guard = put(&mut g, q, OGRE);
        let other = put(&mut g, 1, BIRD);
        assert_eq!(ability_price(&g, 0, s, 0, &[guard]), 6);
        assert_eq!(ability_price(&g, 0, s, 0, &[other]), 4);
        leave(&mut g, 0, 5);
        act(&mut g, Action::Activate(s, 0));
        let offered = |t: ObjId| g.legal_actions().contains(&Action::Target(Target::Object(t)));
        assert!(!offered(guard) && offered(other), "{n} seats");
    }
}

#[test]
fn existing_abilities_are_unchanged_at_the_ability_hooks() {
    let build = |lane_d: bool| {
        let mut d = defs();
        d[SOURCE].activated = vec![Activated {
            mana: bolt_core::ManaCost::parse("{4}").expect("cost"),
            ability: Ability::new(vec![Filter::CREATURE], vec![Effect::Destroy(0)]),
            ..Activated::default()
        }];
        let mut walker = CardDef::creature("Walker", "{3}", 0, 0, Keywords::NONE);
        walker.types.creature = false;
        walker.types.planeswalker = true;
        walker.loyalty = Some(3);
        walker.loyalty_abilities = vec![(1, draw())];
        d.push(walker);
        let mut idle = CardDef::creature("Idle", "{2}", 1, 1, Keywords::NONE);
        idle.mana_ext.w3c_d.ability_costs = vec![W3cDAbilityCost::more(
            W3cDWhose::Anyone,
            W3cDAbilities::NonMana,
            2,
        )];
        d.push(idle);
        let mut g = game(d, 2, 7);
        let s = put(&mut g, 0, SOURCE);
        let w = put(&mut g, 0, DEFS);
        g.objects[w.0 as usize].loyalty = 3;
        let ogre = put(&mut g, 1, OGRE);
        if lane_d {
            g.add_card(1, DEFS + 1, Zone::Library); // last, so every other number is the same
        }
        assert_eq!(g.w3cd.abilities, lane_d, "set by a lane D card's definition only");
        (g, s, w, ogre)
    };
    let (mut a, s, w, ogre) = build(false);
    let (mut b, ..) = build(true);
    let same = |a: &Game, b: &Game| {
        assert_eq!(a.legal_actions(), b.legal_actions());
        assert_eq!(untapped(a, 0), untapped(b, 0));
    };
    same(&a, &b);
    let steps = [Action::Activate(s, 0), Action::Target(Target::Object(ogre))];
    for step in steps {
        for g in [&mut a, &mut b] {
            act(g, step);
        }
        same(&a, &b);
    }
    assert_eq!(untapped(&a, 0), 3, "{{4}} was paid");
    for g in [&mut a, &mut b] {
        resolve(g);
        let plus = g
            .legal_actions()
            .into_iter()
            .find(|x| matches!(x, Action::Loyalty(i, _) if *i == w));
        act(g, plus.expect("the loyalty ability"));
        assert_eq!(g.obj(w).loyalty, 4);
        assert_eq!(untapped(g, 0), 3, "no tax");
    }
    same(&a, &b);
}

// ---- Alternative costs ----

#[test]
fn an_alternative_cost_only_while_its_condition_holds() {
    let mut d = defs();
    d[CARD].alt_cost = Some((bolt_core::ManaCost::parse("{R}").expect("cost"), 0));
    d[CARD].mana_ext.w3c_d.alt_if = Some(W3cDCond::CreatureWithPower(5));
    let mut g = game(d, 2, 12);
    let c = g.add_card(0, CARD, Zone::Hand);
    let alt = Action::CastAlternative(c);
    assert!(!g.legal_actions().contains(&alt));
    assert_eq!(price_at(&g, 0, c, Action::Cast(c), &[]), 8);
    put(&mut g, 1, OGRE); // not yours
    assert!(!g.legal_actions().contains(&alt));
    put(&mut g, 0, OGRE);
    assert_eq!(price_at(&g, 0, c, alt, &[]), 1);
    assert_eq!(
        price_at(&g, 0, c, Action::Cast(c), &[]),
        8,
        "the player may still pay the mana cost"
    );
    act(&mut g, alt);
    resolve(&mut g);
    assert_eq!(
        (g.players[0].life, g.players[1].life),
        (40, 40),
        "no life is paid"
    );
}

#[test]
fn an_alternative_cost_can_be_a_sacrifice() {
    let mut d = defs();
    d[OGRE].subtypes = vec!["Guard".into()];
    d[CARD].alt_cost = Some((bolt_core::ManaCost::default(), 0));
    d[CARD].mana_ext.w3c_d.alt_sacrifice = Some("Guard");
    let mut g = game(d, 2, 12);
    let c = g.add_card(0, CARD, Zone::Hand);
    let (a, b) = (put(&mut g, 0, OGRE), put(&mut g, 0, OGRE));
    let theirs = put(&mut g, 1, OGRE);
    let bear = put(&mut g, 0, BEAR);
    leave(&mut g, 0, 0);
    let l = g.legal_actions();
    assert!(l.contains(&Action::CastWith(c, a)) && l.contains(&Action::CastWith(c, b)));
    assert!(!l.contains(&Action::CastWith(c, theirs)) && !l.contains(&Action::CastWith(c, bear)));
    assert!(!l.contains(&Action::CastAlternative(c)) && !l.contains(&Action::Cast(c)));
    act(&mut g, Action::CastWith(c, b));
    assert_eq!(
        (g.obj(a).zone, g.obj(b).zone),
        (Zone::Battlefield, Zone::Graveyard)
    );
    resolve(&mut g);
    assert_eq!(
        (g.players[0].life, g.players[1].life),
        (40, 40),
        "no life is paid"
    );
}

#[test]
fn existing_alternative_costs_are_unchanged_at_the_hooks() {
    let build = |lane_d: bool| {
        let mut d = defs();
        d[CARD].alt_cost = Some((bolt_core::ManaCost::parse("{R}").expect("cost"), 0));
        d[PLAIN].extra_cost = Some(bolt_core::ExtraCost::SacrificeCreature);
        let mut idle = CardDef::spell("Idle", "{2}", false, draw());
        idle.alt_cost = Some((bolt_core::ManaCost::default(), 0));
        idle.mana_ext.w3c_d.alt_if = Some(W3cDCond::YourTurn);
        idle.mana_ext.w3c_d.alt_sacrifice = Some("Guard");
        d.push(idle);
        let mut g = game(d, 2, 7);
        let own = g.add_card(0, CARD, Zone::Hand);
        let with = g.add_card(0, PLAIN, Zone::Hand);
        let bear = put(&mut g, 0, BEAR);
        if lane_d {
            g.add_card(1, DEFS, Zone::Library); // last, so every other number is the same
        }
        assert_eq!(g.w3cd.alts, lane_d, "set by a lane D card's definition only");
        (g, own, with, bear)
    };
    let (a, own, with, bear) = build(false);
    let (b, ..) = build(true);
    assert_eq!(a.legal_actions(), b.legal_actions());
    for (action, paid) in [
        (Action::CastAlternative(own), 1),
        (Action::CastWith(with, bear), 5),
    ] {
        for g in [&a, &b] {
            let mut h = g.clone();
            act(&mut h, action);
            assert_eq!(7 - untapped(&h, 0), paid);
            assert_eq!(h.obj(bear).zone == Zone::Graveyard, paid == 5);
            assert_eq!(h.players[0].life, 40);
        }
    }
}

// ---- Costs that depend on several targets ----

/// What `card` costs player 0 with every combination of targets there is, cheapest first, found by
/// casting it with all the mana there is.
fn every_price(g: &Game, card: ObjId) -> Vec<usize> {
    fn go(h: Game, card: ObjId, lands: usize, out: &mut Vec<usize>) {
        if h.pending != Pending::ChooseTarget(0) {
            assert_eq!(h.obj(card).zone, Zone::Stack);
            out.push(lands - untapped(&h, 0));
            return;
        }
        for a in h.legal_actions() {
            let mut next = h.clone();
            act(&mut next, a);
            go(next, card, lands, out);
        }
    }
    let mut h = g.clone();
    let lands = h.permanents(0).filter(|&x| h.def_of(x).types.land).count();
    leave(&mut h, 0, lands);
    let mut out = Vec::new();
    if h.legal_actions().contains(&Action::Cast(card)) {
        act(&mut h, Action::Cast(card));
        go(h, card, lands, &mut out);
    }
    out.sort();
    out
}

#[test]
fn no_payable_combination_of_targets_is_hidden() {
    use bolt_core::effect::Controller;
    let of = |controller| Filter {
        controller,
        ..Filter::CREATURE
    };
    let (any, you, them) = (Filter::CREATURE, of(Controller::You), of(Controller::Opponent));
    let mut seen = std::collections::BTreeSet::new();
    for (slots, min) in [
        (vec![them, you], 0), // the discount only comes with the second, optional target
        (vec![them, you], 2),
        (vec![you, them], 1),
        (vec![any, any, you], 0),
        (vec![any, any, any], 3),
        (vec![them, them, any], 1),
    ] {
        for (discounts, guards, plain) in [(1, 0, 1), (2, 1, 0), (1, 2, 1), (0, 2, 1), (0, 3, 0)] {
            let mut d = defs();
            let effects = (0..slots.len() as u8).map(Effect::Destroy).collect();
            let mut spell = Ability::new(slots.clone(), effects);
            spell.min_targets = Some(min);
            d[CARD] = CardDef::spell("Card", "{6}{R}{R}", true, spell);
            // Yours: "Spells you cast that target this creature cost {2} less"; theirs: {3} more for a
            // Guard they control.
            d[SOURCE].mana_ext.w3c_d.spell_costs = vec![W3cDSpellCost::less(
                W3cDSpells::TargetsSource,
                W3cDAmount::Flat(2),
            )];
            d[OGRE].subtypes = vec!["Guard".into()];
            d[BIRD].mana_ext.w3c_d.spell_costs = vec![W3cDSpellCost::opponents_more(
                W3cDSpells::TargetsYour("Guard"),
                W3cDAmount::Flat(3),
            )];
            let mut g = game(d, 4, 12);
            for _ in 0..discounts {
                put(&mut g, 0, SOURCE);
            }
            put(&mut g, 2, BIRD);
            for i in 0..guards {
                put(&mut g, 2, OGRE);
                if i > 0 {
                    put(&mut g, 0, OGRE);
                }
            }
            for _ in 0..plain {
                put(&mut g, 3, BEAR);
            }
            let c = g.add_card(0, CARD, Zone::Hand);
            let prices = every_price(&g, c);
            for lands in 0..=12 {
                let mut h = g.clone();
                leave(&mut h, 0, lands);
                let castable = h.legal_actions().contains(&Action::Cast(c));
                let cheapest = prices.first().is_some_and(|&n| n <= lands);
                assert_eq!(castable, cheapest, "{lands} lands, {prices:?}, {slots:?}");
                if castable {
                    // Every whole combination that can be paid for is still there, and only those.
                    let mut left = Vec::new();
                    walk(&h, c, &mut left);
                    left.sort();
                    let want: Vec<usize> = prices.iter().copied().filter(|&n| n <= lands).collect();
                    assert_eq!(left, want, "{lands} lands, {slots:?}");
                }
            }
            seen.extend(prices);
        }
    }
    assert!(seen.len() >= 4, "{seen:?}");
}

/// Like `every_price`, with only the lands `g` has untapped.
fn walk(g: &Game, card: ObjId, out: &mut Vec<usize>) {
    fn go(h: Game, before: usize, out: &mut Vec<usize>) {
        if h.pending != Pending::ChooseTarget(0) {
            out.push(before - untapped(&h, 0));
            return;
        }
        let l = h.legal_actions();
        assert!(!l.is_empty(), "stuck choosing targets");
        for a in l {
            let mut next = h.clone();
            act(&mut next, a);
            go(next, before, out);
        }
    }
    let mut h = g.clone();
    let before = untapped(&h, 0);
    act(&mut h, Action::Cast(card));
    go(h, before, out);
}

#[test]
fn x_counts_the_discount_a_target_gives() {
    let mut d = defs();
    d[SOURCE].mana_ext.w3c_d.spell_costs = vec![W3cDSpellCost::less(
        W3cDSpells::TargetsSource,
        W3cDAmount::Flat(2),
    )];
    d[BLAST].spell = Some(Ability::new(vec![Filter::CREATURE], vec![Effect::Destroy(0)]));
    let mut g = game(d, 2, 4);
    let c = g.add_card(0, BLAST, Zone::Hand);
    let bear = put(&mut g, 1, BEAR);
    let top = |g: &Game| {
        g.legal_actions()
            .into_iter()
            .filter_map(|a| match a {
                Action::CastX(x, n) if x == c => Some(n),
                _ => None,
            })
            .max()
    };
    assert_eq!(top(&g), Some(3));
    let s = put(&mut g, 0, SOURCE);
    assert_eq!(top(&g), Some(5), "{{5}}{{R}} less {{2}}");
    act(&mut g, Action::CastX(c, 5));
    assert_eq!(
        g.legal_actions(),
        vec![Action::Target(Target::Object(s))],
        "not {bear:?}"
    );
    act(&mut g, Action::Target(Target::Object(s)));
    assert_eq!(untapped(&g, 0), 0);
}

// ---- The older reductions and the taxes added last ----

/// Player 0's price for a {1}{R} sorcery, or what `with` makes of it, with four creatures and an
/// opponent's "Noncreature spells cost {1} more to cast."
fn taxed(with: impl Fn(&mut Vec<CardDef>), ready: impl Fn(&mut Game, ObjId)) -> usize {
    let mut d = defs();
    d[CARD] = CardDef::spell("Card", "{1}{R}", false, draw());
    d[CARD].colors[3] = true;
    let mut tax = CardDef::creature("Tax", "{1}{W}", 2, 1, Keywords::FIRST_STRIKE);
    tax.mana_ext.noncreature_spell_tax = 1;
    d.push(tax);
    with(&mut d);
    let mut g = game(d, 2, 12);
    put(&mut g, 1, DEFS);
    for _ in 0..4 {
        put(&mut g, 0, BEAR);
    }
    let c = g.add_card(0, CARD, Zone::Hand);
    ready(&mut g, c);
    price_at(&g, 0, c, Action::Cast(c), &[])
}

#[test]
fn older_reductions_cover_the_last_increases() {
    use bolt_core::Reduction;
    // CR 601.2f: {1}{R}, {1} more, {4} less: {R}, for every kind of older reduction.
    assert_eq!(taxed(|_| {}, |_, _| {}), 3, "no reduction");
    let own = |d: &mut Vec<CardDef>| d[CARD].reduction = Some(Reduction::PerCreatureYouControl);
    assert_eq!(taxed(own, |_, _| {}), 1, "the card's own");
    assert_eq!(taxed(|d| d[BEAR].spell_discount = 1, |_, _| {}), 1, "permanents'");
    assert_eq!(
        taxed(|d| d[BEAR].red_spell_discount = 1, |_, _| {}),
        1,
        "by color"
    );
    // A colored cost that any mana pays is still not generic mana to take off (CR 118.7a).
    let any = |g: &mut Game, c: ObjId| g.objects[c.0 as usize].any_color_mana = true;
    assert_eq!(taxed(own, any), 1, "mana of any color");
    // Two less than the tax and the generic mana: exactly what's left.
    let one = |d: &mut Vec<CardDef>| d[CARD].reduction = Some(Reduction::IfYouControl("Guard".into(), 1));
    let guard = |g: &mut Game, _: ObjId| {
        put(g, 0, OGRE);
    };
    let one_guard = |d: &mut Vec<CardDef>| {
        one(d);
        d[OGRE].subtypes = vec!["Guard".into()];
    };
    assert_eq!(taxed(one_guard, guard), 2);
}

#[test]
fn delve_pays_for_the_last_increases() {
    // {3}{R} with delve and {1} more: four cards exiled pay all the generic mana.
    let mut d = defs();
    d[CARD] = CardDef::spell("Card", "{3}{R}", false, draw());
    d[CARD].mana_ext.delve = true;
    let mut tax = CardDef::creature("Tax", "{1}{W}", 2, 1, Keywords::FIRST_STRIKE);
    tax.mana_ext.noncreature_spell_tax = 1;
    d.push(tax);
    let mut g = game(d, 2, 12);
    put(&mut g, 1, DEFS);
    for _ in 0..6 {
        g.add_card(0, BEAR, Zone::Graveyard);
    }
    let c = g.add_card(0, CARD, Zone::Hand);
    act(&mut g, Action::Cast(c));
    assert!(
        g.legal_actions().contains(&Action::Amount(4)) && !g.legal_actions().contains(&Action::Amount(5))
    );
    act(&mut g, Action::Amount(4));
    // Which four of the six is the player's choice (game/w3c_p.rs).
    for left in (3..=6).rev() {
        let picks: Vec<Action> = g
            .legal_actions()
            .into_iter()
            .filter(|a| matches!(a, Action::Pick(_)))
            .collect();
        assert_eq!(picks.len(), left);
        act(&mut g, picks[0]);
    }
    assert_eq!(12 - untapped(&g, 0), 1);
    assert_eq!(g.players[0].graveyard.len(), 2);
}
