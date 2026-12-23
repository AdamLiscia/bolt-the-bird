//! Cards push 4, core lane actcost: unusual activation costs and payments on resolution
//! (game/w4c_actcost.rs), and that games without the lane's cards play exactly as before.

use std::sync::Arc;

use bolt_core::{
    Ability, Action, Activated, CardDef, Color, Decision, Effect, Filter, Game, Keywords, LpPbWhy, ManaCost,
    ManaSource, ObjId, Pending, Recipient, Step, Target, Trigger, W4cActcostAsk, W4cActcostCost,
    W4cActcostEffect, W4cActcostPart, W4cActcostPrice, W4cActcostThen, W4cActcostVerb, W4cActcostWhat, When,
    Who, Zone,
};

const FOREST: usize = 0;
const BEAR: usize = 1; // 2/2
const ROCK: usize = 2; // artifact, no abilities
const GEM: usize = 3; // artifact, {T}, sacrifice: one mana of any color
const PLAIN: usize = 4; // artifact with ordinary abilities of every kind the hooks sit next to
const LANE: usize = 5; // the same artifact, with a lane cost it can never pay
const SHOCK: usize = 6;
const LIFER: usize = 7; // Ward—Pay 2 life
const TITHER: usize = 8; // Ward—Sacrifice a permanent
const FIRST: usize = 9; // the test's own card

const DRAW: Effect = Effect::Draw { who: Who::You, n: 1 };

fn activated(cost: &str, tap: bool, effects: Vec<Effect>) -> Activated {
    Activated {
        mana: ManaCost::parse(cost).unwrap(),
        tap,
        ability: Ability::new(vec![], effects),
        ..Activated::default()
    }
}

fn artifact(name: &str) -> CardDef {
    let mut d = CardDef::creature(name, "{1}", 0, 3, Keywords::NONE);
    d.types.creature = false;
    d.types.artifact = true;
    d
}

/// Abilities whose activation passes the lane's hooks without using them.
fn ordinary(name: &str) -> CardDef {
    let mut d = artifact(name);
    d.activated.push(activated(
        "{1}",
        false,
        vec![Effect::GainLife { who: Who::You, n: 1 }],
    ));
    d.activated.push(Activated {
        sacrifice_creature: true,
        ..activated("{1}", false, vec![DRAW])
    });
    d.activated.push(Activated {
        discard_cards: 2,
        ..activated("", true, vec![DRAW])
    });
    d.activated.push(Activated {
        mana: ManaCost::parse("{X}").unwrap(),
        ability: Ability::new(
            vec![Filter::ANY],
            vec![Effect::DamageX {
                to: Recipient::Target(0),
            }],
        ),
        ..Activated::default()
    });
    d.activated.push(activated(
        "",
        false,
        vec![Effect::GainLife { who: Who::You, n: 0 }],
    ));
    d
}

fn defs(extra: Vec<CardDef>) -> Arc<Vec<CardDef>> {
    let mut gem = artifact("Gem");
    gem.mana = Some(ManaSource::of(&Color::ALL));
    gem.sac_for_mana = true;
    let mut lane = ordinary("Plain");
    lane.lp_pb.w4c_actcost.ward_sacrifice_min_mv = 1; // no ward to go with it
    let hit = Effect::Damage {
        amount: 2,
        kicked: None,
        to: Recipient::Target(0),
    };
    let shock = CardDef::spell("Shock", "{G}", true, Ability::new(vec![Filter::ANY], vec![hit]));
    let mut lifer = CardDef::creature("Lifer", "{G}", 2, 3, Keywords::NONE);
    lifer.ward_life = Some(2);
    let mut tither = CardDef::creature("Tither", "{G}", 2, 3, Keywords::NONE);
    tither.ward_sacrifice = 1;
    let mut v = vec![
        CardDef::basic_land("Forest", Color::Green),
        CardDef::creature("Bear", "{1}{G}", 2, 2, Keywords::NONE),
        artifact("Rock"),
        gem,
        ordinary("Plain"),
        lane,
        shock,
        lifer,
        tither,
    ];
    v.extend(extra);
    Arc::new(v)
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

fn start(g: &mut Game) {
    g.auto_pass = false;
    for p in 0..2 {
        for _ in 0..12 {
            g.add_card(p, BEAR, Zone::Library);
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(g, Action::PassPriority);
    }
}

/// Player 0's main phase with the test's card and this many Forests.
fn table(card: CardDef, forests: usize) -> (Game, ObjId) {
    let mut g = Game::empty(defs(vec![card]), 1, 0);
    let id = put(&mut g, 0, FIRST);
    for _ in 0..forests {
        put(&mut g, 0, FOREST);
    }
    start(&mut g);
    (g, id)
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.objects[id.0 as usize].zone
}

fn tapped(g: &Game, id: ObjId) -> bool {
    g.objects[id.0 as usize].tapped
}

/// The objects named by the offered activations of `id`.
fn firsts(g: &Game, id: ObjId) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::ActivateWith(i, _, x) if i == id => Some(x),
            _ => None,
        })
        .collect()
}

fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

fn costs(cost: &str, tap: bool, c: W4cActcostCost) -> CardDef {
    let mut d = artifact("Test");
    d.activated.push(Activated {
        w4c_actcost: c,
        ..activated(cost, tap, vec![DRAW])
    });
    d
}

fn parts(parts: &'static [W4cActcostPart]) -> W4cActcostCost {
    W4cActcostCost {
        parts,
        ..W4cActcostCost::default()
    }
}

/// The hooks: a game with a lane card in it (`on`) offers the same actions in the same order, and
/// ends up in the same place, as one with an ordinary card in its place: mana, sacrifice, discard
/// (`Decision::PayWithObjects`) and {X} costs, free abilities and both wards.
#[test]
fn ordinary_cards_play_the_same_with_the_hooks_on() {
    for seed in 0..12u64 {
        let mut games: Vec<Game> = [PLAIN, LANE]
            .into_iter()
            .map(|def| {
                let mut g = Game::empty(defs(vec![]), 1, 0);
                g.add_card(0, def, Zone::Exile);
                for p in 0..2 {
                    for d in [PLAIN, GEM, ROCK, BEAR, LIFER, TITHER, FOREST, FOREST, FOREST] {
                        put(&mut g, p, d);
                    }
                    for d in [SHOCK, SHOCK, SHOCK, BEAR] {
                        g.add_card(p, d, Zone::Hand);
                    }
                }
                start(&mut g);
                g
            })
            .collect();
        assert!(!games[0].w4ca.on && games[1].w4ca.on);
        let mut x = seed * 7919 + 1;
        for step in 0..600 {
            if games[0].pending == Pending::GameOver {
                break;
            }
            let legal = games[0].legal_actions();
            assert_eq!(legal, games[1].legal_actions(), "seed {seed}, step {step}");
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let a = legal[(x >> 33) as usize % legal.len()];
            for g in &mut games {
                act(g, a);
            }
        }
        assert_eq!(games[0].pending, games[1].pending);
        for p in 0..2 {
            assert_eq!(games[0].players[p].life, games[1].players[p].life);
            assert_eq!(games[0].players[p].hand, games[1].players[p].hand);
            assert_eq!(games[0].players[p].graveyard, games[1].players[p].graveyard);
        }
    }
}

/// "{1}, Sacrifice two artifacts": CR 118.3, all of it or nothing. The Gem may be sacrificed, but
/// then it can't also have made the mana by being sacrificed.
#[test]
fn two_sacrifices_are_different_objects_and_keep_the_mana_payable() {
    const PARTS: &[W4cActcostPart] = &[W4cActcostPart {
        n: 2,
        more: 0,
        ways: &[(W4cActcostVerb::Sacrifice, W4cActcostWhat::ARTIFACT)],
    }];
    let (mut g, id) = table(costs("{1}", false, parts(PARTS)), 0);
    let gem = put(&mut g, 0, GEM);
    assert!(
        firsts(&g, id).is_empty(),
        "the Gem is needed for the mana: one artifact is left"
    );
    let rock = put(&mut g, 0, ROCK);
    assert_eq!(
        firsts(&g, id),
        vec![id, rock],
        "the Gem pays {{1}}, the other two are sacrificed"
    );
    act(&mut g, Action::ActivateWith(id, 0, rock));
    assert_eq!(picks(&g), vec![id]);
    // Declining costs nothing.
    act(&mut g, Action::No);
    assert_eq!(
        (zone(&g, rock), zone(&g, gem)),
        (Zone::Battlefield, Zone::Battlefield)
    );
    let hand = g.players[0].hand.len();
    act(&mut g, Action::ActivateWith(id, 0, rock));
    act(&mut g, Action::Pick(id));
    for x in [id, rock, gem] {
        assert_eq!(zone(&g, x), Zone::Graveyard);
    }
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.players[0].hand.len(), hand + 1);
}

