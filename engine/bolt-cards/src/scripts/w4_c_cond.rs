//! Cards push 4, engine lane cond: cards with a condition the engine couldn't test before ("if", "as
//! long as", "activate only if"). The test itself is bolt-core's game/w4c_cond.rs.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_cond.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAMana, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::{
    W3cBAct, W3cBCond, W3cBEffect, W3cBWho, W3cEFrom, W3cEWay, W3cEWhile, W3cHCount, W3cHEffect, W3cHFrom,
    W3cHKinds,
};
use bolt_core::{
    W4cCond as If, W4cCondCard as Card, W4cCondCount as Count, W4cCondEffect as Op, W4cCondWho as Whose,
};

const DELIRIUM: If = If::AtLeast(Whose::You, Count::GraveyardCardTypes, 4);
const COVEN: If = If::AtLeast(Whose::You, Count::DifferentPowers, 3);
const EACH_END: When = When::EndStep {
    your_turn_only: false,
};

/// "if", as a trigger's intervening "if" or a limit on activating.
fn when(c: If) -> Option<Condition> {
    Some(Condition::W4cCond(Box::leak(Box::new(c))))
}

/// "[When], if [condition], [effects]."
fn on_when(d: &mut CardDef, w: When, c: If, targets: Vec<Filter>, effects: Vec<Effect>) {
    on(d, w, targets, effects);
    d.triggers.last_mut().expect("just added").ability.condition = when(c);
}

/// "[Scope] ... as long as [condition]."
fn as_long_as(d: &mut CardDef, scope: Scope, c: If, power: i32, toughness: i32, keywords: Keywords) {
    static_on(d, scope, false, keywords);
    let s = d.statics.last_mut().expect("just added");
    (s.power, s.toughness) = (power, toughness);
    s.condition = Some(StaticCondition::W4cCond(Box::leak(Box::new(c))));
}

/// "If [condition], [then]. Otherwise, [otherwise]", as it resolves.
fn branch(c: If, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(W3cBCond::W4cCond(Box::leak(Box::new(c))))),
        then: then.leak(),
        otherwise: otherwise.leak(),
    })
}

fn op(e: Op) -> Effect {
    Effect::LaneW4cCond(e)
}

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

fn token(def: usize) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n: 1,
    }
}

/// "Foretell {cost}", as pg_d2's.
fn foretell(d: &mut CardDef, cost: &str) {
    d.mana_ext.foretell = ManaCost::parse(cost);
    let n = activated(d, "{2}", false, vec![], vec![]);
    d.activated[n].foretell = true;
    d.activated[n].your_turn_only = true;
}

