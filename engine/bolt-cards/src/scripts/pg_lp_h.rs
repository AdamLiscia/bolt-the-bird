//! Playgroup decks, Mac lane H: Polukranos Reborn // Polukranos, Engine of Ruin (RuricMo's Hail
//! Hydra, NL 130). Conventions: docs/lane-brief.md. Card text: assets/CMD_oracle.json. Tests:
//! tests/pg_lp_h.rs. Engine pieces: bolt-core/src/game/lp_h.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpHEffect;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Cleansing Meditation" => s(
            &[
                "Destroy all enchantments.",
                "Threshold \u{2014} If there are seven or more cards in your graveyard, instead destroy all enchantments, then return all cards in your graveyard destroyed this way to the battlefield.",
            ],
            |d, _| spell(d, vec![], vec![Effect::LaneLpH(LpHEffect::CleansingMeditation)]),
        ),
        "Ecological Appreciation" => s(
            &["Search your library and graveyard for up to four creature cards with different names that each have mana value X or less and reveal them. An opponent chooses two of those cards. Shuffle the chosen cards into your library and put the rest onto the battlefield. Exile Ecological Appreciation."],
            |d, _| {
                let appreciate = Effect::LaneLpH(LpHEffect::EcologicalAppreciation);
                spell(d, vec![], vec![appreciate, Effect::ExileSourceSpell]);
            },
        ),
        "Gargos, Vicious Watcher" => s(
            &[
                "Hydra spells you cast cost {4} less to cast.",
                "Whenever a creature you control becomes the target of a spell, Gargos fights up to one target creature you don't control.",
            ],
            |d, _| {
                d.mana_ext.subtype_spell_discount = Some(("Hydra", 4));
                let fight = up_to(vec![OPP_CREATURE], vec![Effect::Fight(0)]);
                d.triggers.push(Trigger { when: When::YourCreatureBecomesTargetOfSpell, ability: fight });
            },
        ),
        "Genesis Hydra" => s(
            &[
                "When you cast this spell, reveal the top X cards of your library. You may put a nonland permanent card with mana value X or less from among them onto the battlefield. Then shuffle the rest into your library.",
                "This creature enters with X +1/+1 counters on it.",
            ],
            |d, _| {
                on(d, When::YouCastThis, vec![], vec![Effect::LaneLpH(LpHEffect::GenesisHydraReveal)]);
                d.enters_with_x_counters = true;
            },
        ),
        "Grand Crescendo" => s(
            &["Create X 1/1 green and white Citizen creature tokens. Creatures you control gain indestructible until end of turn."],
            |d, t| {
                let indestructible = Effect::GrantAll { who: Who::You, keywords: Keywords::INDESTRUCTIBLE };
                spell(d, vec![], vec![Effect::CreateTokensX { def: t.citizen }, indestructible]);
            },
        ),
        "Hungering Hydra" => s(
            &[
                "This creature enters with X +1/+1 counters on it.",
                "This creature can't be blocked by more than one creature.",
                "Whenever this creature is dealt damage, put that many +1/+1 counters on it.",
            ],
            |d, _| {
                d.enters_with_x_counters = true;
                d.zones.lph_max_one_blocker = true;
                on(d, When::DealtDamage, vec![], vec![Effect::CountersSelfAmount]);
            },
        ),
        "Hydra Broodmaster" => s(
            &[
                "{X}{X}{G}: Monstrosity X.",
                "When this creature becomes monstrous, create X X/X green Hydra creature tokens.",
            ],
            |d, t| {
                activated(d, "{X}{X}{G}", false, vec![], vec![Effect::LaneLpH(LpHEffect::MonstrosityX)]);
                let tokens = LpHEffect::CreateXxTokensAmount { def: t.hydra_x };
                on(d, When::LpHBecomesMonstrous, vec![], vec![Effect::LaneLpH(tokens)]);
            },
        ),
        "Hydra Omnivore" => s(
            &["Whenever this creature deals combat damage to an opponent, it deals that much damage to each other opponent."],
            |d, _| {
                // Fired only with more than two players (two players: there's never "each other
                // opponent"), about the damaged opponent (game/mp_pd.rs).
                let rest = Effect::LaneMpPd(bolt_core::MpPdEffect::ThatMuchToEachOtherOpponent);
                on(d, When::MpPdDealsCombatDamageToOpponent, vec![], vec![rest]);
            },
        ),
        "Kodama of the West Tree" => s(
            &[
                "Modified creatures you control have trample.",
                "Whenever a modified creature you control deals combat damage to a player, search your library for a basic land card, put it onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                static_on(d, Scope::LpHModifiedYourCreatures, false, Keywords::TRAMPLE);
                let land = search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true });
                on(d, When::LpHModifiedYourCreatureDealsCombatDamageToPlayer, vec![], vec![land]);
            },
        ),
        "Mistcutter Hydra" => s(
            &[
                "This spell can't be countered.",
                "Haste, protection from blue",
                "This creature enters with X +1/+1 counters on it.",
            ],
            |d, _| {
                d.uncounterable = true;
                d.keywords = d.keywords.with(Keywords::HASTE);
                static_on(d, Scope::This, false, Keywords::NONE);
                d.statics.last_mut().expect("just added").protection = [false, true, false, false, false];
                d.enters_with_x_counters = true;
            },
        ),
        "Moorland Rescuer" => s(
            &["When this creature dies, return any number of other creature cards with total power X or less from your graveyard to the battlefield, where X is this creature's power. Exile this card."],
            |d, _| on(d, When::Dies, vec![], vec![Effect::LaneLpH(LpHEffect::MoorlandRescuer)]),
        ),
        "Oblivion Ring" => s(
            &[
                "When this enchantment enters, exile another target nonland permanent.",
                "When this enchantment leaves the battlefield, return the exiled card to the battlefield under its owner's control.",
            ],
            |d, _| {
                let other_nonland = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    nonland_permanents: true,
                    other: true,
                    ..Filter::ANY
                };
                on(d, When::Enters, vec![other_nonland], vec![Effect::LaneLpH(LpHEffect::ORingExile(0))]);
                on(d, When::LeavesBattlefield, vec![], vec![Effect::LaneLpH(LpHEffect::ORingReturn)]);
            },
        ),
        "Ondu Inversion // Ondu Skyruins" => s(
            &["Destroy all nonland permanents.", "Back: This land enters tapped.", "Back: {T}: Add {W}."],
            |d, _| {
                spell(d, vec![], vec![Effect::LaneLpH(LpHEffect::DestroyAllNonland)]);
                d.modal_back = true;
                let b = d.back.as_mut().expect("Ondu Skyruins");
                b.enters_tapped = true;
                b.mana = Some(ManaSource::of(&[Color::White]));
            },
        ),
        "Polukranos Reborn // Polukranos, Engine of Ruin" => s(
            &[
                "{6}{W/P}: Transform Polukranos Reborn. Activate only as a sorcery.",
                "Back: Whenever Polukranos or another nontoken Hydra you control dies, create a 3/3 green and white Phyrexian Hydra creature token with reach and a 3/3 green and white Phyrexian Hydra creature token with lifelink.",
            ],
            |d, t| {
                let n = activated(d, "{6}{W}", false, vec![], vec![Effect::TransformSelf]);
                d.activated[n].phyrexian = [1, 0, 0, 0, 0];
                d.activated[n].sorcery = true;
                let hydras = vec![
                    Effect::CreateToken { who: Who::You, def: t.phyrexian_hydra_reach, n: 1 },
                    Effect::CreateToken { who: Who::You, def: t.phyrexian_hydra_lifelink, n: 1 },
                ];
                // "Whenever Polukranos ... dies": the card is front face up once it has left the
                // battlefield (CR 711.8), so that half lives on the front face (game/lp_h.rs).
                on(d, When::LpHDiedTransformed, vec![], hydras.clone());
                let b = d.back.as_mut().expect("Polukranos, Engine of Ruin");
                on(b, When::LpHAnotherNontokenHydraYouControlDies, vec![], hydras);
            },
        ),
        "Primordial Hydra" => s(
            &[
                "This creature enters with X +1/+1 counters on it.",
                "At the beginning of your upkeep, double the number of +1/+1 counters on this creature.",
                "This creature has trample as long as it has ten or more +1/+1 counters on it.",
            ],
            |d, _| {
                d.enters_with_x_counters = true;
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::DoubleCountersSelf]);
                static_on(d, Scope::This, false, Keywords::TRAMPLE);
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::CountersAtLeast(10));
            },
        ),
        "Protean Hydra" => s(
            &[
                "This creature enters with X +1/+1 counters on it.",
                "If damage would be dealt to this creature, prevent that damage and remove that many +1/+1 counters from it.",
                "Whenever a +1/+1 counter is removed from this creature, put two +1/+1 counters on it at the beginning of the next end step.",
            ],
            |d, _| {
                d.enters_with_x_counters = true;
                d.zones.lph_protean = true;
                let later = Effect::LaneLpH(LpHEffect::TwoCountersPerRemovedAtNextEndStep);
                on(d, When::LpHPlusCountersRemoved, vec![], vec![later]);
            },
        ),
        "Radiant Grove" => s(&["This land enters tapped."], |d, _| {
            // Its mana ability is its land types' (Forest Plains), the reminder text.
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Green, Color::White]));
        }),
        "Steelbane Hydra" => s(
            &[
                "This creature enters with X +1/+1 counters on it.",
                "{2}{G}, Remove a +1/+1 counter from this creature: Destroy target artifact or enchantment.",
            ],
            |d, _| {
                d.enters_with_x_counters = true;
                let n = activated(d, "{2}{G}", false, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
                d.activated[n].remove_plus_counters = 1;
            },
        ),
        "The Wind Crystal" => s(
            &[
                "White spells you cast cost {1} less to cast.",
                "If you would gain life, you gain twice that much life instead.",
                "{4}{W}{W}, {T}: Creatures you control gain flying and lifelink until end of turn.",
            ],
            |d, _| {
                d.mana_ext.colored_spell_discount = Some(([true, false, false, false, false], 1));
                d.life_gain_doubled = true;
                let grant = Effect::GrantAll { who: Who::You, keywords: Keywords::FLYING.with(Keywords::LIFELINK) };
                activated(d, "{4}{W}{W}", true, vec![], vec![grant]);
            },
        ),
        _ => None,
    }
}

pub const PG_LP_H_SCRIPTED: &[&str] = &[
    "Cleansing Meditation",
    "Ecological Appreciation",
    "Gargos, Vicious Watcher",
    "Genesis Hydra",
    "Grand Crescendo",
    "Hungering Hydra",
    "Hydra Broodmaster",
    "Hydra Omnivore",
    "Kodama of the West Tree",
    "Mistcutter Hydra",
    "Moorland Rescuer",
    "Oblivion Ring",
    "Ondu Inversion // Ondu Skyruins",
    "Polukranos Reborn // Polukranos, Engine of Ruin",
    "Primordial Hydra",
    "Protean Hydra",
    "Radiant Grove",
    "Steelbane Hydra",
    "The Wind Crystal",
];
