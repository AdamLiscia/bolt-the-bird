//! Cards push 3, lane L10: NL league-deck and precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_l10.rs.
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // The sacrifice as Goblin Trashmaster's (any Goblin, itself included); the shield as
        // Fanatical Devotion's.
        "Goblin Chirurgeon" => s(&["Sacrifice a Goblin: Regenerate target creature."], |d, _| {
            let n = activated(d, "", false, vec![CREATURE], vec![Effect::Regenerate(0)]);
            d.activated[n].sacrifice_subtype = Some("Goblin");
        }),
        // The Mouse rider as an intervening "if" on the spell (`StopUnlessCondition`, as Gift of
        // Estates); the draw moves ahead of it, which nothing can observe.
        "Might of the Meek" => s(
            &[
                "Target creature gains trample until end of turn. It also gets +1/+0 until end of turn if you control a Mouse.",
                "Draw a card.",
            ],
            |d, _| {
                let effects = vec![
                    Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE },
                    draw(1),
                    Effect::StopUnlessCondition,
                    Effect::Pump { slot: 0, power: 1, toughness: 0 },
                ];
                let mut a = Ability::new(vec![CREATURE], effects);
                a.condition = Some(Condition::ControlSubtypeAtLeast("Mouse", 1));
                d.spell = Some(a);
            },
        ),
        // The move as Shielded by Faith's, limited to your creatures and behind a {1}.
        "Brilliant Wings" => s(
            &[
                "Enchant creature you control",
                "Enchanted creature has flying and hexproof.",
                "Whenever a creature you control enters, you may pay {1}. If you do, attach this Aura to that creature.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![YOUR_CREATURE], vec![]));
                attached(d, false, 0, 0, Keywords::FLYING.with(Keywords::HEXPROOF));
                let it = Filter { triggering: true, ..YOUR_CREATURE };
                let pay = Effect::MayPay(ManaCost::parse("{1}").expect("cost"));
                on(d, When::AnotherCreatureYouControlEnters, vec![it], vec![pay, Effect::Attach { slot: 0 }]);
            },
        ),
        // Oil counters as its kind counters (as Sawblade Scamp's); the trigger as Marionette
        // Apprentice's.
        "Vat of Rebirth" => s(
            &[
                "Whenever another artifact or creature you control is put into a graveyard from the battlefield, put an oil counter on this artifact.",
                "{2}{B}, {T}, Remove four oil counters from this artifact: Return target creature card from your graveyard to the battlefield. Activate only as a sorcery.",
            ],
            |d, _| {
                let when = When::AnotherCreatureOrArtifactYouControlToGraveyardFromBattlefield;
                on(d, when, vec![], vec![Effect::KindCounterSelf(1)]);
                let card = graveyard_cards(true, Controller::You);
                let n = activated(d, "{2}{B}", true, vec![card], vec![Effect::Reanimate(0)]);
                d.activated[n].remove_kind_counters = 4;
                d.activated[n].sorcery = true;
            },
        ),
        // Islandcycling as Elvish Aberration's forestcycling.
        "Lórien Revealed" => s(&["Draw three cards.", "Islandcycling {1}"], |d, _| {
            spell(d, vec![], vec![draw(3)]);
            let island = SearchFor::LandTypes { types: land_types(&["Island"]), basic: false };
            let n = activated(d, "{1}", false, vec![], vec![search(island, SearchTo::Hand)]);
            d.activated[n].from_hand_discard = true;
            d.activated[n].cycling = true;
        }),
        // Convoke as Harmonized Crescendo's; the kill as Hero's Downfall's.
        "Pile On" => s(&["Convoke", "Destroy target creature or planeswalker. Surveil 2."], |d, _| {
            d.mana_ext.convoke = true;
            let f = Filter { players: false, ..Filter::ANY };
            spell(d, vec![f], vec![Effect::Destroy(0), Effect::Surveil { n: 2 }]);
        }),
        // As Trostani, Selesnya's Voice (an enchantment: every creature is "another").
        "Angelic Chorus" => s(&["Whenever a creature you control enters, you gain life equal to its toughness."], |d, _| {
            let it = Filter { triggering: true, ..CREATURE };
            on(d, When::AnotherCreatureYouControlEnters, vec![it], vec![Effect::GainLifeEqualSlotToughness(0)]);
        }),
        // As Digsite Engineer, with Myr Battlesphere's Myr.
        "Myrsmith" => s(
            &["Whenever you cast an artifact spell, you may pay {1}. If you do, create a 1/1 colorless Myr artifact creature token."],
            |d, t| {
                let pay = Effect::MayPay(ManaCost::parse("{1}").expect("cost"));
                let myr = Effect::CreateToken { who: Who::You, def: t.myr, n: 1 };
                on(d, When::YouCastArtifact, vec![], vec![pay, myr]);
            },
        ),
        "Patriot, Shield Wielder" => s(
            &["{2}, {T}: Another target creature you control gets +2/+0 and gains hexproof until end of turn."],
            |d, _| {
                let other = Filter { other: true, ..YOUR_CREATURE };
                let effects = vec![
                    Effect::Pump { slot: 0, power: 2, toughness: 0 },
                    Effect::Grant { slot: 0, keywords: Keywords::HEXPROOF },
                ];
                activated(d, "{2}", true, vec![other], effects);
            },
        ),
        // The paid mana ability as Planar Nexus's.
        "Cave of Temptation" => s(
            &[
                "{T}: Add {C}.",
                "{1}, {T}: Add one mana of any color.",
                "{4}, {T}, Sacrifice this land: Put two +1/+1 counters on target creature. Activate only as a sorcery.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let any = ManaSource::of(&Color::ALL);
                d.paid_mana = Some((ManaCost::parse("{1}").expect("a mana cost"), [any, ManaSource::default()]));
                let n = activated(d, "{4}", true, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 2 }]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        // The return-and-attach as Necromancy's (`ReanimateAttachSource`).
        "Pre-War Formalwear" => s(
            &[
                "When this Equipment enters, return target creature card with mana value 3 or less from your graveyard to the battlefield and attach this Equipment to it.",
                "Equipped creature gets +2/+2 and has vigilance.",
                "Equip {3}",
            ],
            |d, _| {
                let card = Filter { max_mana_value: Some(3), ..graveyard_cards(true, Controller::You) };
                on(d, When::Enters, vec![card], vec![Effect::ReanimateAttachSource(0)]);
                attached(d, false, 2, 2, Keywords::VIGILANCE);
                equip(d, "{3}");
            },
        ),
        // The ward as Bronze Guardian's "other artifacts" (Owyn isn't an artifact, so that's all of
        // them); the return as Morcant's Loyalist's, for artifact cards.
        "Elder Owyn Lyons" => s(
            &[
                "Artifacts you control have ward {1}.",
                "When Elder Owyn Lyons enters or dies, return target artifact card from your graveyard to your hand.",
            ],
            |d, _| {
                d.lp_gu.other_artifacts_ward = 1;
                let card = Filter { artifact_cards: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::Enters, vec![card], vec![Effect::Bounce(0)]);
                on(d, When::Dies, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        // Cascade as Apex Devastator's; the bounce as Wipe Away's.
        "Deny Reality" => s(&["Cascade", "Return target permanent to its owner's hand."], |d, _| {
            on(d, When::CastThisSpell, vec![], vec![Effect::Cascade]);
            let any = Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, ..Filter::ANY };
            spell(d, vec![any], vec![Effect::Bounce(0)]);
        }),
        _ => None,
    }
}

pub const W3_L10_SCRIPTED: &[&str] = &[
    "Goblin Chirurgeon",
    "Might of the Meek",
    "Brilliant Wings",
    "Vat of Rebirth",
    "Lórien Revealed",
    "Pile On",
    "Angelic Chorus",
    "Myrsmith",
    "Patriot, Shield Wielder",
    "Cave of Temptation",
    "Pre-War Formalwear",
    "Elder Owyn Lyons",
    "Deny Reality",
];
