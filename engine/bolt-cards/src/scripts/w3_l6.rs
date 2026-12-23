//! Cards push 3, lane L6: NL league-deck and precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_l6.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpJEffect;

/// As pg_grow_r6_pc's: an instant or sorcery card in your graveyard.
const GRAVEYARD_INSTANT_OR_SORCERY: Filter = Filter {
    instant_or_sorcery: true,
    ..graveyard_cards(false, Controller::You)
};

/// Prowess (CR 702.108): +1/+1 until end of turn whenever you cast a noncreature spell.
fn prowess(d: &mut CardDef) {
    on(
        d,
        When::YouCastNoncreature,
        vec![],
        vec![Effect::PumpSelf {
            power: 1,
            toughness: 1,
        }],
    );
}

/// Outlast {cost} (CR 702.107), as pre_qa's: {cost}, {T}: put a +1/+1 counter on this creature,
/// as a sorcery.
fn outlast(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, true, vec![], vec![Effect::CountersSelf { n: 1 }]);
    d.activated[n].sorcery = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Yavimaya Hollow's regenerate, on an artifact, as a sacrifice ability.
        "Welding Jar" => s(&["Sacrifice this artifact: Regenerate target artifact."], |d, _| {
            let n = activated(d, "", false, vec![ARTIFACT], vec![Effect::Regenerate(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        // Archaeomancer's trigger; the back as Sea Gate, Reborn's (pay 3 life or enters tapped).
        "Pinnacle Monk // Mystic Peak" => s(
            &[
                "Prowess",
                "When this creature enters, return target instant or sorcery card from your graveyard to your hand.",
                "Back: As this land enters, you may pay 3 life. If you don't, it enters tapped.",
                "Back: {T}: Add {R}.",
            ],
            |d, _| {
                prowess(d);
                on(d, When::Enters, vec![GRAVEYARD_INSTANT_OR_SORCERY], vec![Effect::Bounce(0)]);
                d.modal_back = true;
                let b = d.back.as_mut().expect("Mystic Peak");
                b.shock_land = true;
                b.zones.shock_life = 3;
                b.mana = Some(ManaSource::of(&[Color::Red]));
            },
        ),
        // As Otawara's channel, with Joust Through's attacking-or-blocking filter.
        "Eiganjo, Seat of the Empire" => s(
            &[
                "{T}: Add {W}.",
                "Channel — {2}{W}, Discard this card: It deals 4 damage to target attacking or blocking creature. This ability costs {1} less to activate for each legendary creature you control.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::White]));
                let f = Filter { in_combat: true, ..CREATURE };
                let n = activated(d, "{2}{W}", false, vec![f], vec![damage(4, Recipient::Target(0))]);
                d.activated[n].from_hand_discard = true;
                d.activated[n].less_per_legendary_creature = true;
            },
        ),
        // "An Aura card and/or an Equipment card": one search for each, either may find nothing.
        "Axgard Armory" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {W}.",
                "{1}{R}{R}{W}, {T}, Sacrifice this land: Search your library for an Aura card and/or an Equipment card, reveal them, put them into your hand, then shuffle.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::White]));
                let effects = vec![
                    search(SearchFor::Subtype("Aura"), SearchTo::Hand),
                    search(SearchFor::Subtype("Equipment"), SearchTo::Hand),
                ];
                let n = activated(d, "{1}{R}{R}{W}", true, vec![], effects);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Crack Open" => s(&["Destroy target artifact or enchantment. Create a Treasure token."], |d, t| {
            let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
            spell(d, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0), treasure]);
        }),
        // The static as Gnarlid Colony's.
        "Duskshell Crawler" => s(
            &[
                "When this creature enters, put a +1/+1 counter on target creature.",
                "Each creature you control with a +1/+1 counter on it has trample.",
            ],
            |d, _| {
                on(d, When::Enters, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::TRAMPLE);
            },
        ),
        "Ainok Bond-Kin" => s(
            &["Outlast {1}{W}", "Each creature you control with a +1/+1 counter on it has first strike."],
            |d, _| {
                outlast(d, "{1}{W}");
                static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::FIRST_STRIKE);
            },
        ),
        // The P/T as Zurgo's Vanguard's power (Scale::PerCreatureYouControl), on both.
        "Seraph of the Masses" => s(
            &["Convoke", "Seraph of the Masses's power and toughness are each equal to the number of creatures you control."],
            |d, _| {
                d.mana_ext.convoke = true;
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = 1;
                st.toughness = 1;
                st.scale = Some(Scale::PerCreatureYouControl);
            },
        ),
        // The counters as Astral Cornucopia's; the tokens as Eumidian Hatchery's.
        "Orochi Hatchery" => s(
            &[
                "This artifact enters with X charge counters on it.",
                "{5}, {T}: Create a 1/1 green Snake creature token for each charge counter on this artifact.",
            ],
            |d, t| {
                d.mana_ext.enters_with_x_kind_counters = true;
                let tokens = Effect::LaneLpJ(LpJEffect::CreateTokensPerKindCounter { def: t.snake_green });
                activated(d, "{5}", true, vec![], vec![tokens]);
            },
        ),
        // The copy as Naga Fleshcrafter's; the counters as Hydras' "enters with X" (read off the
        // card itself, so they're kept on the copy).
        "Altered Ego" => s(
            &[
                "This spell can't be countered.",
                "You may have this creature enter as a copy of any creature on the battlefield, except it enters with X additional +1/+1 counters on it.",
            ],
            |d, _| {
                d.uncounterable = true;
                d.enter_as_copy = true;
                d.enters_with_x_counters = true;
            },
        ),
        _ => None,
    }
}

pub const W3_L6_SCRIPTED: &[&str] = &[
    "Welding Jar",
    "Pinnacle Monk // Mystic Peak",
    "Eiganjo, Seat of the Empire",
    "Axgard Armory",
    "Crack Open",
    "Duskshell Crawler",
    "Ainok Bond-Kin",
    "Seraph of the Masses",
    "Orochi Hatchery",
    "Altered Ego",
];
