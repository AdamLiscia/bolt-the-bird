//! Playgroup decks, Mac lane S round 15: Galadriel, Light of Valinor (NL 470, DonSpider). Held as
//! needs core: Faerie Artisans, Felidar Retreat, Lae'zel, Rally the Galadhrim. Conventions:
//! docs/lane-brief.md. Card text: assets/PG_oracle.json (in the CMD pool). Tests: tests/pg_s15.rs.
//! Engine pieces: bolt-core/src/game/s15.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::S15Effect;

/// "Alliance — Whenever another creature you control enters, choose one that hasn't been chosen
/// this turn —" with these modes.
fn alliance_once_each(d: &mut CardDef, modes: Vec<Ability>) {
    on_modal(d, When::AnotherCreatureYouControlEnters, None, modes);
    d.modes_once_each_turn = true;
}

const ALLIANCE_ONCE: &str =
    "Alliance \u{2014} Whenever another creature you control enters, choose one that hasn't been chosen this turn \u{2014}";

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Arwen, Weaver of Hope" => s(
            &["Each other creature you control enters with a number of additional +1/+1 counters on it equal to Arwen's toughness."],
            |d, _| d.mana_ext.others_enter_with_toughness_counters = true,
        ),
        "Aura Mutation" => s(
            &["Destroy target enchantment. Create X 1/1 green Saproling creature tokens, where X is that enchantment's mana value."],
            |d, t| {
                let ench = Filter { players: false, creatures: false, planeswalkers: false, enchantments: true, ..Filter::ANY };
                let e = S15Effect::DestroySlotTokensPerManaValue { slot: 0, def: t.saproling };
                spell(d, vec![ench], vec![Effect::LaneS15(e)]);
            },
        ),
        "Brigid, Clachan's Heart // Brigid, Doun's Mind" => s(
            &[
                "Whenever this creature enters or transforms into Brigid, Clachan's Heart, create a 1/1 green and white Kithkin creature token.",
                "At the beginning of your first main phase, you may pay {G}. If you do, transform Brigid.",
                "Back: {T}: Add X {G} or X {W}, where X is the number of other creatures you control.",
                "Back: At the beginning of your first main phase, you may pay {W}. If you do, transform Brigid.",
            ],
            |d, t| {
                for when in [When::Enters, When::TransformsIntoThisFace] {
                    on(d, when, vec![], vec![Effect::CreateToken { who: Who::You, def: t.kithkin, n: 1 }]);
                }
                let pay_g = Effect::MayPay(ManaCost::parse("{G}").expect("cost"));
                on(d, When::FirstMainPhaseYourTurn, vec![], vec![pay_g, Effect::TransformSelf]);
                let b = d.back.as_mut().expect("Brigid, Doun's Mind");
                // "X {G} or X {W}": one ability per color, chosen as it's activated.
                for c in [Color::Green, Color::White] {
                    activated(b, "", true, vec![], vec![Effect::LaneS15(S15Effect::AddPerOtherCreature(c))]);
                }
                let pay_w = Effect::MayPay(ManaCost::parse("{W}").expect("cost"));
                on(b, When::FirstMainPhaseYourTurn, vec![], vec![pay_w, Effect::TransformSelf]);
            },
        ),
        "Damning Verdict" => s(&["Destroy all creatures with no counters on them."], |d, _| {
            spell(d, vec![], vec![Effect::LaneS15(S15Effect::DestroyAllCreaturesWithoutCounters)])
        }),
        "Danny Pink" => s(
            &[
                "Mentor",
                "Creatures you control have \"Whenever one or more counters are put on this creature for the first time each turn, draw a card.\"",
            ],
            |d, _| {
                let lesser = Filter { attacking: true, power_less_than_source: true, ..CREATURE };
                on(d, When::Attacks, vec![lesser], vec![Effect::Counters { slot: 0, n: 1 }]);
                // Each creature's own trigger, as one on Danny Pink per creature it fires for.
                on(d, When::FirstCountersOnYourCreatureThisTurn, vec![], vec![draw(1)]);
            },
        ),
        "Elven Chorus" => s(
            &[
                "You may look at the top card of your library any time.",
                "You may cast creature spells from the top of your library.",
                "Creatures you control have \"{T}: Add one mana of any color.\"",
            ],
            |d, _| {
                d.top_spells_creatures = true; // looking at the top card is information only
                d.creatures_tap_any_color = true;
            },
        ),
        "Gala Greeters" => s(
            &[ALLIANCE_ONCE, "\u{2022} Put a +1/+1 counter on this creature.", "\u{2022} Create a tapped Treasure token.", "\u{2022} You gain 2 life."],
            |d, t| {
                alliance_once_each(
                    d,
                    vec![
                        Ability::new(vec![], vec![Effect::CountersSelf { n: 1 }]),
                        Ability::new(vec![], vec![Effect::CreateTokensTapped { def: t.treasure, n: 1 }]),
                        Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]),
                    ],
                );
            },
        ),
        "Galadhrim Ambush" => s(
            &[
                "Create X 1/1 green Elf Warrior creature tokens, where X is the number of attacking creatures.",
                "Prevent all combat damage that would be dealt this turn by non-Elf creatures.",
            ],
            |d, t| {
                let make = S15Effect::CreateTokensPerAttackingCreature { def: t.elf_warrior };
                spell(d, vec![], vec![Effect::LaneS15(make), Effect::PreventCombatDamageExceptSubtype("Elf")]);
            },
        ),
        "Galadriel, Light of Valinor" => s(
            &[ALLIANCE_ONCE, "\u{2022} Add {G}{G}{G}.", "\u{2022} Put a +1/+1 counter on each creature you control.", "\u{2022} Scry 2, then draw a card."],
            |d, _| {
                alliance_once_each(
                    d,
                    vec![
                        Ability::new(vec![], vec![Effect::AddMana { color: Color::Green, n: 3 }]),
                        Ability::new(vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }]),
                        Ability::new(vec![], vec![Effect::Scry { n: 2 }, draw(1)]),
                    ],
                );
            },
        ),
        "Irenicus's Vile Duplication" => s(
            &["Create a token that's a copy of target creature you control, except the token has flying and it isn't legendary."],
            |d, _| {
                let copy = Effect::TokenCopyOfSlot { slot: 0, subtype: None, nonlegendary: true };
                let flying = Effect::LaneS15(S15Effect::GrantCreatedPermanently(Keywords::FLYING));
                spell(d, vec![YOUR_CREATURE], vec![copy, flying]);
            },
        ),
        "Moonshaker Cavalry" => s(
            &["When this creature enters, creatures you control gain flying and get +X/+X until end of turn, where X is the number of creatures you control."],
            |d, _| {
                let fly = Effect::GrantAll { who: Who::You, keywords: Keywords::FLYING };
                on(d, When::Enters, vec![], vec![fly, Effect::PumpYoursPerCreatures]);
            },
        ),
        "Ozolith, the Shattered Spire" => s(
            &[
                "If one or more +1/+1 counters would be put on an artifact or creature you control, that many plus one +1/+1 counters are put on it instead.",
                "{1}{G}, {T}: Put a +1/+1 counter on target artifact or creature you control. Activate only as a sorcery.",
                "Cycling {2}",
            ],
            |d, _| {
                d.counters_plus_one = true; // creatures (a noncreature artifact's counters do nothing)
                let target = Filter { artifacts: true, ..YOUR_CREATURE };
                let n = activated(d, "{1}{G}", true, vec![target], vec![Effect::Counters { slot: 0, n: 1 }]);
                d.activated[n].sorcery = true;
                let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
                d.activated[n].from_hand_discard = true;
                d.activated[n].cycling = true;
            },
        ),
        "Secure the Wastes" => s(&["Create X 1/1 white Warrior creature tokens."], |d, t| {
            spell(d, vec![], vec![Effect::CreateTokensX { def: t.warrior_white }])
        }),
        "Wave Goodbye" => s(&["Return each creature without a +1/+1 counter on it to its owner's hand."], |d, _| {
            spell(d, vec![], vec![Effect::LaneS15(S15Effect::BounceCreaturesWithoutPlusCounter)])
        }),
        "Wolverine Riders" => s(
            &[
                "At the beginning of each upkeep, create a 1/1 green Elf Warrior creature token.",
                "Whenever another Elf you control enters, you gain life equal to its toughness.",
            ],
            |d, t| {
                let upkeep = When::Upkeep { your_turn_only: false };
                on(d, upkeep, vec![], vec![Effect::CreateToken { who: Who::You, def: t.elf_warrior, n: 1 }]);
                let elf = Filter { triggering: true, subtype: Some("Elf"), ..CREATURE };
                on(d, When::AnotherCreatureYouControlEnters, vec![elf], vec![Effect::GainLifeEqualSlotToughness(0)]);
            },
        ),
        _ => None,
    }
}

pub const PG_S15_SCRIPTED: &[&str] = &[
    "Arwen, Weaver of Hope",
    "Aura Mutation",
    "Brigid, Clachan's Heart // Brigid, Doun's Mind",
    "Damning Verdict",
    "Danny Pink",
    "Elven Chorus",
    "Gala Greeters",
    "Galadhrim Ambush",
    "Galadriel, Light of Valinor",
    "Irenicus's Vile Duplication",
    "Moonshaker Cavalry",
    "Ozolith, the Shattered Spire",
    "Secure the Wastes",
    "Wave Goodbye",
    "Wolverine Riders",
];
