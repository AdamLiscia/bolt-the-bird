//! Cards push 5, lane N: cards that finish the most Nerd Leagues decks, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_n.rs.
#![allow(unused_imports)]

use super::*;

const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

/// Extort (CR 702.101), as lane lp_v's: each opponent loses 1 and you gain the total.
fn extort(d: &mut CardDef) {
    let pay = Effect::MayPay(ManaCost::parse("{W/B}").expect("cost"));
    let drain = vec![
        pay,
        Effect::MpPb(bolt_core::MpPbEffect::ExtortDrain),
        Effect::LoseLife {
            who: Who::EachOpponent,
            n: 1,
        },
        Effect::GainLife { who: Who::You, n: 1 },
    ];
    on(d, When::YouCast, vec![], drain);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Sakura-Tribe Scout.
        "Llanowar Scout" => s(&["{T}: You may put a land card from your hand onto the battlefield."], |d, _| {
            activated(d, "", true, vec![], vec![Effect::MayPutLandFromHand]);
        }),
        "Ironpaw Aspirant" => s(&["When this creature enters, put a +1/+1 counter on target creature."], |d, _| {
            on(d, When::Enters, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
        }),
        "Rendclaw Trow" => s(&["Wither", "Persist"], |d, _| {
            d.lp_r.wither = true;
            on(d, When::Dies, vec![], vec![Effect::Persist]);
        }),
        // As Displace, plus the draw.
        "Illusionist's Stratagem" => s(
            &[
                "Exile up to two target creatures you control, then return those cards to the battlefield under their owner's control.",
                "Draw a card.",
            ],
            |d, _| {
                let blink = vec![Effect::BlinkSlot(0), Effect::BlinkSlot(1), draw(1)];
                d.spell = Some(up_to(vec![YOUR_CREATURE, YOUR_CREATURE], blink));
            },
        ),
        "Light of Hope" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} You gain 4 life.",
                "\u{2022} Destroy target enchantment.",
                "\u{2022} Put a +1/+1 counter on target creature.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 4 }]),
                        Ability::new(vec![ENCHANTMENT], vec![Effect::Destroy(0)]),
                        Ability::new(vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]),
                    ],
                );
            },
        ),
        "Dragon Hatchling" => s(&["{R}: This creature gets +1/+0 until end of turn."], |d, _| {
            activated(d, "{R}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
        }),
        // As Spectral Denial.
        "Clash of Wills" => s(&["Counter target spell unless its controller pays {X}."], |d, _| {
            spell(d, vec![SPELL], vec![Effect::CounterUnlessPaysX(0)]);
        }),
        "Cloudkin Seer" => s(&["When this creature enters, draw a card."], |d, _| {
            on(d, When::Enters, vec![], vec![draw(1)]);
        }),
        "Fear of Surveillance" => s(&["Whenever this creature attacks, surveil 1."], |d, _| {
            on(d, When::Attacks, vec![], vec![Effect::Surveil { n: 1 }]);
        }),
        "Basilica Guards" => s(&["Extort"], |d, _| extort(d)),
        // As Lush Oasis.
        "Soured Springs" => s(
            &[
                "This land enters tapped.",
                "When this land enters, it deals 1 damage to target opponent.",
                "{T}: Add {U} or {B}.",
            ],
            |d, _| {
                d.enters_tapped = true;
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                on(d, When::Enters, vec![opp], vec![damage(1, Recipient::Target(0))]);
                d.mana = Some(ManaSource::of(&[Color::Blue, Color::Black]));
            },
        ),
        // The untap trigger as Grinding Station's (anyone's artifact).
        "Battered Golem" => s(
            &[
                "This creature doesn't untap during your untap step.",
                "Whenever an artifact enters, you may untap this creature.",
            ],
            |d, _| {
                d.doesnt_untap = true;
                d.gr_pd.artifact_enters_trigger = Some(d.triggers.len() as u8);
                may(d, When::Never, vec![], vec![Effect::UntapSelf]);
            },
        ),
        // As Sandbender Scavengers.
        "Bloodbriar" => s(&["Whenever you sacrifice another permanent, put a +1/+1 counter on this creature."], |d, _| {
            on(d, When::YouSacrifice, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        "Gurmag Angler" => s(&["Delve"], |d, _| {
            d.mana_ext.delve = true;
        }),
        "Highland Weald" => s(&["This land enters tapped.", "{T}: Add {R} or {G}."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Red, Color::Green]));
        }),
        // As Viridian Emissary, optional.
        "Primal Druid" => s(
            &["When this creature dies, you may search your library for a basic land card, put it onto the battlefield tapped, then shuffle."],
            |d, _| may(d, When::Dies, vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true })]),
        ),
        "Warden of Geometries" => s(&["{T}: Add {C}."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
        }),
        "Demon of Catastrophes" => s(&["As an additional cost to cast this spell, sacrifice a creature."], |d, _| {
            d.extra_cost = Some(ExtraCost::SacrificeCreature);
        }),
        // As Ebon Stronghold's sacrifice ability.
        "Basal Thrull" => s(&["{T}, Sacrifice this creature: Add {B}{B}."], |d, _| {
            let n = activated(d, "", true, vec![], vec![Effect::AddMana { color: Color::Black, n: 2 }]);
            d.activated[n].sacrifice_self = true;
        }),
        // Yours and not yours: the two slots can't overlap.
        "Prizefight" => s(
            &["Target creature you control fights target creature you don't control.", "Create a Treasure token."],
            |d, t| {
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                spell(d, vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::FightBetween { a: 0, b: 1 }, treasure]);
            },
        ),
        // As Deadly Dispute's cost and Static Snare's exile.
        "Dusk Rose Reliquary" => s(
            &[
                "As an additional cost to cast this spell, sacrifice an artifact or creature.",
                "Ward {2}",
                "When this artifact enters, exile target artifact or creature an opponent controls until this artifact leaves the battlefield.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeArtifactOrCreature);
                d.ward = ManaCost::parse("{2}");
                let f = Filter { artifacts: true, ..OPP_CREATURE };
                on(d, When::Enters, vec![f], vec![Effect::ExileUntilSourceLeaves(0)]);
            },
        ),
        "Prey Upon" => s(&["Target creature you control fights target creature you don't control."], |d, _| {
            spell(d, vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::FightBetween { a: 0, b: 1 }]);
        }),
        "Territorial Scythecat" => s(
            &["Landfall \u{2014} Whenever a land you control enters, put a +1/+1 counter on this creature."],
            |d, _| on(d, When::LandYouControlEnters, vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        // As Into the Roil.
        "Blink of an Eye" => s(
            &["Kicker {1}{U}", "Return target nonland permanent to its owner's hand. If this spell was kicked, draw a card."],
            |d, _| {
                d.kicker = ManaCost::parse("{1}{U}");
                let nonland = Filter { controller: Controller::Any, ..OPP_NONLAND };
                let mut a = Ability::new(vec![nonland], vec![Effect::Bounce(0), Effect::StopUnlessCondition, draw(1)]);
                a.condition = Some(Condition::Kicked);
                d.spell = Some(a);
            },
        ),
        // As Compassionate Healer.
        "Samite Herbalist" => s(&["Whenever this creature becomes tapped, you gain 1 life and scry 1."], |d, _| {
            let effects = vec![Effect::GainLife { who: Who::You, n: 1 }, Effect::Scry { n: 1 }];
            on(d, When::BecomesTapped, vec![], effects);
        }),
        "Witching Well" => s(
            &["When this artifact enters, scry 2.", "{3}{U}, Sacrifice this artifact: Draw two cards."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Scry { n: 2 }]);
                let n = activated(d, "{3}{U}", false, vec![], vec![draw(2)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // Spectacle as Light Up the Stage's.
        "Skewer the Critics" => s(&["Spectacle {R}", "Skewer the Critics deals 3 damage to any target."], |d, _| {
            spell(d, vec![Filter::ANY], vec![damage(3, Recipient::Target(0))]);
            d.alt_cost = Some((ManaCost::parse("{R}").expect("cost"), 0));
            d.mana_ext.spectacle = true;
        }),
        "Scythe Leopard" => s(
            &["Landfall \u{2014} Whenever a land you control enters, this creature gets +1/+1 until end of turn."],
            |d, _| on(d, When::LandYouControlEnters, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]),
        ),
        "Serra's Blessing" => s(&["Creatures you control have vigilance."], |d, _| {
            static_on(d, Scope::YourCreatures, false, Keywords::VIGILANCE);
        }),
        // Transmute as Perplex's.
        "Dimir Infiltrator" => s(&["This creature can't be blocked.", "Transmute {1}{U}{B}"], |d, _| {
            static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
            let n = activated(d, "{1}{U}{B}", false, vec![], vec![search(SearchFor::ManaValue(2), SearchTo::Hand)]);
            d.activated[n].from_hand_discard = true;
            d.activated[n].sorcery = true;
        }),
        _ => None,
    }
}

pub const W5_N_SCRIPTED: &[&str] = &[
    "Llanowar Scout",
    "Ironpaw Aspirant",
    "Rendclaw Trow",
    "Illusionist's Stratagem",
    "Light of Hope",
    "Dragon Hatchling",
    "Clash of Wills",
    "Cloudkin Seer",
    "Fear of Surveillance",
    "Basilica Guards",
    "Soured Springs",
    "Battered Golem",
    "Bloodbriar",
    "Gurmag Angler",
    "Highland Weald",
    "Primal Druid",
    "Warden of Geometries",
    "Demon of Catastrophes",
    "Basal Thrull",
    "Prizefight",
    "Dusk Rose Reliquary",
    "Prey Upon",
    "Territorial Scythecat",
    "Blink of an Eye",
    "Samite Herbalist",
    "Witching Well",
    "Skewer the Critics",
    "Scythe Leopard",
    "Serra's Blessing",
    "Dimir Infiltrator",
];
