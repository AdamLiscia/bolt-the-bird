//! Cards push 3, desktop lane D13: NL precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_d13.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{GrowPdEffect, LpPaEffect};
use bolt_core::LpPbEffect;

/// Unearth (CR 702.84), as Perennial Behemoth's (pg_b).
fn unearth(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![Effect::Unearth]);
    d.activated[n].from_graveyard = true;
    d.activated[n].sorcery = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Ray of Distortion" => s(&["Destroy target artifact or enchantment.", "Flashback {4}{W}{W}"], |d, _| {
            d.flashback = ManaCost::parse("{4}{W}{W}");
            spell(d, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
        }),
        // As Lord of the Unreal.
        "Drogskol Captain" => s(&["Other Spirit creatures you control get +1/+1 and have hexproof."], |d, _| {
            lord(d, "Spirit");
            d.statics.last_mut().expect("the Spirit static").keywords = Keywords::HEXPROOF;
        }),
        // "Sliver creatures you control": this one and the others.
        "Bonescythe Sliver" => s(&["Sliver creatures you control have double strike."], |d, _| {
            static_on(d, Scope::This, false, Keywords::DOUBLE_STRIKE);
            static_on(d, Scope::OtherYourSubtype("Sliver"), false, Keywords::DOUBLE_STRIKE);
        }),
        "Striking Sliver" => s(&["Sliver creatures you control have first strike."], |d, _| {
            static_on(d, Scope::This, false, Keywords::FIRST_STRIKE);
            static_on(d, Scope::OtherYourSubtype("Sliver"), false, Keywords::FIRST_STRIKE);
        }),
        // Mountaincycling as Angel of the Ruins' plainscycling.
        "Chartooth Cougar" => s(&["{R}: This creature gets +1/+0 until end of turn.", "Mountaincycling {2}"], |d, _| {
            activated(d, "{R}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
            let mountain = SearchFor::LandTypes { types: land_types(&["Mountain"]), basic: false };
            let n = activated(d, "{2}", false, vec![], vec![search(mountain, SearchTo::Hand)]);
            d.activated[n].from_hand_discard = true;
            d.activated[n].cycling = true;
        }),
        // Madness as Markov Baron's.
        "Big Game Hunter" => s(
            &[
                "When this creature enters, destroy target creature with power 4 or greater. It can't be regenerated.",
                "Madness {B}",
            ],
            |d, _| {
                let big = Filter { creature_min_power: Some(4), ..CREATURE };
                on(d, When::Enters, vec![big], vec![Effect::DestroyNoRegen(0)]);
                d.mana_ext.madness = Some(ManaCost::parse("{B}").expect("cost"));
                on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
            },
        ),
        // Exalted as pg_d1's helper.
        "Qasali Pridemage" => s(&["Exalted", "{1}, Sacrifice this creature: Destroy target artifact or enchantment."], |d, _| {
            on(d, When::YouAttack, vec![], vec![Effect::Exalted]);
            let n = activated(d, "{1}", false, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        // As a renew ability.
        "Scavenged Brawler" => s(
            &["{5}, Exile this card from your graveyard: Choose target creature. Put four +1/+1 counters, a flying counter, a vigilance counter, a trample counter, and a lifelink counter on that creature. Activate only as a sorcery."],
            |d, _| {
                let keywords = Keywords::FLYING
                    .with(Keywords::VIGILANCE)
                    .with(Keywords::TRAMPLE)
                    .with(Keywords::LIFELINK);
                renew(
                    d,
                    "{5}",
                    vec![CREATURE],
                    vec![Effect::Counters { slot: 0, n: 4 }, Effect::KeywordCounter { slot: 0, keywords }],
                );
            },
        ),
        "Ethersworn Sphinx" => s(&["Affinity for artifacts", "Cascade"], |d, _| {
            d.reduction = Some(Reduction::PerArtifactYouControl);
            on(d, When::CastThisSpell, vec![], vec![Effect::Cascade]);
        }),
        // The sacrifice as Innocent Blood's.
        "Lokhust Heavy Destroyer" => s(
            &[
                "Enmitic Exterminator — When this creature enters, each player sacrifices a creature of their choice.",
                "Unearth {5}{B}{B}{B}",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::GrowPd(GrowPdEffect::EachPlayerSacrificesCreatureTogether)]);
                unearth(d, "{5}{B}{B}{B}");
            },
        ),
        // As Past in Flames.
        "Backdraft Hellkite" => s(
            &["Whenever this creature attacks, each instant and sorcery card in your graveyard gains flashback until end of turn. The flashback cost is equal to its mana cost."],
            |d, _| on(d, When::Attacks, vec![], vec![Effect::LaneLpPa(LpPaEffect::InstantsSorceriesGainFlashback)]),
        ),
        "Bessie, the Doctor's Roadster" => s(
            &["Whenever Bessie attacks, another target legendary creature can't be blocked this turn.", "Crew 2"],
            |d, _| {
                let legend = Filter { other: true, legendary_only: true, ..CREATURE };
                on(d, When::Attacks, vec![legend], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
            },
        ),
        "Intelligence Bobblehead" => s(
            &["{T}: Add one mana of any color.", "{5}, {T}: Draw X cards, where X is the number of Bobbleheads you control."],
            |d, _| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                const ONE: &Effect = &Effect::Draw { who: Who::You, n: 1 };
                let cards = Effect::LaneLpPb(LpPbEffect::PerSubtypeYouControl { sub: "Bobblehead", mult: 1, e: ONE });
                activated(d, "{5}", true, vec![], vec![cards]);
            },
        ),
        // As The Grand Evolution's second chapter.
        "Verdurous Gearhulk" => s(
            &["When this creature enters, distribute four +1/+1 counters among any number of target creatures you control."],
            |d, _| {
                let mut four = up_to(vec![YOUR_CREATURE; 4], vec![Effect::DividedCounters]);
                four.divide = 4;
                d.triggers.push(Trigger { when: When::Enters, ability: four });
            },
        ),
        // The cycling cost's X as Shark Typhoon's; "up to X" as Kozilek's Command's (at most twelve).
        "Rampaging War Mammoth" => s(
            &["Cycling {X}{2}{R}", "When you cycle this card, destroy up to X target artifacts."],
            |d, _| {
                let n = activated(d, "{X}{2}{R}", false, vec![], vec![draw(1)]);
                d.activated[n].from_hand_discard = true;
                d.activated[n].cycling = true;
                const UP_TO: u8 = 12;
                let artifact = Filter { up_to_x: true, ..ARTIFACT };
                d.triggers.push(Trigger {
                    when: When::YouCycleThis,
                    ability: up_to(vec![artifact; UP_TO as usize], (0..UP_TO).map(Effect::Destroy).collect()),
                });
            },
        ),
        "Colossal Whale" => s(
            &["Whenever this creature attacks, you may exile target creature defending player controls until this creature leaves the battlefield."],
            |d, _| {
                let theirs = Filter { mp_that_player: true, ..OPP_CREATURE };
                may(d, When::Attacks, vec![theirs], vec![Effect::ExileUntilSourceLeaves(0)]);
            },
        ),
        // The Enchantress is no enchantment: the "other" enchantments are all of them.
        "Yavimaya Enchantress" => s(&["This creature gets +1/+1 for each enchantment on the battlefield."], |d, _| {
            static_on(d, Scope::This, false, Keywords::NONE);
            let st = d.statics.last_mut().expect("just added");
            st.scale = Some(Scale::PerOtherEnchantmentOnBattlefield);
            st.power = 1;
            st.toughness = 1;
        }),
        "Everything Pizza" => s(
            &[
                "When this artifact enters, search your library for a basic land card, reveal it, put it into your hand, then shuffle.",
                "{2}{W}{U}{B}{R}{G}, {T}, Sacrifice this artifact: Target player gains 3 life and draws a card. Each of your opponents discards a card. This artifact deals 3 damage to any target. Put three +1/+1 counters on up to one target creature.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
                let effects = vec![
                    Effect::GainLife { who: Who::TargetPlayer(0), n: 3 },
                    Effect::Draw { who: Who::TargetPlayer(0), n: 1 },
                    Effect::Discard { who: Who::EachOpponent, n: 1 },
                    damage(3, Recipient::Target(1)),
                    Effect::Counters { slot: 2, n: 3 },
                ];
                let n = activated(d, "{2}{W}{U}{B}{R}{G}", true, vec![Filter::PLAYER, Filter::ANY, CREATURE], effects);
                d.activated[n].sacrifice_self = true;
                d.activated[n].ability.min_targets = Some(2);
            },
        ),
        // The graveyard cast as an escape that exiles no other cards: the same alternative cost
        // from the graveyard, and the Aura isn't exiled afterwards.
        "Raffine's Guidance" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +1/+1.",
                "You may cast this card from your graveyard by paying {2}{W} rather than paying its mana cost.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 1, 1, Keywords::NONE);
                d.mana_ext.escape = Some((ManaCost::parse("{2}{W}").expect("cost"), 0, 0));
            },
        ),
        // Ravenous as Jacked Rabbit's; "that many": the combat damage is the trigger's amount.
        "Tervigon" => s(
            &[
                "Ravenous",
                "Spawn Termagants \u{2014} Whenever this creature deals combat damage to a player, create that many 1/1 green Tyranid creature tokens.",
            ],
            |d, t| {
                d.enters_with_x_counters = true;
                conditional(d, When::Enters, Condition::XAtLeast(5), vec![], vec![draw(1)]);
                let spawn = Effect::CreateTokensAmount { def: t.grown("tyranid_1_1_green") };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![spawn]);
            },
        ),
        // Harridan is a Tyranid itself, so its own hits are the subtype trigger's too.
        "Tyranid Harridan" => s(
            &[
                "Flying, ward {4}",
                "Shrieking Gargoyles — Whenever this creature or another Tyranid you control deals combat damage to a player, create a 1/1 blue Tyranid Gargoyle creature token with flying.",
            ],
            |d, t| {
                d.keywords = d.keywords.with(Keywords::FLYING);
                d.ward = ManaCost::parse("{4}");
                let gargoyle = Effect::CreateToken { who: Who::You, def: t.grown("tyranid_gargoyle_1_1_blue_flying"), n: 1 };
                on(d, When::LpPYourSubtypeDealsCombatDamageToPlayer("Tyranid"), vec![], vec![gargoyle]);
            },
        ),
        "Sand Scout" => s(
            &[
                "When this creature enters, if an opponent controls more lands than you, search your library for a Desert card, put it onto the battlefield tapped, then shuffle.",
                "Whenever one or more land cards are put into your graveyard from anywhere, create a 1/1 red, green, and white Sand Warrior creature token. This ability triggers only once each turn.",
            ],
            |d, t| {
                let desert = search(SearchFor::AnySubtype(&["Desert"]), SearchTo::Battlefield { tapped: true });
                conditional(d, When::Enters, Condition::OpponentControlsMoreLands, vec![], vec![desert]);
                let warrior = Effect::CreateToken { who: Who::You, def: t.grown("sand_warrior_1_1_red_green_white"), n: 1 };
                on(d, When::LandCardsToYourGraveyard, vec![], vec![Effect::OnlyOnceEachTurn, warrior]);
            },
        ),
        _ => None,
    }
}

pub const W3_D13_SCRIPTED: &[&str] = &[
    "Ray of Distortion",
    "Drogskol Captain",
    "Bonescythe Sliver",
    "Striking Sliver",
    "Chartooth Cougar",
    "Big Game Hunter",
    "Qasali Pridemage",
    "Scavenged Brawler",
    "Ethersworn Sphinx",
    "Lokhust Heavy Destroyer",
    "Backdraft Hellkite",
    "Bessie, the Doctor's Roadster",
    "Intelligence Bobblehead",
    "Verdurous Gearhulk",
    "Rampaging War Mammoth",
    "Colossal Whale",
    "Yavimaya Enchantress",
    "Everything Pizza",
    "Raffine's Guidance",
    "Tervigon",
    "Tyranid Harridan",
    "Sand Scout",
];
