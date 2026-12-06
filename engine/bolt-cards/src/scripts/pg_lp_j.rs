//! Playgroup decks, Mac lane J: Jetmir, Nexus of Revels (Adam's Jetmir, NL 225). Conventions:
//! docs/lane-brief.md. Card text: assets/CMD_oracle.json. Tests: tests/pg_lp_j.rs. Engine pieces:
//! bolt-core/src/game/lp_j.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpJEffect;

fn lane(e: LpJEffect) -> Effect {
    Effect::LaneLpJ(e)
}

/// A static on `scope` giving +`power`/+`toughness` and `keywords`, with `condition`.
fn anthem(
    d: &mut CardDef,
    scope: Scope,
    power: i32,
    toughness: i32,
    keywords: Keywords,
    condition: Option<StaticCondition>,
) {
    static_on(d, scope, false, keywords);
    let st = d.statics.last_mut().expect("just added");
    st.power = power;
    st.toughness = toughness;
    st.condition = condition;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Anim Pakal, Thousandth Moon" => s(
            &["Whenever you attack with one or more non-Gnome creatures, put a +1/+1 counter on Anim Pakal, then create X 1/1 colorless Gnome artifact creature tokens that are tapped and attacking, where X is the number of +1/+1 counters on Anim Pakal."],
            |d, t| {
                let gnomes = lane(LpJEffect::CreateTokensAttackingPerSourceCounters { def: t.gnome });
                on(d, When::LpJYouAttackWithNonSubtype("Gnome"), vec![], vec![Effect::CountersSelf { n: 1 }, gnomes]);
            },
        ),
        "Assemble the Legion" => s(
            &["At the beginning of your upkeep, put a muster counter on this enchantment. Then create a 1/1 red and white Soldier creature token with haste for each muster counter on this enchantment."],
            |d, t| {
                // Muster counters are its own kind of counter (`Object::kind_counters`).
                let soldiers = lane(LpJEffect::CreateTokensPerKindCounter { def: t.soldier_rw_haste });
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::KindCounterSelf(1), soldiers]);
            },
        ),
        "Awakening Zone" => s(
            &["At the beginning of your upkeep, you may create a 0/1 colorless Eldrazi Spawn creature token. It has \"Sacrifice this token: Add {C}.\""],
            |d, t| {
                let spawn = Effect::CreateToken { who: Who::You, def: t.eldrazi_spawn, n: 1 };
                may(d, When::Upkeep { your_turn_only: true }, vec![], vec![spawn]);
            },
        ),
        "Cryptolith Rite" => s(&["Creatures you control have \"{T}: Add one mana of any color.\""], |d, _| {
            d.creatures_tap_any_color = true; // as Enduring Vitality
        }),
        "Deranged Hermit" => s(
            &[
                "Echo {3}{G}{G}",
                "When this creature enters, create four 1/1 green Squirrel creature tokens.",
                "Squirrel creatures get +1/+1.",
            ],
            |d, t| {
                let echo = ManaCost::parse("{3}{G}{G}").expect("cost");
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Echo(echo)]);
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.squirrel, n: 4 }]);
                anthem(d, Scope::LpJSubtypeCreatures("Squirrel"), 1, 1, Keywords::NONE, None);
            },
        ),
        "Epic Struggle" => s(
            &["At the beginning of your upkeep, if you control twenty or more creatures, you win the game."],
            |d, _| {
                let twenty = Condition::LpJControlCreaturesAtLeast(20);
                conditional(d, When::Upkeep { your_turn_only: true }, twenty, vec![], vec![Effect::WinTheGame]);
            },
        ),
        "Glare of Subdual" => s(&["Tap an untapped creature you control: Tap target artifact or creature."], |d, _| {
            let artifact_or_creature = Filter {
                players: false,
                planeswalkers: false,
                artifacts: true,
                ..Filter::ANY
            };
            let n = activated(d, "", false, vec![artifact_or_creature], vec![Effect::Tap(0)]);
            d.activated[n].tap_named_permanent = Some(YOUR_CREATURE); // as Earthcraft
        }),
        "Hour of Reckoning" => s(&["Convoke", "Destroy all nontoken creatures."], |d, _| {
            d.mana_ext.convoke = true;
            spell(d, vec![], vec![lane(LpJEffect::DestroyAllNontokenCreatures)]);
        }),
        "Jetmir, Nexus of Revels" => s(
            &[
                "Creatures you control get +1/+0 and have vigilance as long as you control three or more creatures.",
                "Creatures you control also get +1/+0 and have trample as long as you control six or more creatures.",
                "Creatures you control also get +1/+0 and have double strike as long as you control nine or more creatures.",
            ],
            |d, _| {
                for (n, k) in [(3, Keywords::VIGILANCE), (6, Keywords::TRAMPLE), (9, Keywords::DOUBLE_STRIKE)] {
                    let at_least = StaticCondition::LpJControlCreaturesAtLeast(n);
                    anthem(d, Scope::YourCreatures, 1, 0, k, Some(at_least));
                }
            },
        ),
        "March of Souls" => s(
            &["Destroy all creatures. They can't be regenerated. For each creature destroyed this way, its controller creates a 1/1 white Spirit creature token with flying."],
            |d, t| {
                let march = LpJEffect::DestroyAllCreaturesNoRegenTokenPerDestroyed { def: t.spirit };
                spell(d, vec![], vec![lane(march)]);
            },
        ),
        "Marisi, Breaker of the Coil" => s(
            &[
                "Your opponents can't cast spells during combat.",
                "Whenever a creature you control deals combat damage to a player, goad each creature that player controls.",
            ],
            |d, _| {
                d.zones.lpj_opponents_cant_cast_during_combat = true;
                let goad = lane(LpJEffect::GoadEachCreatureOpponentControls);
                on(d, When::YourCreatureDealsCombatDamageToPlayer, vec![], vec![goad]);
            },
        ),
        "Shaman of Forgotten Ways" => s(
            &[
                "{T}: Add two mana in any combination of colors. Spend this mana only to cast creature spells.",
                "Formidable \u{2014} {9}{G}{G}, {T}: Each player's life total becomes the number of creatures they control. Activate only if creatures you control have total power 8 or greater.",
            ],
            |d, _| {
                // One ability per combination (as Somberwald Sage's one per color): two of a color,
                // or one each of two colors.
                for (i, a) in Color::ALL.into_iter().enumerate() {
                    for b in Color::ALL.into_iter().skip(i) {
                        let mana = if a == b {
                            vec![Effect::AddCreatureSpellMana(2, a)]
                        } else {
                            vec![Effect::AddCreatureSpellMana(1, a), Effect::AddCreatureSpellMana(1, b)]
                        };
                        activated(d, "", true, vec![], mana);
                    }
                }
                let n = activated(d, "{9}{G}{G}", true, vec![], vec![Effect::LifeBecomesCreatureCount]);
                d.activated[n].lpj_min_total_power = 8;
            },
        ),
        "Thunderfoot Baloth" => s(
            &["Lieutenant \u{2014} As long as you control your commander, this creature gets +2/+2 and other creatures you control get +2/+2 and have trample."],
            |d, _| {
                // Trample is a keyword line, set from the card text.
                let commander = Some(StaticCondition::LpJControlCommander);
                anthem(d, Scope::This, 2, 2, Keywords::NONE, commander);
                anthem(d, Scope::OtherYourCreatures, 2, 2, Keywords::TRAMPLE, commander);
            },
        ),
        "Urabrask the Hidden" => s(
            &["Creatures you control have haste.", "Creatures your opponents control enter tapped."],
            |d, _| {
                static_on(d, Scope::YourCreatures, false, Keywords::HASTE);
                d.opponents_creatures_enter_tapped = true; // as Authority of the Consuls
            },
        ),
        _ => None,
    }
}

pub const PG_LP_J_SCRIPTED: &[&str] = &[
    "Anim Pakal, Thousandth Moon",
    "Assemble the Legion",
    "Awakening Zone",
    "Cryptolith Rite",
    "Deranged Hermit",
    "Epic Struggle",
    "Glare of Subdual",
    "Hour of Reckoning",
    "Jetmir, Nexus of Revels",
    "March of Souls",
    "Marisi, Breaker of the Coil",
    "Shaman of Forgotten Ways",
    "Thunderfoot Baloth",
    "Urabrask the Hidden",
];