/// "Sacrifice a creature and an artifact": an object both parts could use goes where it's needed,
/// and is never both.
#[test]
fn one_object_never_pays_two_parts() {
    const PARTS: &[W4cActcostPart] = &[
        W4cActcostPart {
            n: 1,
            more: 0,
            ways: &[(W4cActcostVerb::Sacrifice, W4cActcostWhat::CREATURE)],
        },
        W4cActcostPart {
            n: 1,
            more: 0,
            ways: &[(
                W4cActcostVerb::Sacrifice,
                W4cActcostWhat {
                    other: true,
                    ..W4cActcostWhat::ARTIFACT
                },
            )],
        },
    ];
    let mut golem = artifact("Golem");
    golem.types.creature = true;
    let mut g = Game::empty(defs(vec![costs("", false, parts(PARTS)), golem]), 1, 0);
    let id = put(&mut g, 0, FIRST);
    let golem = put(&mut g, 0, FIRST + 1);
    start(&mut g);
    assert!(firsts(&g, id).is_empty(), "the Golem can't be both");
    let bear = put(&mut g, 0, BEAR);
    assert_eq!(firsts(&g, id), vec![bear], "the Golem has to be the artifact");
    act(&mut g, Action::ActivateWith(id, 0, bear));
    act(&mut g, Action::Pick(golem));
    assert_eq!(
        (zone(&g, bear), zone(&g, golem)),
        (Zone::Graveyard, Zone::Graveyard)
    );
}

/// "Tap an untapped creature you control or return a land you control": either way pays, a tapped
/// creature doesn't, and a creature tapped for the cost makes no mana for it.
#[test]
fn a_part_can_be_paid_in_either_way() {
    const PARTS: &[W4cActcostPart] = &[W4cActcostPart {
        n: 1,
        more: 0,
        ways: &[
            (W4cActcostVerb::Tap, W4cActcostWhat::CREATURE),
            (W4cActcostVerb::ReturnToHand, W4cActcostWhat::LAND),
        ],
    }];
    let (mut g, id) = table(costs("{1}", false, parts(PARTS)), 1);
    let land = g.permanents(0).find(|&x| x != id).unwrap();
    let bear = put(&mut g, 0, BEAR);
    let offered = firsts(&g, id);
    assert!(offered.contains(&bear) && offered.contains(&land), "{offered:?}");
    let mut h = g.clone();
    act(&mut g, Action::ActivateWith(id, 0, bear));
    assert!(tapped(&g, bear) && tapped(&g, land));
    // The land is tapped for {1}, then returned (CR 601.2g).
    act(&mut h, Action::ActivateWith(id, 0, land));
    assert!(!tapped(&h, bear));
    assert_eq!(zone(&h, land), Zone::Hand);
}

/// "{T}, Untap a tapped creature you control": the source's own {T} counts, and a stun counter
/// removed instead still pays (CR 118.11).
#[test]
fn untapping_is_a_cost() {
    const PARTS: &[W4cActcostPart] = &[W4cActcostPart {
        n: 1,
        more: 0,
        ways: &[(
            W4cActcostVerb::Untap,
            W4cActcostWhat {
                tapped: true,
                ..W4cActcostWhat::CREATURE
            },
        )],
    }];
    let (mut g, id) = table(costs("", true, parts(PARTS)), 0);
    let bear = put(&mut g, 0, BEAR);
    assert!(firsts(&g, id).is_empty(), "nothing is tapped");
    g.objects[bear.0 as usize].tapped = true;
    g.objects[bear.0 as usize].stun = 1;
    let mut h = g.clone();
    h.objects[bear.0 as usize].stun = 0;
    for (g, stays) in [(&mut g, true), (&mut h, false)] {
        assert_eq!(firsts(g, id), vec![bear]);
        act(g, Action::ActivateWith(id, 0, bear));
        assert_eq!(tapped(g, bear), stays);
        assert_eq!(g.objects[bear.0 as usize].stun, 0);
        assert!(tapped(g, id));
    }
}

/// "Remove two +1/+1 counters from among creatures you control".
#[test]
fn counters_come_off_the_same_creature_twice() {
    const PARTS: &[W4cActcostPart] = &[W4cActcostPart {
        n: 2,
        more: 0,
        ways: &[(W4cActcostVerb::TakePlusCounter, W4cActcostWhat::CREATURE)],
    }];
    let (mut g, id) = table(costs("", false, parts(PARTS)), 0);
    let bear = put(&mut g, 0, BEAR);
    g.objects[bear.0 as usize].counters = 1;
    assert!(firsts(&g, id).is_empty());
    g.objects[bear.0 as usize].counters = 3;
    act(&mut g, Action::ActivateWith(id, 0, bear));
    act(&mut g, Action::Pick(bear));
    assert_eq!(g.objects[bear.0 as usize].counters, 1);
}

