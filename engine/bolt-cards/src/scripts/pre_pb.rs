//! NL Commander precons, lane PB: the unsupported cards of Stalwart Unity (c16), Deep Clue Sea
//! (mkc), Quick Draw (otc), Jeskai Striker (tdc) and Blood Rites (lcc), card-only (no engine-core
//! changes). Card text: assets/CMD_oracle_ext.json. Tests: tests/pre_pb.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::Suppression;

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

/// Basic landcycling {2}, as trc_ta's.
fn basic_landcycling(d: &mut CardDef) {
    let n = activated(
        d,
        "{2}",
        false,
        vec![],
        vec![search(SearchFor::BasicLand, SearchTo::Hand)],
    );
    d.activated[n].from_hand_discard = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Deep Clue Sea ----
        "Morska, Undersea Sleuth" => s(
            &[
                "You have no maximum hand size.",
                "At the beginning of your upkeep, investigate.",
                "Whenever you draw your second card each turn, put two +1/+1 counters on Morska.",
            ],
            |d, t| {
                d.no_max_hand_size = true;
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
                on(d, When::YouDrawSecond, vec![], vec![Effect::CountersSelf { n: 2 }]);
            },
        ),
        "Magnifying Glass" => s(&["{T}: Add {C}.", "{4}, {T}: Investigate."], |d, t| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            activated(d, "{4}", true, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
        }),
        // One trigger per attacking creature, as Revenge of Ravens.
        "Search the Premises" => s(
            &["Whenever a creature attacks you or a planeswalker you control, investigate."],
            |d, t| on(d, When::LpNCreatureAttacksYou, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]),
        ),
        // The tap cost as Clock of Omens (the Rogue isn't an artifact, so not the source).
        "Whirler Rogue" => s(
            &[
                "When this creature enters, create two 1/1 colorless Thopter artifact creature tokens with flying.",
                "Tap two untapped artifacts you control: Target creature can't be blocked this turn.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.thopter, n: 2 }]);
                let n = activated(d, "", false, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
                d.activated[n].tap_named_permanent = Some(Filter { controller: Controller::You, ..ARTIFACT });
                d.activated[n].tap_named_count = 2;
            },
        ),
        // ---- Blood Rites ----
        "Dusk Legion Zealot" => s(&["When this creature enters, you draw a card and you lose 1 life."], |d, _| {
            on(d, When::Enters, vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]);
        }),
        "Martyr of Dusk" => s(&["When this creature dies, create a 1/1 white Vampire creature token with lifelink."], |d, t| {
            on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.vampire_lifelink, n: 1 }]);
        }),
        "Falkenrath Noble" => s(
            &["Whenever this creature or another creature dies, target player loses 1 life and you gain 1 life."],
            |d, _| {
                let drain = vec![Effect::LoseLife { who: Who::TargetPlayer(0), n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
                on(d, When::Dies, vec![Filter::PLAYER], drain.clone());
                on(d, When::AnotherCreatureDies, vec![Filter::PLAYER], drain);
            },
        ),
        // "X is its power": last known, as Stratagem Emulator.
        "Elenda's Hierophant" => s(
            &[
                "Whenever you gain life, put a +1/+1 counter on this creature.",
                "When this creature dies, create X 1/1 white Vampire creature tokens with lifelink, where X is its power.",
            ],
            |d, t| {
                on(d, When::YouGainLife, vec![], vec![Effect::CountersSelf { n: 1 }]);
                on(d, When::Dies, vec![], vec![Effect::CreateTokensPower { def: t.vampire_lifelink }]);
            },
        ),
        // ---- Stalwart Unity ----
        "Hushwing Gryff" => s(&["Creatures entering don't cause abilities to trigger."], |d, _| {
            d.suppresses_triggers = Some(Suppression::CreaturesEntering);
        }),
        "Transguild Promenade" => s(
            &[
                "This land enters tapped.",
                "When this land enters, sacrifice it unless you pay {1}.",
                "{T}: Add one mana of any color.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&Color::ALL));
                on(d, When::Enters, vec![], vec![Effect::LaneLpPd(bolt_core::LpPdEffect::SacrificeUnlessPay(1))]);
            },
        ),
        "Migratory Route" => s(
            &["Create four 1/1 white Bird creature tokens with flying.", "Basic landcycling {2}"],
            |d, t| {
                spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("bird_1_1_white_flying"), n: 4 }]);
                basic_landcycling(d);
            },
        ),
        "Sylvan Reclamation" => s(
            &["Exile up to two target artifacts and/or enchantments.", "Basic landcycling {2}"],
            |d, _| {
                d.spell = Some(up_to(vec![ARTIFACT_OR_ENCHANTMENT; 2], vec![Effect::Exile(0), Effect::Exile(1)]));
                basic_landcycling(d);
            },
        ),
        // ---- Jeskai Striker ----
        "Elsha, Threefold Master" => s(
            &["Prowess", "Whenever Elsha deals combat damage to a player, create that many 1/1 white Monk creature tokens with prowess."],
            |d, t| {
                prowess(d);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::CreateTokensAmount { def: t.monk }]);
            },
        ),
        // ---- Deep Clue Sea (cont.) ----
        // Living weapon as Bonehoard.
        "Nettlecyst" => s(
            &[
                "Living weapon",
                "Equipped creature gets +1/+1 for each artifact and/or enchantment you control.",
                "Equip {2}",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.germ, n: 1 }, Effect::AttachToCreated]);
                attached(d, false, 1, 1, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::PerArtifactOrEnchantmentYouControl);
                equip(d, "{2}");
            },
        ),
        _ => None,
    }
}

pub const PRE_PB_SCRIPTED: &[&str] = &[
    "Morska, Undersea Sleuth",
    "Magnifying Glass",
    "Search the Premises",
    "Whirler Rogue",
    "Dusk Legion Zealot",
    "Martyr of Dusk",
    "Falkenrath Noble",
    "Elenda's Hierophant",
    "Hushwing Gryff",
    "Transguild Promenade",
    "Migratory Route",
    "Sylvan Reclamation",
    "Elsha, Threefold Master",
    "Nettlecyst",
];
