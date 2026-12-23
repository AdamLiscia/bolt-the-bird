//! Push 4 core, lane want10: Classes, a Case and other single cards (bolt-core game/w4c_want10.rs).
//! Card text: assets/CMD_oracle.json and CMD_oracle_ext.json. Tests: tests/w4_c_want10.rs.

use super::*;
use bolt_core::effect::{W3cBCond, W3cBEffect, W3cHEffect, W3cHFrom, W3cHKinds};
use bolt_core::game::w3c_a::{W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn, W3cAStat, W3cAWhat, W3cAWho};
use bolt_core::{LpPaEffect, LpPdCheck, W3cDAmount, W3cDSpellCost, W3cDSpells};
use bolt_core::{W4cWant10Effect as Op, W4cWant10Top as Top, W4cWant10When as On};

const NOTHING: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    ..Filter::ANY
};
const YOUR_LAND: Filter = Filter {
    lands: true,
    controller: Controller::You,
    ..NOTHING
};
const YOUR_UPKEEP: When = When::Upkeep { your_turn_only: true };
const YOUR_END: When = When::EndStep { your_turn_only: true };
/// "Up to X target": this many slots, at most X of them filled.
const UP_TO: usize = 60;

const fn w(e: Op) -> Effect {
    Effect::LaneW4cWant10(e)
}

/// The card uses the lane's pieces.
fn lane(d: &mut CardDef) {
    d.mana_ext.w4c_want10.on = true;
}

