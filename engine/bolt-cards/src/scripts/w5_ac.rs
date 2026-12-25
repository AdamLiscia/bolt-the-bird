//! Cards push 5, lane AC: the next most-used Commander cards (pool round 5), card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_ac.rs.
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Read at cleanup (`Game::max_hand`), as Jin-Gitaxias, Core Augur's.
        "Locust Miser" => s(&["Each opponent's maximum hand size is reduced by two."], |d, _| {
            d.opponents_max_hand_minus = 2;
        }),
        "Vraska's Contempt" => s(&["Exile target creature or planeswalker. You gain 2 life."], |d, _| {
            let gain = Effect::GainLife { who: Who::You, n: 2 };
            spell(d, vec![CREATURE_OR_PLANESWALKER], vec![Effect::Exile(0), gain]);
        }),
        "Library Larcenist" => s(&["Whenever this creature attacks, draw a card."], |d, _| {
            on(d, When::Attacks, vec![], vec![draw(1)]);
        }),
        // As Dig Site Inventory.
        "Homestead Courage" => s(
            &[
                "Put a +1/+1 counter on target creature you control. It gains vigilance until end of turn.",
                "Flashback {W}",
            ],
            |d, _| {
                let e = vec![Effect::Counters { slot: 0, n: 1 }, Effect::Grant { slot: 0, keywords: Keywords::VIGILANCE }];
                spell(d, vec![YOUR_CREATURE], e);
                d.flashback = ManaCost::parse("{W}");
            },
        ),
        "Tremor" => s(&["Tremor deals 1 damage to each creature without flying."], |d, _| {
            spell(d, vec![], vec![damage(1, Recipient::EachCreature { without_flying: true })]);
        }),
        "Unhallowed Phalanx" => s(&["This creature enters tapped."], |d, _| d.enters_tapped = true),
        // "Reveal it" isn't modelled (no hidden-information effect in the engine).
        "Myr Kinsmith" => s(
            &["When this creature enters, you may search your library for a Myr card, reveal it, put it into your hand, then shuffle."],
            |d, _| may(d, When::Enters, vec![], vec![search(SearchFor::Subtype("Myr"), SearchTo::Hand)]),
        ),
        // As Call to Mind.
        "Relearn" => s(&["Return target instant or sorcery card from your graveyard to your hand."], |d, _| {
            let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
            spell(d, vec![card], vec![Effect::Bounce(0)]);
        }),
        "Strangle" => s(&["Strangle deals 3 damage to target creature or planeswalker."], |d, _| {
            spell(d, vec![CREATURE_OR_PLANESWALKER], vec![damage(3, Recipient::Target(0))])
        }),
        "Thundering Rebuke" => s(&["Thundering Rebuke deals 4 damage to target creature or planeswalker."], |d, _| {
            spell(d, vec![CREATURE_OR_PLANESWALKER], vec![damage(4, Recipient::Target(0))])
        }),
        "Angel's Mercy" => s(&["You gain 7 life."], |d, _| {
            spell(d, vec![], vec![Effect::GainLife { who: Who::You, n: 7 }]);
        }),
        "Succumb to Temptation" => s(&["You draw two cards and you lose 2 life."], |d, _| {
            spell(d, vec![], vec![draw(2), Effect::LoseLife { who: Who::You, n: 2 }]);
        }),
        "Brotherhood Patriarch" => s(&["When this creature dies, each opponent loses 2 life and you gain 2 life."], |d, _| {
            let lose = Effect::LoseLife { who: Who::EachOpponent, n: 2 };
            on(d, When::Dies, vec![], vec![lose, Effect::GainLife { who: Who::You, n: 2 }]);
        }),
        "Thorn of the Black Rose" => s(&["When this creature enters, you become the monarch."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
        }),
        "Galadhrim Guide" => s(&["When this creature enters, scry 2."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Scry { n: 2 }]);
        }),
        // As Environmental Scientist ("reveal it" isn't modelled).
        "Skittering Surveyor" => s(
            &["When this creature enters, you may search your library for a basic land card, reveal it, put it into your hand, then shuffle."],
            |d, _| may(d, When::Enters, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]),
        ),
        "Death Ward" => s(&["Regenerate target creature."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Regenerate(0)]);
        }),
        "Rend Flesh" => s(&["Destroy target non-Spirit creature."], |d, _| {
            spell(d, vec![Filter { not_subtype: Some("Spirit"), ..CREATURE }], vec![Effect::Destroy(0)]);
        }),
        "Stern Dismissal" => s(&["Return target creature or enchantment an opponent controls to its owner's hand."], |d, _| {
            let f = Filter { enchantments: true, ..OPP_CREATURE };
            spell(d, vec![f], vec![Effect::Bounce(0)]);
        }),
        "Nylea's Forerunner" => s(&["Other creatures you control have trample."], |d, _| {
            static_on(d, Scope::OtherYourCreatures, false, Keywords::TRAMPLE);
        }),
        // Cycling as Migration Path's.
        "Forsake the Worldly" => s(&["Exile target artifact or enchantment.", "Cycling {2}"], |d, _| {
            spell(d, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Exile(0)]);
            let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
            d.activated[n].from_hand_discard = true;
        }),
        "Frenzied Rage" => s(&["Enchant creature", "Enchanted creature gets +2/+1 and has menace."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            attached(d, false, 2, 1, Keywords::MENACE);
        }),
        "Prodigious Growth" => s(&["Enchant creature", "Enchanted creature gets +7/+7 and has trample."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            attached(d, false, 7, 7, Keywords::TRAMPLE);
        }),
        _ => None,
    }
}

pub const W5_AC_SCRIPTED: &[&str] = &[
    "Locust Miser",
    "Vraska's Contempt",
    "Library Larcenist",
    "Homestead Courage",
    "Tremor",
    "Unhallowed Phalanx",
    "Myr Kinsmith",
    "Relearn",
    "Strangle",
    "Thundering Rebuke",
    "Angel's Mercy",
    "Succumb to Temptation",
    "Brotherhood Patriarch",
    "Thorn of the Black Rose",
    "Galadhrim Guide",
    "Skittering Surveyor",
    "Death Ward",
    "Rend Flesh",
    "Stern Dismissal",
    "Nylea's Forerunner",
    "Forsake the Worldly",
    "Frenzied Rage",
    "Prodigious Growth",
];