/// What the source does to itself: a mill it can't pay (CR 701.17b), exert, a stun counter, and
/// going to the bottom of the library from the graveyard.
#[test]
fn the_source_pays_with_itself() {
    let c = W4cActcostCost {
        mill: 2,
        exert_self: true,
        stun_self: true,
        ..W4cActcostCost::default()
    };
    let (mut g, id) = table(costs("", true, c), 0);
    let mut h = g.clone();
    h.players[0].library.truncate(1);
    assert!(
        !h.legal_actions().contains(&Action::Activate(id, 0)),
        "one card can't be two"
    );
    act(&mut g, Action::Activate(id, 0));
    assert_eq!(g.players[0].graveyard.len(), 2);
    let o = &g.objects[id.0 as usize];
    assert!(o.tapped && o.skip_untap && o.stun == 1);

    let c = W4cActcostCost {
        bottom_self: true,
        ..W4cActcostCost::default()
    };
    let mut d = costs("", false, c);
    d.activated[0].from_graveyard = true;
    let (mut g, _) = table(d, 0);
    let id = g.add_card(0, FIRST, Zone::Graveyard);
    act(&mut g, Action::Activate(id, 0));
    assert_eq!(g.players[0].library.first(), Some(&id));
}

/// Waterbend {3} (CR 701.67): each untapped artifact or creature pays {1}, a summoning-sick one
/// too, mana the rest.
#[test]
fn waterbend_takes_any_mix_of_helpers_and_mana() {
    let c = W4cActcostCost {
        waterbend: 3,
        ..W4cActcostCost::default()
    };
    let (mut g, id) = table(costs("", false, c), 1);
    assert!(
        !g.legal_actions().contains(&Action::Activate(id, 0)),
        "the source and one Forest: {{2}}"
    );
    let bear = g.add_card(0, BEAR, Zone::Battlefield); // summoning sick
    let theirs = put(&mut g, 1, BEAR);
    act(&mut g, Action::Activate(id, 0));
    let offered = picks(&g);
    assert!(offered.contains(&bear) && offered.contains(&id) && !offered.contains(&theirs));
    assert!(
        !g.legal_actions().contains(&Action::Yes),
        "one Forest can't pay {{3}}"
    );
    act(&mut g, Action::Pick(bear));
    act(&mut g, Action::Pick(id));
    assert!(g.legal_actions().contains(&Action::Yes) || g.items.len() == 1);
    if g.items.is_empty() {
        act(&mut g, Action::Yes);
    }
    assert!(g.permanents(0).all(|x| tapped(&g, x)));
    assert_eq!(g.items.len(), 1);
}

const PRICE: W4cActcostPrice = W4cActcostPrice {
    mana: W4cActcostPrice::mana(1, [0; 5]),
    life: 2,
    parts: &[W4cActcostPart {
        n: 1,
        more: 1,
        ways: &[(W4cActcostVerb::Sacrifice, W4cActcostWhat::CREATURE)],
    }],
    ..W4cActcostPrice::FREE
};
const OTHERWISE: &[Effect] = &[Effect::GainLife { who: Who::You, n: 5 }];

fn payer(then: W4cActcostThen) -> CardDef {
    let mut d = artifact("Payer");
    let pay = Effect::LaneW4cActcost(W4cActcostEffect::MayPay {
        price: &PRICE,
        then,
        otherwise: OTHERWISE,
    });
    d.activated.push(activated("", false, vec![pay, DRAW]));
    for n in [10, 20] {
        d.triggers.push(Trigger {
            when: When::Never,
            ability: Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n }]),
        });
    }
    d
}

fn resolve(g: &mut Game) {
    while !g.items.is_empty() && matches!(g.pending, Pending::Priority(_)) {
        act(g, Action::PassPriority);
    }
}