/// "{cost}: Level `n`" of a Class (CR 717.2a), as Wizard Class's.
fn class_level(d: &mut CardDef, cost: &str, level: u8) {
    let n = activated(d, cost, false, vec![], vec![Effect::ClassLevelUp(level)]);
    d.activated[n].sorcery = true;
    d.activated[n].level_up_to = level;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Eaten by Piranhas; storm as Stormscale Scion's. The copies become tokens (CR 707.10f).
        "Amphibian Downpour" => s(
            &[
                "Storm",
                "Enchant creature",
                "Enchanted creature loses all abilities and is a blue Frog creature with base power and toughness 1/1.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.enchanted_creature_type_becomes = Some("Frog");
                d.enchanted_card_types_become = Some(Types { creature: true, ..Types::default() });
                attached(d, false, 0, 0, Keywords::NONE);
                let frog = d.statics.last_mut().expect("just added");
                frog.lose_abilities = true;
                frog.base_pt = Some((1, 1));
                frog.set_colors = Some([false, true, false, false, false]);
                on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpell { storm: true }]);
            },
        ),
        "Artist's Talent" => s(
            &[
                "Whenever you cast a noncreature spell, you may discard a card. If you do, draw a card.",
                "{2}{R}: Level 2",
                "Noncreature spells you cast cost {1} less to cast.",
                "{2}{R}: Level 3",
                "If a source you control would deal noncombat damage to an opponent or a permanent an opponent controls, it deals that much damage plus 2 instead.",
            ],
            |d, _| {
                lane(d);
                on(d, When::YouCastNoncreature, vec![], vec![Effect::MayDiscardToDrawN(1)]);
                class_level(d, "{2}{R}", 2);
                let less = W3cDSpellCost::less(W3cDSpells::Noncreature, W3cDAmount::Flat(1));
                d.mana_ext.w3c_d.spell_costs.push(less);
                d.mana_ext.w4c_want10.spell_costs_from_level = 2;
                class_level(d, "{2}{R}", 3);
                d.mana_ext.w4c_want10.noncombat_plus_two_from_level = 3;
            },
        ),
        "Bag of Holding" => s(
            &[
                "Whenever you discard a card, exile that card from your graveyard.",
                "{2}, {T}: Draw a card, then discard a card.",
                "{4}, {T}, Sacrifice this artifact: Return all cards exiled with this artifact to their owner's hand.",
            ],
            |d, _| {
                lane(d);
                let that = Filter { triggering: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::YouDiscard, vec![that], vec![Effect::ExileCardWithSource(0)]);
                activated(d, "{2}", true, vec![], vec![draw(1), discard(1)]);
                let n = activated(d, "{4}", true, vec![], vec![w(Op::ReturnExiledWithSacrificed)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Breaker of Creation" => s(
            &[
                "When you cast this spell, you gain 1 life for each colorless permanent you control.",
                "Hexproof from each color",
                "Annihilator 2",
            ],
            |d, _| {
                lane(d);
                on(d, When::YouCastThis, vec![], vec![w(Op::GainLifePerColorlessPermanent)]);
                d.mana_ext.w4c_want10.hexproof_from_each_color = true;
                let annihilator = Effect::SacrificePermanents { who: Who::OpponentThatPlayer, n: 2 };
                on(d, When::Attacks, vec![], vec![annihilator]);
            },
        ),
        "Campsite Cuisine" => s(
            &[
                "Whenever this enchantment or a legendary creature you control enters, create a Food token.",
                "Whenever you attack, you may sacrifice X Foods. When you do, up to X target attacking creatures each get +3/+3 and gain trample and indestructible until end of turn.",
            ],
            |d, t| {
                lane(d);
                let food = Effect::CreateToken { who: Who::You, def: t.food, n: 1 };
                on(d, When::W4cWant10(On::ThisOrYourLegendaryCreatureEnters), vec![], vec![food]);
                on(d, When::YouAttack, vec![], vec![w(Op::SacrificeXFoods)]);
                // "When you do" (CR 603.12), put on the stack by `SacrificeXFoods`.
                let attacker = Filter { attacking: true, up_to_x: true, ..CREATURE };
                let keywords = Keywords::TRAMPLE.with(Keywords::INDESTRUCTIBLE);
                let ability = up_to(vec![attacker; UP_TO], vec![w(Op::PumpTargets { n: 3, keywords })]);
                d.triggers.push(Trigger { when: When::Never, ability });
            },
        ),
        "Case of the Locked Hothouse" => s(
            &[
                "You may play an additional land on each of your turns.",
                "To solve \u{2014} You control seven or more lands.",
                "Solved \u{2014} You may look at the top card of your library any time, and you may play lands and cast creature and enchantment spells from the top of your library.",
            ],
            |d, _| {
                lane(d);
                d.extra_land_drops = 1;
                let to_solve = Condition::Both(
                    Box::new(Condition::CaseUnsolved),
                    Box::new(Condition::ControlLandsAtLeast(7)),
                );
                conditional(d, YOUR_END, to_solve, vec![], vec![Effect::SolveCase]);
                d.mana_ext.w4c_want10.top = Top::SolvedLandsCreaturesEnchantments;
            },
        ),
        "Crystal Skull, Isu Spyglass" => s(
            &[
                "You may look at the top card of your library any time.",
                "You may play historic lands and cast historic spells from the top of your library.",
                "{T}: Add {U}.",
            ],
            |d, _| {
                lane(d);
                d.mana_ext.w4c_want10.top = Top::Historic;
                d.mana = Some(ManaSource::of(&[Color::Blue]));
            },
        ),
        "Defiler of Dreams" => s(
            &[
                "As an additional cost to cast blue permanent spells, you may pay 2 life. Those spells cost {U} less to cast if you paid life this way. This effect reduces only the amount of blue mana you pay.",
                "Whenever you cast a blue permanent spell, draw a card.",
            ],
            |d, _| {
                lane(d);
                d.mana_ext.w4c_want10.blue_permanents_pay_life_for_u = true;
                on(d, When::W4cWant10(On::YouCastBluePermanent), vec![], vec![draw(1)]);
            },
        ),
        "Dragon's Rage Channeler" => s(
            &[
                "Whenever you cast a noncreature spell, surveil 1.",
                "Delirium \u{2014} As long as there are four or more card types among cards in your graveyard, this creature gets +2/+2, has flying, and attacks each combat if able.",
            ],
            |d, _| {
                lane(d);
                on(d, When::YouCastNoncreature, vec![], vec![Effect::Surveil { n: 1 }]);
                static_on(d, Scope::This, false, Keywords::FLYING);
                let grown = d.statics.last_mut().expect("just added");
                grown.power = 2;
                grown.toughness = 2;
                grown.condition = Some(StaticCondition::LpPbDelirium);
                d.mana_ext.w4c_want10.must_attack_with_delirium = true;
            },
        ),
        "Druid Class" => s(
            &[
                "Landfall \u{2014} Whenever a land you control enters, you gain 1 life.",
                "{2}{G}: Level 2",
                "You may play an additional land on each of your turns.",
                "{4}{G}: Level 3",
                "When this Class becomes level 3, target land you control becomes a creature with haste and \"This creature's power and toughness are each equal to the number of lands you control.\" It's still a land.",
            ],
            |d, _| {
                lane(d);
                let gain = Effect::GainLife { who: Who::You, n: 1 };
                on(d, When::LandYouControlEnters, vec![], vec![gain]);
                class_level(d, "{2}{G}", 2);
                d.mana_ext.w4c_want10.extra_land_from_level = 2;
                class_level(d, "{4}{G}", 3);
                on(d, When::ClassBecomesLevel(3), vec![YOUR_LAND], vec![w(Op::LandAsBigAsYourLands(0))]);
            },
        ),
        "Elspeth Conquers Death" => s(
            &[
                "I \u{2014} Exile target permanent an opponent controls with mana value 3 or greater.",
                "II \u{2014} Noncreature spells your opponents cast cost {2} more to cast until your next turn.",
                "III \u{2014} Return target creature or planeswalker card from your graveyard to the battlefield. Put a +1/+1 counter or a loyalty counter on it.",
            ],
            |d, _| {
                lane(d);
                d.lp_pb.w3c_h.on = true;
                let theirs = Filter {
                    any_permanent: true,
                    min_mana_value: Some(3),
                    controller: Controller::Opponent,
                    ..NOTHING
                };
                chapter(d, 1, Ability::new(vec![theirs], vec![Effect::Exile(0)]));
                chapter(d, 2, Ability::new(vec![], vec![w(Op::TaxOpponentsNoncreature(2))]));
                let card = Filter {
                    lp_pd_check: LpPdCheck::W4cWant10CreatureOrPlaneswalkerCard,
                    ..graveyard_cards(false, Controller::You)
                };
                const KINDS: &[W3cHKinds] = &[W3cHKinds::PLUS, W3cHKinds::LOYALTY];
                let counter = Effect::LaneW3cH(W3cHEffect::PutChoice { on: W3cHFrom::Slot(0), kinds: KINDS });
                chapter(d, 3, Ability::new(vec![card], vec![Effect::Reanimate(0), counter]));
            },
        ),
        "Elvish Mariner" => s(
            &[
                "Whenever this creature attacks, scry 1.",
                "Whenever you scry, tap up to X target nonland permanents, where X is the number of cards looked at while scrying this way.",
            ],
            |d, _| {
                lane(d);
                on(d, When::Attacks, vec![], vec![Effect::Scry { n: 1 }]);
                let nonland = Filter { nonland_permanents: true, up_to_x: true, ..NOTHING };
                let ability = up_to(vec![nonland; UP_TO], vec![w(Op::TapTargets)]);
                d.triggers.push(Trigger { when: When::W4cWant10(On::YouScry), ability });
            },
        ),
        "Golgari Grave-Troll" => s(
            &[
                "This creature enters with a +1/+1 counter on it for each creature card in your graveyard.",
                "{1}, Remove a +1/+1 counter from this creature: Regenerate this creature.",
                "Dredge 6",
            ],
            |d, _| {
                lane(d);
                d.subsystems.w3c_a.enters_counters = Some(N::Cards(W3cAWho::You, W3cAWhat::CREATURE));
                d.mana_ext.w4c_want10.counts_itself_from_graveyard = true;
                let n = activated(d, "{1}", false, vec![], vec![Effect::RegenerateSelf]);
                d.activated[n].remove_plus_counters = 1;
                d.zones.lpg_dredge = 6;
            },
        ),
        // Its prepare spell, Reanimate {B}: "Put target creature card from a graveyard onto the battlefield
        // under your control. You lose life equal to that card's mana value."
        "Grave Researcher // Reanimate" => s(
            &[
                "At the beginning of your upkeep, surveil 1. Then if there are three or more creature cards in your graveyard, this creature becomes prepared.",
            ],
            |d, _| {
                let three = W3cBCond::Holds(Condition::GrPdCreatureCardsInYourGraveyardAtLeast(3));
                const PREPARED: &[Effect] = &[Effect::LaneLpPa(LpPaEffect::BecomePrepared)];
                let then = W3cBEffect::If { cond: Box::leak(Box::new(three)), then: PREPARED, otherwise: &[] };
                on(d, YOUR_UPKEEP, vec![], vec![Effect::Surveil { n: 1 }, Effect::LaneW3cB(then)]);
                d.prepare.card = true;
                // As the card Reanimate: the life is counted while the card is still in its graveyard.
                let card = graveyard_cards(true, Controller::Any);
                d.omen = Some(bolt_core::Omen {
                    name: "Reanimate".into(),
                    cost: ManaCost::parse("{B}").expect("cost"),
                    instant: false,
                    spell: Ability::new(vec![card], vec![Effect::LoseLifeSlotManaValue(0), Effect::Reanimate(0)]),
                });
            },
        ),
        "Halana and Alena, Partners" => s(
            &["At the beginning of combat on your turn, put X +1/+1 counters on another target creature you control, where X is Halana and Alena's power. That creature gains haste until end of turn."],
            |d, _| {
                let another = Filter { other: true, ..YOUR_CREATURE };
                let grow = W3cAEffect::Run(N::Source(W3cAStat::Power), Do::Counters(W3cAOn::Slot(0))).effect();
                let haste = Effect::Grant { slot: 0, keywords: Keywords::HASTE };
                on(d, When::BeginCombatYourTurn, vec![another], vec![grow, haste]);
            },
        ),
        "Hopeful Initiate" => s(
            &[
                "Training",
                "{2}{W}, Remove two +1/+1 counters from among creatures you control: Destroy target artifact or enchantment.",
            ],
            |d, _| {
                lane(d);
                on(d, When::W3cFTraining, vec![], vec![Effect::CountersSelf { n: 1 }]);
                let n = activated(d, "{2}{W}", false, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
                d.mana_ext.w4c_want10.counters_from_your_creatures = Some((n as u8, 2));
            },
        ),
        "Kozilek's Unsealing" => s(
            &[
                "Devoid",
                "Whenever you cast a creature spell with mana value 4, 5, or 6, create two 0/1 colorless Eldrazi Spawn creature tokens with \"Sacrifice this token: Add {C}.\"",
                "Whenever you cast a creature spell with mana value 7 or greater, draw three cards.",
            ],
            |d, t| {
                lane(d);
                let spawn = Effect::CreateToken { who: Who::You, def: t.eldrazi_spawn, n: 2 };
                on(d, When::W4cWant10(On::YouCastCreatureManaValue(4, 6)), vec![], vec![spawn]);
                on(d, When::W4cWant10(On::YouCastCreatureManaValue(7, u32::MAX)), vec![], vec![draw(3)]);
            },
        ),
        "Lagomos, Hand of Hatred" => s(
            &[
                "At the beginning of combat on your turn, create a 2/1 red Elemental creature token with trample and haste. Sacrifice it at the beginning of the next end step.",
                "{T}: Search your library for a card, put it into your hand, then shuffle. Activate only if five or more creatures died this turn.",
            ],
            |d, t| {
                let def = t.grown("elemental_2_1_red_trample_haste");
                let make = Effect::CreateToken { who: Who::You, def, n: 1 };
                on(d, When::BeginCombatYourTurn, vec![], vec![make, Effect::SacrificeCreatedAtEnd]);
                d.subsystems.w3c_a.counts_deaths = true;
                let n = activated(d, "", true, vec![], vec![search(SearchFor::Any, SearchTo::Hand)]);
                d.activated[n].lpa_only_if = Some(Condition::W4cWant10CreaturesDiedThisTurnAtLeast(5));
            },
        ),
        "Magda, the Hoardmaster" => s(
            &[
                "Whenever you commit a crime, create a tapped Treasure token. This ability triggers only once each turn.",
                "Sacrifice three Treasures: Create a 4/4 red Scorpion Dragon creature token with flying and haste. Activate only as a sorcery.",
            ],
            |d, t| {
                let treasure = Effect::CreateTokensTapped { def: t.treasure, n: 1 };
                on(d, When::LpPYouCommitCrimeOnceEachTurn, vec![], vec![treasure]);
                let def = t.grown("scorpion_dragon_4_4_red_flying_haste");
                let dragon = Effect::CreateToken { who: Who::You, def, n: 1 };
                let n = activated(d, "", false, vec![], vec![dragon]);
                d.activated[n].sorcery = true;
                d.activated[n].sacrifice_subtype = Some("Treasure");
                d.activated[n].sacrifice_subtype_count = 3;
            },
        ),
        // Inga and Esika: [needs:payment-choice] "if three or more mana from creatures was spent to cast it" needs mana remembered by the creature that made it, and the payer choosing creature mana as they pay
        // Library of Leng: [needs:discard-replacement] "you may put it on top of your library instead" is a choice in the middle of an effect's discard, which happens at once wherever a card is discarded
        _ => None,
    }
}

/// The cards scripted here, one per line.
pub const W4_C_WANT10_SCRIPTED: &[&str] = &[
    "Amphibian Downpour",
    "Artist's Talent",
    "Bag of Holding",
    "Breaker of Creation",
    "Campsite Cuisine",
    "Case of the Locked Hothouse",
    "Crystal Skull, Isu Spyglass",
    "Defiler of Dreams",
    "Dragon's Rage Channeler",
    "Druid Class",
    "Elspeth Conquers Death",
    "Elvish Mariner",
    "Golgari Grave-Troll",
    "Grave Researcher // Reanimate",
    "Halana and Alena, Partners",
    "Hopeful Initiate",
    "Kozilek's Unsealing",
    "Lagomos, Hand of Hatred",
    "Magda, the Hoardmaster",
];
