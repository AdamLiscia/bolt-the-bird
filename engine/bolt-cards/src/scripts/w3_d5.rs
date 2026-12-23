//! Cards push 3, desktop lane D5: NL precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_d5.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpPaEffect, LpPbEffect};

/// "Cycling {cost}": the engine's hand ability.
fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
}

/// A dual land's two colors.
fn two_colors(d: &mut CardDef, a: Color, b: Color) {
    d.mana = Some(ManaSource::of(&[a, b]));
}

/// "{T}: Add {C}."
fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // The removal as Walking Ballista's.
        "Deathbringer Thoctar" => s(
            &[
                "Whenever another creature dies, you may put a +1/+1 counter on this creature.",
                "Remove a +1/+1 counter from this creature: It deals 1 damage to any target.",
            ],
            |d, _| {
                may(d, When::AnotherCreatureDies, vec![], vec![Effect::CountersSelf { n: 1 }]);
                let n = activated(d, "", false, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
                d.activated[n].remove_plus_counters = 1;
            },
        ),
        "Nekrataal" => s(
            &["When this creature enters, destroy target nonartifact, nonblack creature. That creature can't be regenerated."],
            |d, _| {
                let f = Filter { nonartifact: true, not_color: Some(Color::Black as u8), ..CREATURE };
                on(d, When::Enters, vec![f], vec![Effect::DestroyNoRegen(0)]);
            },
        ),
        "Leatherhead, Iron Gator" => s(&["Whenever Leatherhead attacks, put two +1/+1 counters on each creature you control."], |d, _| {
            on(d, When::Attacks, vec![], vec![Effect::CountersAll { who: Who::You, n: 2 }]);
        }),
        "Magus of the Disk" => s(
            &["This creature enters tapped.", "{1}, {T}: Destroy all artifacts, creatures, and enchantments."],
            |d, _| {
                d.enters_tapped = true;
                let all = Effect::DestroyAllMatching { artifacts: true, enchantments: true, creature_mv: (0, u8::MAX) };
                activated(d, "{1}", true, vec![], vec![all]);
            },
        ),
        "Quandrix Apprentice" => s(
            &["Magecraft — Whenever you cast or copy an instant or sorcery spell, look at the top three cards of your library. You may reveal a land card from among them and put that card into your hand. Put the rest on the bottom of your library in any order."],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 3,
                    pick: Pick::Land,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::LpGuBottomAnyOrder,
                };
                on(d, When::YouCastOrCopyInstantOrSorcery, vec![], vec![look]);
            },
        ),
        // The life first: its controller is read from the spell while it's still on the stack.
        "Undermine" => s(&["Counter target spell. Its controller loses 3 life."], |d, _| {
            let lose = Effect::LoseLife { who: Who::ControllerOf(0), n: 3 };
            spell(d, vec![SPELL], vec![lose, Effect::Counter(0)]);
        }),
        "Salt Marsh" => s(&["This land enters tapped.", "{T}: Add {U} or {B}."], |d, _| {
            d.enters_tapped = true;
            two_colors(d, Color::Blue, Color::Black);
        }),
        // As Zurgo's Vanguard, counting lands.
        "Zendikar Incarnate" => s(&["Zendikar Incarnate's power is equal to the number of lands you control."], |d, _| {
            static_on(d, Scope::This, false, Keywords::NONE);
            let st = d.statics.last_mut().expect("just added");
            st.power = 1;
            st.scale = Some(Scale::PerLandYouControl);
        }),
        "Geralf's Mindcrusher" => s(&["When this creature enters, target player mills five cards."], |d, _| {
            on(d, When::Enters, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 5 }]);
        }),
        "Hieroglyphic Illumination" => s(&["Draw two cards.", "Cycling {U}"], |d, _| {
            spell(d, vec![], vec![draw(2)]);
            cycling(d, "{U}");
        }),
        "Sygg, River Cutthroat" => s(
            &["At the beginning of each end step, if an opponent lost 3 or more life this turn, you may draw a card."],
            |d, _| {
                let mut a = Ability::new(vec![], vec![draw(1)]).optional();
                a.condition = Some(Condition::OpponentLostLifeAtLeast(3));
                d.triggers.push(Trigger { when: When::EndStep { your_turn_only: false }, ability: a });
            },
        ),
        "Armory Paladin" => s(
            &["Whenever you cast an Aura or Equipment spell, exile the top card of your library. You may play that card until the end of your next turn."],
            |d, _| {
                on(d, When::YouCastSubtype("Aura"), vec![], vec![Effect::ExileTopToPlayAll(1)]);
                on(d, When::YouCastSubtype("Equipment"), vec![], vec![Effect::ExileTopToPlayAll(1)]);
            },
        ),
        // The cost as Clock of Omens' (it isn't an artifact itself).
        "Ghirapur Aether Grid" => s(
            &["Tap two untapped artifacts you control: This enchantment deals 1 damage to any target."],
            |d, _| {
                let n = activated(d, "", false, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
                d.activated[n].tap_named_permanent = Some(Filter { controller: Controller::You, ..ARTIFACT });
                d.activated[n].tap_named_count = 2;
            },
        ),
        // As Evolving Wilds.
        "Vibrant Cityscape" => s(
            &["{T}, Sacrifice this land: Search your library for a basic land card, put it onto the battlefield tapped, then shuffle."],
            |d, _| {
                let n = activated(d, "", true, vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true })]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Krosan Colossus" => s(&["Morph {6}{G}{G}"], |d, _| {
            d.morph = ManaCost::parse("{6}{G}{G}");
        }),
        // The upkeep as Stasis'.
        "Krosan Cloudscraper" => s(
            &["At the beginning of your upkeep, sacrifice this creature unless you pay {G}{G}.", "Morph {7}{G}{G}"],
            |d, _| {
                let gg = ManaCost::parse("{G}{G}").expect("cost");
                let pay = Effect::LaneLpPa(LpPaEffect::SacrificeSourceUnlessPay(gg));
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![pay]);
                d.morph = ManaCost::parse("{7}{G}{G}");
            },
        ),
        "Contested Cliffs" => s(
            &[
                "{T}: Add {C}.",
                "{R}{G}, {T}: Target Beast creature you control fights target creature an opponent controls.",
            ],
            |d, _| {
                colorless(d);
                let beast = Filter { subtype: Some("Beast"), ..YOUR_CREATURE };
                activated(d, "{R}{G}", true, vec![beast, OPP_CREATURE], vec![Effect::FightBetween { a: 0, b: 1 }]);
            },
        ),
        "Might Sliver" => s(&["All Sliver creatures get +2/+2."], |d, _| {
            static_on(d, Scope::LpJSubtypeCreatures("Sliver"), false, Keywords::NONE);
            let st = d.statics.last_mut().expect("just added");
            st.power = 2;
            st.toughness = 2;
        }),
        "Skorpekh Destroyer" => s(
            &["Hyperphase Threshers — Whenever an artifact you control enters, this creature gains first strike until end of turn."],
            |d, _| {
                on(d, When::ArtifactYouControlEnters, vec![], vec![Effect::GrantSelf { keywords: Keywords::FIRST_STRIKE }]);
            },
        ),
        "Dismantling Blow" => s(
            &["Kicker {2}{U}", "Destroy target artifact or enchantment. If this spell was kicked, draw two cards."],
            |d, _| {
                d.kicker = ManaCost::parse("{2}{U}");
                spell(d, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
                d.kicked_spell = Some(Ability::new(vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0), draw(2)]));
            },
        ),
        "Bloodtithe Harvester" => s(
            &[
                "When this creature enters, create a Blood token.",
                "{T}, Sacrifice this creature: Target creature gets -X/-X until end of turn, where X is twice the number of Blood tokens you control. Activate only as a sorcery.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.blood, n: 1 }]);
                let x = LpPbEffect::PerSubtypeYouControl { sub: "Blood", mult: 2, e: &Effect::PumpMinusXMinusX(0) };
                let n = activated(d, "", true, vec![CREATURE], vec![Effect::LaneLpPb(x)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        // The return as Sun Titan's, with Alesha's bound. Cap, as Mayhem Devil's: its own
        // sacrifice doesn't set off its first ability.
        "Carmen, Cruel Skymarcher" => s(
            &[
                "Whenever a player sacrifices a permanent, put a +1/+1 counter on Carmen and you gain 1 life.",
                "Whenever Carmen attacks, return up to one target permanent card with mana value less than or equal to Carmen's power from your graveyard to the battlefield.",
            ],
            |d, _| {
                let grow = vec![Effect::CountersSelf { n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
                on(d, When::PlayerSacrificesAnother, vec![], grow);
                let card = Filter {
                    permanent_cards: true,
                    mana_value_at_most_source_power: true,
                    ..graveyard_cards(false, Controller::You)
                };
                d.triggers.push(Trigger { when: When::Attacks, ability: up_to(vec![card], vec![Effect::Reanimate(0)]) });
            },
        ),
        // The madness as Markov Baron's.
        "Call to the Netherworld" => s(
            &["Return target black creature card from your graveyard to your hand.", "Madness {0}"],
            |d, _| {
                let card = Filter { color: Some(Color::Black as u8), ..graveyard_cards(true, Controller::You) };
                spell(d, vec![card], vec![Effect::Bounce(0)]);
                d.mana_ext.madness = Some(ManaCost::parse("{0}").expect("cost"));
                on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
            },
        ),
        // Two triggers: no card is both a Spirit and Arcane, so no spell sets off both.
        "Sire of the Storm" => s(&["Whenever you cast a Spirit or Arcane spell, you may draw a card."], |d, _| {
            may(d, When::YouCastSubtype("Spirit"), vec![], vec![draw(1)]);
            may(d, When::YouCastSubtype("Arcane"), vec![], vec![draw(1)]);
        }),
        _ => None,
    }
}

pub const W3_D5_SCRIPTED: &[&str] = &[
    "Deathbringer Thoctar",
    "Nekrataal",
    "Leatherhead, Iron Gator",
    "Magus of the Disk",
    "Quandrix Apprentice",
    "Undermine",
    "Salt Marsh",
    "Zendikar Incarnate",
    "Geralf's Mindcrusher",
    "Hieroglyphic Illumination",
    "Sygg, River Cutthroat",
    "Armory Paladin",
    "Ghirapur Aether Grid",
    "Vibrant Cityscape",
    "Krosan Colossus",
    "Krosan Cloudscraper",
    "Contested Cliffs",
    "Might Sliver",
    "Skorpekh Destroyer",
    "Dismantling Blow",
    "Bloodtithe Harvester",
    "Carmen, Cruel Skymarcher",
    "Call to the Netherworld",
    "Sire of the Storm",
];
