//! Wanted batch 12-14, lane A: cards from decks 1-11 missing from the CMD pool, card-only (no
//! engine-core changes). Card text: assets/CMD_oracle_ext.json. Tests: tests/wanted_a.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpDEffect;
use bolt_core::LpPaEffect;

/// "target permanent": any permanent, lands included (as pg_d3.rs).
const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Seal of Cleansing.
        "Seal of Primordium" => s(&["Sacrifice this enchantment: Destroy target artifact or enchantment."], |d, _| {
            let n = activated(d, "", false, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        // Phyrexian Swarmlord's token (1/1 green Phyrexian Insect with infect).
        "Carrion Call" => s(
            &["Create two 1/1 green Phyrexian Insect creature tokens with infect."],
            |d, t| {
                spell(
                    d,
                    vec![],
                    vec![Effect::CreateToken {
                        who: Who::You,
                        def: t.phyrexian_insect_infect,
                        n: 2,
                    }],
                );
            },
        ),
        // Urza's Cave's colorless land and sacrifice-search; the "a Forest card and a Plains card"
        // are two picks, each the player's (a Forest Plains card can fill either, never both).
        "Krosan Verge" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {C}.",
                "{2}, {T}, Sacrifice this land: Search your library for a Forest card and a Plains card, put them onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource {
                    colorless: true,
                    ..ManaSource::default()
                });
                let to = SearchTo::Battlefield { tapped: true };
                let forest = SearchFor::LandTypes {
                    types: land_types(&["Forest"]),
                    basic: false,
                };
                let plains = SearchFor::LandTypes {
                    types: land_types(&["Plains"]),
                    basic: false,
                };
                let n = activated(d, "{2}", true, vec![], vec![search(forest, to), search(plains, to)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // As Vishgraz, the Doomhive's "+1/+1 for each poison counter your opponents have".
        "Mycosynth Fiend" => s(
            &["This creature gets +1/+1 for each poison counter your opponents have."],
            |d, _| d.gr_pc.pt_per_opponents_poison = true,
        ),
        // Mana Confluence's life-cost mana; the rest as Griselbrand's life costs and Grim Monolith's
        // untap.
        "Staff of Compleation" => s(
            &[
                "{T}, Pay 1 life: Destroy target permanent you own.",
                "{T}, Pay 2 life: Add one mana of any color.",
                "{T}, Pay 3 life: Proliferate.",
                "{T}, Pay 4 life: Draw a card.",
                "{5}: Untap this artifact.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                d.mana_ext.mana_life_cost = 2;
                let yours = Filter {
                    owned_by_you: true,
                    ..PERMANENT
                };
                let n = activated(d, "", true, vec![yours], vec![Effect::Destroy(0)]);
                d.activated[n].life = 1;
                let n = activated(d, "", true, vec![], vec![Effect::Proliferate]);
                d.activated[n].life = 3;
                let n = activated(d, "", true, vec![], vec![draw(1)]);
                d.activated[n].life = 4;
                activated(d, "{5}", false, vec![], vec![Effect::UntapSelf]);
            },
        ),
        // As Sword of Fire and Ice; Harnfel's "exile the top two ... You may play those cards this
        // turn" and Explore's extra land.
        "Sword of Forge and Frontier" => s(
            &[
                "Equipped creature gets +2/+2 and has protection from red and from green.",
                "Whenever equipped creature deals combat damage to a player, exile the top two cards of your library. You may play those cards this turn. You may play an additional land this turn.",
                "Equip {2}",
            ],
            |d, _| {
                attached(d, false, 2, 2, Keywords::NONE);
                // WUBRG: red and green (CR 702.16).
                d.statics.last_mut().expect("just added").protection = [false, false, false, true, true];
                let effects = vec![Effect::ExileTopToPlayThisTurn(2), Effect::ExtraLandThisTurn];
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], effects);
                equip(d, "{2}");
            },
        ),
        // As Reanimate (any graveyard, under your control), then Proliferate.
        "Vat Emergence" => s(
            &["Put target creature card from a graveyard onto the battlefield under your control. Proliferate."],
            |d, _| {
                let card = graveyard_cards(true, Controller::Any);
                spell(d, vec![card], vec![Effect::Reanimate(0), Effect::Proliferate]);
            },
        ),
        // Flying and trample from the oracle. A modal dies trigger (on_modal); the first mode is
        // Reckless Impulse's.
        "Atsushi, the Blazing Sky" => s(
            &[
                "When Atsushi dies, choose one \u{2014}",
                "\u{2022} Exile the top two cards of your library. Until the end of your next turn, you may play those cards.",
                "\u{2022} Create three Treasure tokens.",
            ],
            |d, t| {
                let treasures = Effect::CreateToken {
                    who: Who::You,
                    def: t.treasure,
                    n: 3,
                };
                on_modal(
                    d,
                    When::Dies,
                    None,
                    vec![
                        Ability::new(vec![], vec![Effect::ExileTopToPlayAll(2)]),
                        Ability::new(vec![], vec![treasures]),
                    ],
                );
            },
        ),
        // Intervening "if" (CR 603.4) as a trigger condition; Lathliss's 5/5 red flying Dragon.
        "Dragonmaster Outcast" => s(
            &["At the beginning of your upkeep, if you control six or more lands, create a 5/5 red Dragon creature token with flying."],
            |d, t| {
                let dragon = Effect::CreateToken {
                    who: Who::You,
                    def: t.red_dragon_5,
                    n: 1,
                };
                conditional(
                    d,
                    When::Upkeep { your_turn_only: true },
                    Condition::ControlLandsAtLeast(6),
                    vec![],
                    vec![dragon],
                );
            },
        ),
        // Flying from the oracle. Gain control for good, as Piper of the Swarm's (lane PA).
        "Keiga, the Tide Star" => s(&["When Keiga dies, gain control of target creature."], |d, _| {
            on(d, When::Dies, vec![CREATURE], vec![Effect::LaneLpPa(LpPaEffect::GainControl(0))]);
        }),
        // Flying from the oracle.
        "Rapacious Dragon" => s(&["When this creature enters, create two Treasure tokens."], |d, t| {
            on(
                d,
                When::Enters,
                vec![],
                vec![Effect::CreateToken {
                    who: Who::You,
                    def: t.treasure,
                    n: 2,
                }],
            );
        }),
        // Riot as Spider-Punk's (the player chooses counter or haste); Electrolyze's divided damage;
        // "Activate only if" as `lpa_only_if` with The Ozolith's `SourceHasCounters`.
        "Skarrgan Hellkite" => s(
            &[
                "Riot",
                "{3}{R}: This creature deals 2 damage divided as you choose among one or two targets. Activate only if this creature has a +1/+1 counter on it.",
            ],
            |d, _| {
                d.gr_pc.riot = true;
                let n = activated(d, "{3}{R}", false, vec![Filter::ANY, Filter::ANY], vec![Effect::DividedDamage]);
                d.activated[n].ability.min_targets = Some(1);
                d.activated[n].ability.divide = 2;
                d.activated[n].lpa_only_if = Some(Condition::SourceHasCounters);
            },
        ),
        // As Dragonback Assault's: Recipient::EachCreatureAndPlaneswalker.
        "Storm's Wrath" => s(
            &["Storm's Wrath deals 4 damage to each creature and each planeswalker."],
            |d, _| spell(d, vec![], vec![damage(4, Recipient::EachCreatureAndPlaneswalker)]),
        ),
        // Changeling as Morophon; the may-counter as Forgotten Ancient's.
        "Taurean Mauler" => s(
            &[
                "Changeling",
                "Whenever an opponent casts a spell, you may put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                d.changeling = true;
                may(d, When::OpponentCasts, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        // Flying from the oracle. Scalelord Reckoner's trigger; "that player" is the targeting
        // spell's or ability's controller (the trigger's `about`, more than two players).
        "Thunderbreak Regent" => s(
            &["Whenever a Dragon you control becomes the target of a spell or ability an opponent controls, this creature deals 3 damage to that player."],
            |d, _| {
                let when = When::LpUSubtypeYouControlTargetedByOpponent("Dragon");
                on(d, when, vec![], vec![damage(3, Recipient::OpponentThatPlayer)]);
            },
        ),
        // As Commune with Lava, with Nature's Rhythm's {X} harmonize.
        "Zenith Festival" => s(
            &[
                "Exile the top X cards of your library. You may play them until the end of your next turn.",
                "Harmonize {X}{R}{R}",
            ],
            |d, _| {
                spell(d, vec![], vec![Effect::LaneLpD(LpDEffect::ExileTopXToPlayUntilNextTurn)]);
                harmonize(d, "{X}{R}{R}");
            },
        ),
        _ => None,
    }
}

pub const WANTED_A_SCRIPTED: &[&str] = &[
    "Seal of Primordium",
    "Carrion Call",
    "Krosan Verge",
    "Mycosynth Fiend",
    "Staff of Compleation",
    "Sword of Forge and Frontier",
    "Vat Emergence",
    "Atsushi, the Blazing Sky",
    "Dragonmaster Outcast",
    "Keiga, the Tide Star",
    "Rapacious Dragon",
    "Skarrgan Hellkite",
    "Storm's Wrath",
    "Taurean Mauler",
    "Thunderbreak Regent",
    "Zenith Festival",
];
