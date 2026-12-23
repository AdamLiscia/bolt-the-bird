//! Cards push 4, engine lane cond: cards with a condition the engine couldn't test before ("if", "as
//! long as", "activate only if"). The test itself is bolt-core's game/w4c_cond.rs.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_cond.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cCEffect, W3cCast, W3cKind, W3cSpell, W3cTimes, W3cWhen};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAMana, W3cAOn as Obj, W3cAStat as Stat, W3cATo as To,
    W3cAWhat as What, W3cAWho as W,
};
use bolt_core::{
    W3cBAct, W3cBCond, W3cBEffect, W3cBWho, W3cEFrom, W3cEWay, W3cEWhile, W3cHCount, W3cHEffect, W3cHFrom,
    W3cHKinds,
};
use bolt_core::{W3cDAmount, W3cDCount, W3cDSpellCost, W3cDSpells, W3cECards, W3cEOnce};
use bolt_core::{
    W4cCond as If, W4cCondCard as Card, W4cCondCount as Count, W4cCondEffect as Op, W4cCondWho as Whose,
};

const DELIRIUM: If = If::AtLeast(Whose::You, Count::GraveyardCardTypes, 4);
const COVEN: If = If::AtLeast(Whose::You, Count::DifferentPowers, 3);
const MY_UPKEEP: When = When::Upkeep { your_turn_only: true };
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
        // ---- Batch 2 ----
        "Skyline Despot" => s(
            &[
                "When this creature enters, you become the monarch.",
                "At the beginning of your upkeep, if you're the monarch, create a 5/5 red Dragon creature token with flying.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
                on_when(d, MY_UPKEEP, If::YouAreMonarch, vec![], vec![token(t.red_dragon_5)]);
            },
        ),
        "Grave Venerations" => s(
            &[
                "When this enchantment enters, you become the monarch.",
                "At the beginning of your end step, if you're the monarch, return up to one target creature card from your graveyard to your hand.",
                "Whenever a creature you control dies, each opponent loses 1 life and you gain 1 life.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
                let mut back = up_to(vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]);
                back.condition = when(If::YouAreMonarch);
                d.triggers.push(Trigger { when: When::EndStep { your_turn_only: true }, ability: back });
                let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, gain(1)];
                on(d, When::CreatureYouControlDies, vec![], drain);
            },
        ),
        "Fall from Favor" => s(
            &[
                "Enchant creature",
                "When this Aura enters, tap enchanted creature and you become the monarch.",
                "Enchanted creature doesn't untap during its controller's untap step unless that player is the monarch.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                on(d, When::Enters, vec![], vec![Effect::TapAttached, Effect::BecomeMonarch]);
                d.mana_ext.w4c_cond.card = true;
                d.mana_ext.w4c_cond.enchanted_doesnt_untap_unless = Some(&If::YouAreMonarch);
            },
        ),
        "Demolisher Spawn" => s(
            &["Delirium — Whenever this creature attacks, if there are four or more card types among cards in your graveyard, other attacking creatures get +4/+4 until end of turn."],
            |d, _| {
                const OTHERS: What = What { attacking: true, ..What::CREATURE }.other();
                let pump = Do::Pump { on: Obj::Each(W::Everyone, OTHERS), power: 4, toughness: 4 };
                on_when(d, When::Attacks, DELIRIUM, vec![], vec![run(N::Fixed(1), pump)]);
            },
        ),
        "Ishkanah, Grafwidow" => s(
            &[
                "Delirium — When Ishkanah enters, if there are four or more card types among cards in your graveyard, create three 1/2 green Spider creature tokens with reach.",
                "{6}{B}: Target opponent loses 1 life for each Spider you control.",
            ],
            |d, t| {
                let def = t.grown("spider_1_2_green_reach");
                let three = Effect::CreateToken { who: Who::You, def, n: 3 };
                on_when(d, When::Enters, DELIRIUM, vec![], vec![three]);
                let each = N::Permanents(W::You, What::sub(&["Spider"]));
                let lose = run(each, Do::LoseLife(W::Slot(0)));
                activated(d, "{6}{B}", false, vec![Filter::PLAYER.controlled_by(Controller::Opponent)], vec![lose]);
            },
        ),
        "Fear of Burning Alive" => s(
            &[
                "When this creature enters, it deals 4 damage to each opponent.",
                "Delirium — Whenever a source you control deals noncombat damage to an opponent, if there are four or more card types among cards in your graveyard, this creature deals that amount of damage to target creature that player controls.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![run(N::Fixed(4), Do::Damage(To::Players(W::Opponents)))]);
                // "That player": the damaged opponent, as Chandra's Incinerator's.
                let theirs = Filter { mp_that_player: true, ..CREATURE }.controlled_by(Controller::Opponent);
                let hit = vec![Effect::DamageAmountTo(0)];
                on_when(d, When::YourSourceDealsNoncombatDamageToOpponent, DELIRIUM, vec![theirs], hit);
            },
        ),
        "Surrak, the Hunt Caller" => s(
            &["Formidable — At the beginning of combat on your turn, if creatures you control have total power 8 or greater, target creature you control gains haste until end of turn."],
            |d, _| {
                let formidable = If::AtLeast(Whose::You, Count::TotalPower, 8);
                let haste = vec![Effect::Grant { slot: 0, keywords: Keywords::HASTE }];
                let yours = CREATURE.controlled_by(Controller::You);
                on_when(d, When::BeginCombatYourTurn, formidable, vec![yours], haste);
            },
        ),
        "Wingmantle Chaplain" => s(
            &[
                "When this creature enters, create a 1/1 white Bird creature token with flying for each creature with defender you control.",
                "Whenever another creature you control with defender enters, create a 1/1 white Bird creature token with flying.",
            ],
            |d, t| {
                let bird = t.grown("bird_1_1_white_flying");
                const WALLS: What = What { keywords: Some(Keywords::DEFENDER), ..What::CREATURE };
                let flock = run(N::Permanents(W::You, WALLS), Do::Tokens { who: W::You, def: bird });
                on(d, When::Enters, vec![], vec![flock]);
                on(d, When::W4cCondAnotherCreatureWithKeywordEnters(Keywords::DEFENDER), vec![], vec![token(bird)]);
            },
        ),
        "Padeem, Consul of Innovation" => s(
            &[
                "Artifacts you control have hexproof.",
                "At the beginning of your upkeep, if you control the artifact with the greatest mana value or tied for the greatest mana value, draw a card.",
            ],
            |d, _| {
                static_on(d, Scope::LpGuYourArtifacts, false, Keywords::HEXPROOF);
                const GREATEST: &[If] = &[
                    If::AtLeast(Whose::You, Count::Artifacts, 1),
                    If::Not(&If::AnOpponentHasMore { count: Count::GreatestArtifactManaValue, by: 1 }),
                ];
                on_when(d, MY_UPKEEP, If::All(GREATEST), vec![], vec![draw(1)]);
            },
        ),
        "Crawling Sensation" => s(
            &[
                "At the beginning of your upkeep, you may mill two cards.",
                "Whenever one or more land cards are put into your graveyard from anywhere for the first time each turn, create a 1/1 green Insect creature token.",
            ],
            |d, t| {
                d.mana_ext.w4c_cond.card = true;
                may(d, MY_UPKEEP, vec![], vec![Effect::Mill { who: Who::You, n: 2 }]);
                let insect = token(t.grown("insect_1_1_green"));
                on(d, When::W4cCondFirstLandCardsToYourGraveyard, vec![], vec![insect]);
            },
        ),
        "Kotis, Sibsig Champion" => s(
            &[
                "Once during each of your turns, you may cast a creature spell from your graveyard by exiling three other cards from your graveyard in addition to paying its other costs.",
                "Whenever one or more creatures you control enter, if one or more of them entered from a graveyard or was cast from a graveyard, put two +1/+1 counters on Kotis.",
            ],
            |d, _| {
                d.zones.w3c_e.ways = vec![W3cEWay {
                    cards: W3cECards::Creature,
                    once: W3cEOnce::EachYourTurn,
                    exile: 3,
                    ..W3cEWay::NONE
                }];
                d.mana_ext.w4c_cond.card = true;
                let grow = run(N::Fixed(2), Do::Counters(Obj::Source));
                on(d, When::W4cCondYourCreaturesEnterFromGraveyard, vec![], vec![grow]);
            },
        ),
        "Ancient Cellarspawn" => s(
            &[
                "Each spell you cast that's a Demon, Horror, or Nightmare costs {1} less to cast.",
                "Whenever you cast a spell, if the amount of mana spent to cast it was less than its mana value, target opponent loses life equal to the difference.",
            ],
            |d, _| {
                let these = W3cDSpells::W4cCondSubtypes(&["Demon", "Horror", "Nightmare"]);
                d.mana_ext.w3c_d.spell_costs.push(W3cDSpellCost::less(these, W3cDAmount::Flat(1)));
                d.mana_ext.w4c_cond.card = true;
                let lose = run(N::Amount, Do::LoseLife(W::Slot(0)));
                on(d, When::W4cCondYouCastForLess, vec![Filter::PLAYER.controlled_by(Controller::Opponent)], vec![lose]);
            },
        ),
        "Rakdos, Lord of Riots" => s(
            &[
                "You can't cast Rakdos unless an opponent lost life this turn.",
                "Creature spells you cast cost {1} less to cast for each 1 life your opponents have lost this turn.",
            ],
            |d, _| {
                d.mana_ext.w4c_cond.card = true;
                d.mana_ext.w4c_cond.cast_only_if = Some(&If::AtLeast(Whose::AnOpponent, Count::LifeLostThisTurn, 1));
                let per = W3cDAmount::Per(W3cDCount::LifeOpponentsLostThisTurn, 1);
                d.mana_ext.w3c_d.spell_costs.push(W3cDSpellCost::less(W3cDSpells::Creature, per));
            },
        ),
        "Sulfurous Blast" => s(
            &["Sulfurous Blast deals 2 damage to each creature and each player. If you cast this spell during your main phase, Sulfurous Blast deals 3 damage to each creature and each player instead."],
            |d, _| {
                let blast = |n| vec![run(N::Fixed(n), Do::Damage(To::EachPlayerAndTheir(W::Everyone, What::CREATURE)))];
                spell(d, vec![], vec![branch(If::CastInYourMainPhase, blast(3), blast(2))]);
            },
        ),
        "Case of the Shifting Visage" => s(
            &[
                "At the beginning of your upkeep, surveil 1.",
                "To solve — There are fifteen or more cards in your graveyard.",
                "Solved — Whenever you cast a nonlegendary creature spell, copy that spell.",
            ],
            |d, _| {
                on(d, MY_UPKEEP, vec![], vec![Effect::Surveil { n: 1 }]);
                let unsolved = If::Is(Box::leak(Box::new(Condition::CaseUnsolved)));
                let solve = If::All(vec![unsolved, If::AtLeast(Whose::You, Count::GraveyardCards, 15)].leak());
                on_when(d, When::EndStep { your_turn_only: true }, solve, vec![], vec![Effect::SolveCase]);
                let which = W3cCast { nonlegendary: true, ..W3cCast::of(W3cKind::Creature) };
                let copy = W3cCEffect::CopySpell { of: W3cSpell::Extra, n: W3cTimes::N(1), rider: None, gains: None };
                let cast = When::W3cC(W3cWhen::YouCast(which));
                conditional(d, cast, Condition::CaseSolved, vec![], vec![Effect::LaneW3cC(copy)]);
            },
        ),
        "Enterprising Scallywag" => s(
            &["At the beginning of your end step, if you descended this turn, create a Treasure token."],
            |d, t| {
                d.mana_ext.w4c_cond.card = true;
                let end = When::EndStep { your_turn_only: true };
                on_when(d, end, If::YouDescended, vec![], vec![token(t.treasure)]);
            },
        ),
        "Verge Rangers" => s(
            &[
                "You may look at the top card of your library any time.",
                "As long as an opponent controls more lands than you, you may play lands from the top of your library.",
            ],
            |d, _| {
                // Looking at the top card is information only, as Courser of Kruphix's.
                d.mana_ext.w4c_cond.card = true;
                d.mana_ext.w4c_cond.lands_from_top_while = Some(&If::AnOpponentHasMore { count: Count::Lands, by: 1 });
            },
        ),
        "Gau, Feral Youth" => s(
            &[
                "Rage — Whenever Gau attacks, put a +1/+1 counter on it.",
                "At the beginning of each end step, if a card left your graveyard this turn, Gau deals damage equal to its power to each opponent.",
            ],
            |d, _| {
                on(d, When::Attacks, vec![], vec![run(N::Fixed(1), Do::Counters(Obj::Source))]);
                let hit = run(N::Source(Stat::Power), Do::Damage(To::Players(W::Opponents)));
                on_when(d, EACH_END, If::CardLeftYourGraveyard, vec![], vec![hit]);
            },
        ),
        "SOLDIER Military Program" => s(
            &[
                "At the beginning of combat on your turn, choose one. If you control a commander, you may choose both instead.",
                "• Create a 1/1 white Soldier creature token.",
                "• Put a +1/+1 counter on each of up to two Soldiers you control.",
            ],
            |d, t| {
                let soldier = token(t.soldier);
                let grow = op(Op::CounterOnEachOfUpTo { n: 2, subtype: "Soldier" });
                let mode = |e| Ability::new(vec![], e);
                let modes = vec![mode(vec![soldier]), mode(vec![grow]), mode(vec![soldier, grow])];
                on_modal(d, When::BeginCombatYourTurn, None, modes);
                d.mana_ext.w4c_cond.card = true;
                d.mana_ext.w4c_cond.mode_only_if = Some((2, &If::YouControlACommander));
            },
        ),
        "Nerd Rage" => s(
            &[
                "Enchant creature",
                "When this Aura enters, draw two cards.",
                "Enchanted creature has \"You have no maximum hand size\" and \"Whenever this creature attacks, if you have ten or more cards in hand, it gets +10/+10 until end of turn.\"",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                on(d, When::Enters, vec![], vec![draw(2)]);
                d.mana_ext.w4c_cond.card = true;
                d.mana_ext.w4c_cond.enchanted_no_max_hand = true;
                let ten = If::AtLeast(Whose::You, Count::HandCards, 10);
                let pump = run(N::Fixed(10), Do::Pump { on: Obj::Extra, power: 1, toughness: 1 });
                on_when(d, When::W4cCondEnchantedCreatureHasAttacks, ten, vec![], vec![pump]);
            },
        ),
        "Motivated Pony" => s(
            &["Whenever this creature attacks, attacking creatures get +1/+1 until end of turn. If a Food entered the battlefield under your control this turn, untap those creatures and they get an additional +2/+2 until end of turn."],
            |d, _| {
                d.mana_ext.w4c_cond.card = true;
                const ATTACKING: What = What { attacking: true, ..What::CREATURE };
                let on_all = Obj::Each(W::Everyone, ATTACKING);
                let pump = |n| run(N::Fixed(n), Do::Pump { on: on_all, power: 1, toughness: 1 });
                let more = branch(If::AFoodEnteredUnderYou, vec![op(Op::UntapAttackers), pump(2)], vec![]);
                on(d, When::Attacks, vec![], vec![pump(1), more]);
            },
        ),
        "Laboratory Drudge" => s(
            &["At the beginning of each end step, draw a card if you've cast a spell from a graveyard or activated an ability of a card in a graveyard this turn."],
            |d, _| {
                // Not an intervening "if" (CR 603.4): it always triggers, and asks as it resolves.
                d.mana_ext.w4c_cond.card = true;
                let used = branch(If::YouUsedAGraveyardCard, vec![draw(1)], vec![]);
                on(d, EACH_END, vec![], vec![used]);
            },
        ),
        "Cut Short" => s(
            &["Convoke", "Destroy target planeswalker that was activated this turn or tapped creature."],
            |d, _| {
                d.mana_ext.convoke = true;
                let target = Filter { players: false, w4c_cond_activated_or_tapped: true, ..Filter::ANY };
                spell(d, vec![target], vec![Effect::Destroy(0)]);
            },
        ),
        "Deathleaper, Terror Weapon" => s(
            &["Flesh Hooks — Creatures you control that entered this turn have double strike."],
            |d, _| static_on(d, Scope::W4cCondYourCreaturesEnteredThisTurn, false, Keywords::DOUBLE_STRIKE),
        ),
        "Sunset Revelry" => s(
            &[
                "If an opponent has more life than you, you gain 4 life.",
                "If an opponent controls more creatures than you, create two 1/1 white Human creature tokens.",
                "If an opponent has more cards in hand than you, draw a card.",
            ],
            |d, t| {
                // One after the other: each looks at the game as the one before left it (CR 608.2c).
                let more = |count, then| branch(If::AnOpponentHasMore { count, by: 1 }, then, vec![]);
                let humans = Effect::CreateToken { who: Who::You, def: t.human, n: 2 };
                let effects = vec![
                    more(Count::Life, vec![gain(4)]),
                    more(Count::Creatures, vec![humans]),
                    more(Count::HandCards, vec![draw(1)]),
                ];
                spell(d, vec![], effects);
            },
        ),
        "Lost Monarch of Ifnir" => s(
            &[
                "Afflict 3",
                "Other Zombies you control have afflict 3.",
                "At the beginning of your second main phase, if a player was dealt combat damage by a Zombie this turn, mill three cards, then you may return a creature card from your graveyard to your hand.",
            ],
            |d, _| {
                d.mana_ext.w4c_cond.card = true;
                // Afflict (CR 702.130a): "Whenever this creature becomes blocked, defending player loses N life."
                let afflict = Effect::LoseLife { who: Who::OpponentThatPlayer, n: 3 };
                on(d, When::BecomesBlocked, vec![], vec![afflict]);
                on(d, When::W4cCondOtherYourSubtypeBecomesBlocked("Zombie"), vec![], vec![afflict]);
                let mill = vec![op(Op::MillThenMayReturnCreatureCard { n: 3 })];
                on_when(d, When::PostcombatMainYourTurn, If::AZombieHitAPlayer, vec![], mill);
            },
        ),
        "Goddric, Cloaked Reveler" => s(
            &["Celebration — As long as two or more nonland permanents entered the battlefield under your control this turn, Goddric is a Dragon with base power and toughness 4/4, flying, and \"{R}: Dragons you control get +1/+0 until end of turn.\""],
            |d, _| {
                d.mana_ext.w4c_cond.card = true;
                let celebration = If::Is(Box::leak(Box::new(Condition::W3cFCelebration)));
                let celebration = Box::leak(Box::new(celebration));
                d.mana_ext.w4c_cond.becomes_while = Some((celebration, "Dragon", (4, 4)));
                static_on(d, Scope::This, false, Keywords::FLYING);
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::W3cFCelebration);
                let dragons = Obj::Each(W::You, What::sub(&["Dragon"]));
                let pump = run(N::Fixed(1), Do::Pump { on: dragons, power: 1, toughness: 0 });
                let n = activated(d, "{R}", false, vec![], vec![pump]);
                // He has the ability only then; once activated it resolves regardless.
                d.activated[n].lpa_only_if = Some(Condition::W3cFCelebration);
            },
        ),
        _ => None,
    }
}

pub const W4_C_COND_SCRIPTED: &[&str] = &[
    "Linvala, the Preserver",
    "Obsessive Skinner",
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
    "Poison the Cup",
    "Haunting Voyage",
    "Majestic Myriarch",
    "Azor's Gateway",
    "Druidic Satchel",
    "Skyline Despot",
    "Grave Venerations",
    "Fall from Favor",
    "Demolisher Spawn",
    "Ishkanah, Grafwidow",
    "Fear of Burning Alive",
    "Surrak, the Hunt Caller",
    "Wingmantle Chaplain",
    "Padeem, Consul of Innovation",
    "Crawling Sensation",
    "Kotis, Sibsig Champion",
    "Ancient Cellarspawn",
    "Rakdos, Lord of Riots",
    "Sulfurous Blast",
    "Case of the Shifting Visage",
    "Enterprising Scallywag",
    "Verge Rangers",
    "Gau, Feral Youth",
    "SOLDIER Military Program",
    "Nerd Rage",
    "Motivated Pony",
    "Laboratory Drudge",
    "Cut Short",
    "Deathleaper, Terror Weapon",
    "Sunset Revelry",
    "Lost Monarch of Ifnir",
    "Goddric, Cloaked Reveler",
];