/// "You may pay {1}, 2 life and sacrifice up to two creatures": all of it or none, asked as the
/// ability resolves (CR 608.2d), and not asked when it can't be paid.
#[test]
fn a_payment_on_resolution_is_all_or_nothing() {
    let (mut g, id) = table(payer(W4cActcostThen::Rest), 1);
    let hand = g.players[0].hand.len();
    act(&mut g, Action::Activate(id, 0));
    resolve(&mut g);
    assert!(
        matches!(g.pending, Pending::Priority(0)),
        "no creature: no choice"
    );
    assert_eq!((g.players[0].life, g.players[0].hand.len()), (25, hand));

    let bear = put(&mut g, 0, BEAR);
    act(&mut g, Action::Activate(id, 0));
    resolve(&mut g);
    let why = LpPbWhy::W4cActcostPick(W4cActcostAsk::PayWith);
    assert!(matches!(g.decision, Some(Decision::LpPbAsk { source, why: w, .. }) if source == id && w == why));
    let mut h = g.clone();
    act(&mut h, Action::No);
    assert_eq!((h.players[0].life, h.players[0].hand.len()), (30, hand));
    assert_eq!(zone(&h, bear), Zone::Battlefield);
    act(&mut g, Action::Pick(bear));
    assert_eq!((g.players[0].life, g.players[0].hand.len()), (23, hand + 1));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
}

/// "When you do" by how many were paid with: a reflexive trigger (CR 603.12), and the rest of the
/// ability happens either way.
#[test]
fn the_reflexive_trigger_knows_how_many_paid() {
    for n in 1..=2usize {
        let (mut g, id) = table(payer(W4cActcostThen::ReflexiveByCount(0)), 1);
        let bears = [put(&mut g, 0, BEAR), put(&mut g, 0, BEAR)];
        let hand = g.players[0].hand.len();
        act(&mut g, Action::Activate(id, 0));
        resolve(&mut g);
        act(&mut g, Action::Pick(bears[0]));
        act(
            &mut g,
            if n == 2 {
                Action::Pick(bears[1])
            } else {
                Action::Yes
            },
        );
        assert_eq!(g.players[0].hand.len(), hand + 1);
        resolve(&mut g);
        assert_eq!(g.players[0].life, 20 - 2 + 10 * n as i32);
    }
}

/// A target that is no longer needed isn't chosen: pay-{X} sets X for the rest of the ability.
#[test]
fn pay_x_sets_x() {
    let mut d = artifact("Burner");
    let pay = Effect::LaneW4cActcost(W4cActcostEffect::MayPayX(ManaCost::default()));
    let to = Recipient::Target(0);
    d.activated.push(Activated {
        ability: Ability::new(vec![Filter::ANY], vec![pay, Effect::DamageX { to }]),
        ..Activated::default()
    });
    let (mut g, id) = table(d, 3);
    act(&mut g, Action::Activate(id, 0));
    act(&mut g, Action::Target(Target::Player(1)));
    resolve(&mut g);
    let xs: Vec<Action> = (0..=3).map(Action::Mode).chain([Action::No]).collect();
    assert_eq!(g.legal_actions(), xs);
    act(&mut g, Action::Mode(3));
    assert_eq!(g.players[1].life, 17);
}

/// CR 701.27f: an ability that transforms its source does nothing if the source has transformed since
/// the ability was put on the stack, not even when it has turned back again.
#[test]
fn a_permanent_transforms_once_for_abilities_already_on_the_stack() {
    let same = |_: &mut CardDef| {};
    let turn = W4cActcostEffect::TransformCopyingExiled(bolt_core::effect::W3cRider(same));
    let mut d = artifact("Turner");
    d.activated
        .push(activated("", false, vec![Effect::LaneW4cActcost(turn)]));
    d.activated
        .push(activated("", false, vec![Effect::TransformSelf]));
    let back = CardDef {
        name: "Turned".to_string(),
        ..d.clone()
    };
    d.back = Some(Box::new(back));
    // With the first ability waiting, the other one turns it over this many times.
    for (times, turned) in [(0, true), (1, true), (2, false)] {
        let (mut g, id) = table(d.clone(), 0);
        g.w4ca.on = true;
        act(&mut g, Action::Activate(id, 0));
        for _ in 0..times {
            act(&mut g, Action::Activate(id, 1));
            while g.items.len() > 1 {
                act(&mut g, Action::PassPriority);
            }
        }
        resolve(&mut g);
        assert_eq!(g.objects[id.0 as usize].transformed, turned, "{times} times");
        // One activated afterwards works.
        if times == 2 {
            act(&mut g, Action::Activate(id, 0));
            resolve(&mut g);
            assert!(g.objects[id.0 as usize].transformed);
        }
    }
}