fn colorless() -> Option<ManaSource> {
    Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    })
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- An intervening "if" ----
        "Linvala, the Preserver" => s(
            &[
                "When Linvala enters, if an opponent has more life than you, you gain 5 life.",
                "When Linvala enters, if an opponent controls more creatures than you, create a 3/3 white Angel creature token with flying.",
            ],
            |d, t| {
                let more = |count| If::AnOpponentHasMore { count, by: 1 };
                on_when(d, When::Enters, more(Count::Life), vec![], vec![gain(5)]);
                on_when(d, When::Enters, more(Count::Creatures), vec![], vec![token(t.angel_3)]);
            },
        ),
        "Obsessive Skinner" => s(
            &[
                "When this creature enters, put a +1/+1 counter on target creature.",
                "Delirium — At the beginning of each opponent's upkeep, if there are four or more card types among cards in your graveyard, put a +1/+1 counter on target creature.",
            ],
            |d, _| {
                let grow = vec![Effect::Counters { slot: 0, n: 1 }];
                on(d, When::Enters, vec![CREATURE], grow.clone());
                let not_yours = If::Is(Box::leak(Box::new(Condition::NotYourTurn)));
                let if_ = If::All(vec![not_yours, DELIRIUM].leak());
                on_when(d, When::Upkeep { your_turn_only: false }, if_, vec![CREATURE], grow);
            },
        ),
        "Ian the Reckless" => s(
            &["Whenever Ian the Reckless attacks, if it's modified, you may have it deal damage equal to its power to you and any target."],
            |d, _| {
                d.mana_ext.w4c_cond.card = true;
                let hit = vec![
                    W3cAEffect::Keep(N::Source(Stat::Power)).effect(), // one amount for both
                    run(N::Kept, Do::Damage(To::Players(W::You))),
                    run(N::Kept, Do::Damage(To::Slot(0))),
                ];
                may(d, When::Attacks, vec![Filter::ANY], hit);
                d.triggers.last_mut().expect("just added").ability.condition = when(If::SourceModified);
            },
        ),
        "Redemption Choir" => s(
            &["Coven — Whenever this creature enters or attacks, if you control three or more creatures with different powers, return target permanent card with mana value 3 or less from your graveyard to the battlefield."],
            |d, _| {
                let card = Filter { permanent_cards: true, max_mana_value: Some(3), ..graveyard_cards(false, Controller::You) };
                for w in [When::Enters, When::Attacks] {
                    on_when(d, w, COVEN, vec![card], vec![op(Op::ReturnPermanentCard { slot: 0 })]);
                }
            },
        ),
        "Dawnhart Wardens" => s(
            &["Coven — At the beginning of combat on your turn, if you control three or more creatures with different powers, creatures you control get +1/+0 until end of turn."],
            |d, _| {
                let pump = Effect::PumpAll { who: Who::You, power: 1, toughness: 0 };
                on_when(d, When::BeginCombatYourTurn, COVEN, vec![], vec![pump]);
            },
        ),
        "Titan Hunter" => s(
            &[
                "At the beginning of each player's end step, if no creatures died this turn, this creature deals 4 damage to that player.",
                "{1}{B}, Sacrifice a creature: You gain 4 life.",
            ],
            |d, _| {
                let hit = run(N::Fixed(4), Do::Damage(To::Players(W::Active)));
                on_when(d, EACH_END, If::Not(&If::CreaturesDiedAtLeast(1)), vec![], vec![hit]);
                let n = activated(d, "{1}{B}", false, vec![], vec![gain(4)]);
                d.activated[n].sacrifice_creature = true;
            },
        ),
        "Tallyman of Nurgle" => s(
            &["The Seven-fold Chant — At the beginning of your end step, if a creature died this turn, you draw a card and you lose 1 life. If seven or more creatures died this turn, instead you draw seven cards and you lose 7 life."],
            |d, _| {
                let chant = |n: u8| vec![draw(n), Effect::LoseLife { who: Who::You, n: n as i32 }];
                let chant = branch(If::CreaturesDiedAtLeast(7), chant(7), chant(1));
                let end = When::EndStep { your_turn_only: true };
                on_when(d, end, If::CreaturesDiedAtLeast(1), vec![], vec![chant]);
            },
        ),
        "Lictor" => s(
            &["Pheromone Trail — When this creature enters, if a creature entered the battlefield under an opponent's control this turn, create a 3/3 green Tyranid Warrior creature token with trample."],
            |d, t| {
                let warrior = token(t.grown("tyranid_warrior_3_3_green_trample"));
                on_when(d, When::Enters, If::CreatureEnteredUnderAnOpponent, vec![], vec![warrior]);
            },
        ),
        "Archpriest of Iona" => s(
            &[
                "Archpriest of Iona's power is equal to the number of creatures in your party.",
                "At the beginning of combat on your turn, if you have a full party, target creature gets +1/+1 and gains flying until end of turn.",
            ],
            |d, _| {
                d.subsystems.w3c_a.cda = Some((Some(N::Party), None));
                let lift = vec![
                    Effect::Pump { slot: 0, power: 1, toughness: 1 },
                    Effect::Grant { slot: 0, keywords: Keywords::FLYING },
                ];
                let full = If::AtLeast(Whose::You, Count::Party, 4);
                on_when(d, When::BeginCombatYourTurn, full, vec![CREATURE], lift);
            },
        ),
        "Charging Cinderhorn" => s(
            &["At the beginning of each player's end step, if no creatures attacked this turn, put a fury counter on this creature. Then this creature deals damage equal to the number of fury counters on it to that player."],
            |d, _| {
                // Lane H's own-kind counters: they're gone once it changes zones (CR 122.2).
                d.lp_pb.w3c_h.on = true;
                const FURY: W3cHKinds = W3cHKinds::One(9);
                let put = W3cHEffect::Put { on: W3cHFrom::Source, kind: FURY, n: 1 };
                let hit: &'static Effect = Box::leak(Box::new(run(N::Amount, Do::Damage(To::Players(W::Active)))));
                let hit = W3cHEffect::With { count: W3cHCount::OnSource(FURY), e: hit };
                let effects = vec![Effect::LaneW3cH(put), Effect::LaneW3cH(hit)];
                on_when(d, EACH_END, If::Not(&If::ACreatureAttacked), vec![], effects);
            },
        ),
        "Relic Retriever" => s(
            &["At the beginning of each end step, if a card left your graveyard this turn, create a Treasure token."],
            |d, t| on_when(d, EACH_END, If::CardLeftYourGraveyard, vec![], vec![token(t.treasure)]),
        ),
        "Sigil Captain" => s(
            &["Whenever a creature you control enters, if that creature is 1/1, put two +1/+1 counters on it."],
            |d, _| {
                let it = Filter { triggering: true, ..CREATURE };
                // Whatever its power: the condition is what looks at it.
                let enters = When::YourCreatureEntersWithPowerAtLeast(i32::MIN);
                let one_one = If::SlotIs { slot: 0, power: 1, toughness: 1 };
                on_when(d, enters, one_one, vec![it], vec![Effect::Counters { slot: 0, n: 2 }]);
            },
        ),
        "Spellpyre Phoenix" => s(
            &[
                "When this creature enters, you may return target instant or sorcery card with a cycling ability from your graveyard to your hand.",
                "At the beginning of each end step, if you cycled two or more cards this turn, return this card from your graveyard to your hand.",
            ],
            |d, _| {
                d.mana_ext.w4c_cond.card = true;
                let card = Filter {
                    instant_or_sorcery: true,
                    w4c_cond_cycling: true,
                    ..graveyard_cards(false, Controller::You)
                };
                may(d, When::Enters, vec![card], vec![Effect::Bounce(0)]);
                let back = vec![Effect::ReturnSelfToHand];
                on_when(d, When::W4cCondEndStepFromGraveyard, If::YouCycledAtLeast(2), vec![], back);
            },
        ),
        // ---- "Activate only if" ----
        "Baxter Building" => s(
            &[
                "{T}: Add {C}.",
                "{4}, {T}: Add four mana in any combination of colors.",
                "{4}, {T}: Draw a card. Activate only if you control a creature with toughness 4 or greater.",
            ],
            |d, _| {
                d.mana = colorless();
                // Each is one mana of any color in the pool: together, any combination.
                activated(d, "{4}", true, vec![], vec![Effect::AddManaAnyColor; 4]);
                let n = activated(d, "{4}", true, vec![], vec![draw(1)]);
                d.activated[n].lpa_only_if = when(If::AtLeast(Whose::You, Count::CreaturesWithToughnessAtLeast(4), 1));
            },
        ),
        "Sapseep Forest" => s(
            &["This land enters tapped.", "{G}, {T}: You gain 1 life. Activate only if you control two or more green permanents."],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Green]));
                let n = activated(d, "{G}", true, vec![], vec![gain(1)]);
                d.activated[n].lpa_only_if = when(If::AtLeast(Whose::You, Count::PermanentsOfColor(4), 2));
            },
        ),
        "Isolated Watchtower" => s(
            &[
                "{T}: Add {C}.",
                "{2}, {T}: Scry 1, then you may reveal the top card of your library. If a basic land card is revealed this way, put it onto the battlefield tapped. Activate only if an opponent controls at least two more lands than you.",
            ],
            |d, _| {
                d.mana = colorless();
                let put = vec![op(Op::PutRevealedOntoBattlefield { tapped: true })];
                let reveal = Effect::LaneW3cB(W3cBEffect::May {
                    who: W3cBWho::You,
                    act: W3cBAct::Choose,
                    then: vec![op(Op::RevealTop), branch(If::Revealed(Card::BasicLand), put, vec![])].leak(),
                    otherwise: &[],
                });
                let reveal = branch(If::AtLeast(Whose::You, Count::LibraryCards, 1), vec![reveal], vec![]);
                let n = activated(d, "{2}", true, vec![], vec![Effect::Scry { n: 1 }, reveal]);
                d.activated[n].lpa_only_if = when(If::AnOpponentHasMore { count: Count::Lands, by: 2 });
            },
        ),
        "Oathsworn Vampire" => s(
            &["This creature enters tapped.", "You may cast this card from your graveyard if you gained life this turn."],
            |d, _| {
                d.enters_tapped = true;
                d.zones.w3c_e.ways = vec![W3cEWay {
                    from: W3cEFrom::ThisCard,
                    while_: W3cEWhile::W4cCond(&If::YouGainedLife),
                    ..W3cEWay::NONE
                }];
            },
        ),
        // ---- "As long as" ----
        "Soaring Thought-Thief" => s(
            &[
                "As long as an opponent has eight or more cards in their graveyard, Rogues you control get +1/+0.",
                "Whenever one or more Rogues you control attack, each opponent mills two cards.",
            ],
            |d, _| {
                let eight = If::AtLeast(Whose::AnOpponent, Count::GraveyardCards, 8);
                as_long_as(d, Scope::W4cCondYourSubtype("Rogue"), eight, 1, 0, Keywords::NONE);
                let mill = Effect::Mill { who: Who::EachOpponent, n: 2 };
                on(d, When::YouAttackWithSubtype("Rogue"), vec![], vec![mill]);
            },
        ),
        // ---- A branch as it resolves ----
        "Descend upon the Sinful" => s(
            &["Exile all creatures.", "Delirium — Create a 4/4 white Angel creature token with flying if there are four or more card types among cards in your graveyard."],
            |d, t| spell(d, vec![], vec![Effect::ExileAllOfType(1), branch(DELIRIUM, vec![token(t.angel_4)], vec![])]),
        ),
        "Akoum Hellkite" => s(
            &["Landfall — Whenever a land you control enters, this creature deals 1 damage to any target. If that land is a Mountain, this creature deals 2 damage instead."],
            |d, _| {
                d.mana_ext.w4c_cond.card = true;
                let hit = |n| vec![damage(n, Recipient::Target(0))];
                let hit = branch(If::ThatLandIs("Mountain"), hit(2), hit(1));
                on(d, When::LpALandYouControlEnters, vec![Filter::ANY], vec![hit]);
            },
        ),
        "Poison the Cup" => s(
            &["Destroy target creature. If this spell was foretold, scry 2.", "Foretell {1}{B}"],
            |d, _| {
                let scry = branch(If::SpellWasForetold, vec![Effect::Scry { n: 2 }], vec![]);
                spell(d, vec![CREATURE], vec![Effect::Destroy(0), scry]);
                foretell(d, "{1}{B}");
            },
        ),
        "Haunting Voyage" => s(
            &[
                "Choose a creature type. Return up to two creature cards of that type from your graveyard to the battlefield. If this spell was foretold, return all creature cards of that type from your graveyard to the battlefield instead.",
                "Foretell {5}{B}{B}",
            ],
            |d, _| {
                spell(d, vec![], vec![op(Op::ReturnChosenType { up_to: 2 })]);
                foretell(d, "{5}{B}{B}");
            },
        ),
        "Majestic Myriarch" => s(
            &[
                "Majestic Myriarch's power and toughness are each equal to twice the number of creatures you control.",
                "At the beginning of each combat, this creature gains flying until end of turn if you control a creature with flying. The same is true for first strike, double strike, deathtouch, haste, hexproof, indestructible, lifelink, menace, reach, trample, and vigilance.",
            ],
            |d, _| {
                const TWICE: N = N::Times(2, &N::Permanents(W::You, What::CREATURE));
                d.subsystems.w3c_a.cda = Some((Some(TWICE), Some(TWICE)));
                const LIST: &[Keywords] = &[
                    Keywords::FLYING,
                    Keywords::FIRST_STRIKE,
                    Keywords::DOUBLE_STRIKE,
                    Keywords::DEATHTOUCH,
                    Keywords::HASTE,
                    Keywords::HEXPROOF,
                    Keywords::INDESTRUCTIBLE,
                    Keywords::LIFELINK,
                    Keywords::MENACE,
                    Keywords::REACH,
                    Keywords::TRAMPLE,
                    Keywords::VIGILANCE,
                ];
                on(d, When::BeginCombatEachTurn, vec![], vec![op(Op::GainKeywordsYourCreaturesHave(LIST))]);
            },
        ),
        "Azor's Gateway" => s(
            &[
                "{1}, {T}: Draw a card, then exile a card from your hand. If cards with five or more different mana values are exiled with Azor's Gateway, you gain 5 life, untap Azor's Gateway, and transform it.",
                "Back: {T}: Add X mana of any one color, where X is your life total.",
            ],
            |d, _| {
                let turn = branch(If::SourceStillHere, vec![Effect::UntapSelf, Effect::TransformSelf], vec![]);
                let five = branch(If::ExiledWithSourceManaValuesAtLeast(5), vec![gain(5), turn], vec![]);
                activated(d, "{1}", true, vec![], vec![draw(1), op(Op::ExileFromHandWithSource), five]);
                let b = d.back.as_mut().expect("Sanctum of the Sun");
                let mana = W3cAEffect::Mana(N::LifeTotal(W::You), W3cAMana::OneColor).effect();
                activated(b, "", true, vec![], vec![mana]);
            },
        ),
        "Druidic Satchel" => s(
            &["{2}, {T}: Reveal the top card of your library. If it's a creature card, create a 1/1 green Saproling creature token. If it's a land card, put that card onto the battlefield under your control. If it's a noncreature, nonland card, you gain 2 life."],
            |d, t| {
                let effects = vec![
                    op(Op::RevealTop),
                    // The land goes last: a land creature card does two of these.
                    branch(If::Revealed(Card::Creature), vec![token(t.grown("saproling_1_1_green"))], vec![]),
                    branch(If::Revealed(Card::NoncreatureNonland), vec![gain(2)], vec![]),
                    branch(If::Revealed(Card::Land), vec![op(Op::PutRevealedOntoBattlefield { tapped: false })], vec![]),
                ];
                activated(d, "{2}", true, vec![], effects);
            },
        ),
        _ => None,
    }
}

pub const W4_C_COND_SCRIPTED: &[&str] = &[
    "Linvala, the Preserver",
    "Obsessive Skinner",
    "Ian the Reckless",
    "Redemption Choir",
    "Dawnhart Wardens",
    "Titan Hunter",
    "Tallyman of Nurgle",
    "Lictor",
    "Archpriest of Iona",
    "Charging Cinderhorn",
    "Relic Retriever",
    "Sigil Captain",
    "Spellpyre Phoenix",
    "Baxter Building",
    "Sapseep Forest",
    "Isolated Watchtower",
    "Oathsworn Vampire",
    "Soaring Thought-Thief",
    "Descend upon the Sinful",
    "Akoum Hellkite",
    "Poison the Cup",
    "Haunting Voyage",
    "Majestic Myriarch",
    "Azor's Gateway",
    "Druidic Satchel",
];
