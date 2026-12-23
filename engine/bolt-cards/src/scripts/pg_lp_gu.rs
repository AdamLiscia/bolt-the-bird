//! Playgroup deck, Mac lane GU: the missing cards of Adam's Gears of Urza (Urza, Chief Artificer,
//! NL 5). Conventions: docs/lane-brief.md. Card text: assets/CMD_oracle.json. Tests:
//! tests/pg_lp_gu.rs. Engine pieces: bolt-core/src/game/lp_gu.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpGuCost, LpGuEffect};

fn lane(e: LpGuEffect) -> Effect {
    Effect::LaneLpGu(e)
}

fn colorless() -> ManaSource {
    ManaSource {
        colorless: true,
        ..ManaSource::default()
    }
}

/// "Metalcraft — ... as long as you control three or more artifacts."
const METALCRAFT: StaticCondition = StaticCondition::ControlArtifactsAtLeast(3);

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- artifact lands ----
        "Ancient Den" => s(&["{T}: Add {W}."], |d, _| d.mana = Some(ManaSource::of(&[Color::White]))),
        "Seat of the Synod" => s(&["{T}: Add {U}."], |d, _| d.mana = Some(ManaSource::of(&[Color::Blue]))),
        "Vault of Whispers" => s(&["{T}: Add {B}."], |d, _| d.mana = Some(ManaSource::of(&[Color::Black]))),
        "Darksteel Citadel" => s(&["{T}: Add {C}."], |d, _| d.mana = Some(colorless())),
        "Goldmire Bridge" => s(&["This land enters tapped.", "{T}: Add {W} or {B}."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::White, Color::Black]));
        }),
        "Mistvault Bridge" => s(&["This land enters tapped.", "{T}: Add {U} or {B}."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Blue, Color::Black]));
        }),
        "Razortide Bridge" => s(&["This land enters tapped.", "{T}: Add {W} or {U}."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::White, Color::Blue]));
        }),
        "Academy Ruins" => s(
            &["{T}: Add {C}.", "{1}{U}, {T}: Put target artifact card from your graveyard on top of your library."],
            |d, _| {
                d.mana = Some(colorless());
                let card = Filter { artifact_cards: true, ..graveyard_cards(false, Controller::You) };
                activated(d, "{1}{U}", true, vec![card], vec![Effect::ToLibrary(0, true)]);
            },
        ),
        // ---- creatures and statics ----
        "Thought Monitor" => s(&["Affinity for artifacts", "When this creature enters, draw two cards."], |d, _| {
            d.reduction = Some(Reduction::PerArtifactYouControl);
            on(d, When::Enters, vec![], vec![draw(2)]);
        }),
        "Vedalken Archmage" => s(&["Whenever you cast an artifact spell, draw a card."], |d, _| {
            on(d, When::YouCastArtifact, vec![], vec![draw(1)]);
        }),
        "Chief of the Foundry" => s(&["Other artifact creatures you control get +1/+1."], |d, _| {
            static_on(d, Scope::OtherYourArtifactCreatures, false, Keywords::NONE);
            let s = d.statics.last_mut().expect("just added");
            (s.power, s.toughness) = (1, 1);
        }),
        "Filigree Attendant" => s(&["Filigree Attendant's power is equal to the number of artifacts you control."], |d, _| {
            // A characteristic-defining ability (CR 604.3): power 0 printed, +1 per artifact.
            static_on(d, Scope::This, false, Keywords::NONE);
            let s = d.statics.last_mut().expect("just added");
            (s.power, s.scale) = (1, Some(Scale::PerArtifactYouControl));
        }),
        "Master of Etherium" => s(
            &[
                "Master of Etherium's power and toughness are each equal to the number of artifacts you control.",
                "Other artifact creatures you control get +1/+1.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let s = d.statics.last_mut().expect("just added");
                (s.power, s.toughness, s.scale) = (1, 1, Some(Scale::PerArtifactYouControl));
                static_on(d, Scope::OtherYourArtifactCreatures, false, Keywords::NONE);
                let s = d.statics.last_mut().expect("just added");
                (s.power, s.toughness) = (1, 1);
            },
        ),
        "Etched Champion" => s(
            &["Metalcraft \u{2014} This creature has protection from each color as long as you control three or more artifacts."],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let s = d.statics.last_mut().expect("just added");
                (s.protection, s.condition) = ([true; 5], Some(METALCRAFT));
            },
        ),
        "Shimmer Dragon" => s(
            &[
                "As long as you control four or more artifacts, this creature has hexproof.",
                "Tap two untapped artifacts you control: Draw a card.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::HEXPROOF);
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::ControlArtifactsAtLeast(4));
                // The player names each artifact (`ActivateWith`, then `Decision::TapNamedForCost`);
                // the Dragon itself isn't an artifact, so it can't be one of them.
                let n = activated(d, "", false, vec![], vec![draw(1)]);
                d.activated[n].tap_named_permanent = Some(Filter { controller: Controller::You, ..ARTIFACT });
                d.activated[n].tap_named_count = 2;
            },
        ),
        "Digsite Engineer" => s(
            &["Whenever you cast an artifact spell, you may pay {2}. If you do, create a 0/0 colorless Construct artifact creature token with \"This token gets +1/+1 for each artifact you control.\""],
            |d, t| {
                let pay = Effect::MayPay(ManaCost::parse("{2}").expect("cost"));
                let token = Effect::CreateToken { who: Who::You, def: t.saga_construct, n: 1 };
                on(d, When::YouCastArtifact, vec![], vec![pay, token]);
            },
        ),
        "Vedalken Humiliator" => s(
            &["Metalcraft \u{2014} Whenever this creature attacks, if you control three or more artifacts, creatures your opponents control lose all abilities and have base power and toughness 1/1 until end of turn."],
            |d, _| {
                let humiliate = lane(LpGuEffect::OpponentsCreaturesLoseAbilitiesBaseEot(1, 1));
                conditional(d, When::Attacks, Condition::ControlArtifactsAtLeast(3), vec![], vec![humiliate]);
            },
        ),
        "Unbreakable Formation" => s(
            &[
                "Creatures you control gain indestructible until end of turn.",
                "Addendum \u{2014} If you cast this spell during your main phase, put a +1/+1 counter on each of those creatures and they gain vigilance until end of turn.",
            ],
            |d, _| {
                // An instant cast in your main phase resolves in it, so the addendum is checked as
                // it resolves (as Sentinel's Mark's).
                let mut a = Ability::new(
                    vec![],
                    vec![
                        Effect::GrantAll { who: Who::You, keywords: Keywords::INDESTRUCTIBLE },
                        Effect::StopUnlessCondition,
                        Effect::CountersAll { who: Who::You, n: 1 },
                        Effect::GrantAll { who: Who::You, keywords: Keywords::VIGILANCE },
                    ],
                );
                a.condition = Some(Condition::YouCastThisSpellInYourMainPhase);
                d.spell = Some(a);
            },
        ),
        // ---- batch 2: lane variants and effects ----
        "Darksteel Forge" => s(&["Artifacts you control have indestructible."], |d, _| {
            static_on(d, Scope::LpGuYourArtifacts, false, Keywords::INDESTRUCTIBLE);
        }),
        "Indomitable Archangel" => s(
            &["Metalcraft \u{2014} Artifacts you control have shroud as long as you control three or more artifacts."],
            |d, _| {
                static_on(d, Scope::LpGuYourArtifacts, false, Keywords::SHROUD);
                d.statics.last_mut().expect("just added").condition = Some(METALCRAFT);
            },
        ),
        "Urza, Chief Artificer" => s(
            &[
                "Affinity for artifact creatures",
                "Artifact creatures you control have menace.",
                "At the beginning of your end step, create a 0/0 colorless Construct artifact creature token with \"This token gets +1/+1 for each artifact you control.\"",
            ],
            |d, t| {
                d.reduction = Some(Reduction::LpGuPerArtifactCreatureYouControl);
                static_on(d, Scope::YourArtifactCreatures, false, Keywords::MENACE);
                let token = Effect::CreateToken { who: Who::You, def: t.saga_construct, n: 1 };
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![token]);
            },
        ),
        "Glimmervoid" => s(
            &[
                "At the beginning of the end step, if you control no artifacts, sacrifice this land.",
                "{T}: Add one mana of any color.",
            ],
            |d, _| {
                // Each end step, anyone's (CR 513.1); the "if" is checked again as it resolves.
                let none = Condition::LpGuControlNoArtifacts;
                conditional(d, When::EndStep { your_turn_only: false }, none, vec![], vec![Effect::SacrificeSource]);
                d.mana = Some(ManaSource::of(&Color::ALL));
            },
        ),
        "Scourglass" => s(
            &["{T}, Sacrifice this artifact: Destroy all permanents except for artifacts and lands. Activate only during your upkeep."],
            |d, _| {
                let n = activated(d, "", true, vec![], vec![lane(LpGuEffect::DestroyAllExceptArtifactsAndLands)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].lpa_only_if = Some(Condition::LpGuYourUpkeep);
            },
        ),
        "Steel Overseer" => s(&["{T}: Put a +1/+1 counter on each artifact creature you control."], |d, _| {
            activated(d, "", true, vec![], vec![lane(LpGuEffect::CountersOnEachYourArtifactCreature)]);
        }),
        "Memnarch" => s(
            &[
                "{1}{U}{U}: Target permanent becomes an artifact in addition to its other types.",
                "{3}{U}: Gain control of target artifact.",
            ],
            |d, _| {
                let permanent = Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, ..Filter::ANY };
                activated(d, "{1}{U}{U}", false, vec![permanent], vec![lane(LpGuEffect::SlotBecomesArtifact(0))]);
                // For as long as it stays (Blatant Thievery's control change, no subtypes).
                activated(d, "{3}{U}", false, vec![ARTIFACT], vec![Effect::GainControlBecomesSubtypes(0, &[])]);
            },
        ),
        "March of Progress" => s(
            &[
                "Choose target artifact creature you control. For each creature chosen this way, create a token that's a copy of it.",
                "Overload {6}{U}",
            ],
            |d, _| {
                let yours = Filter { artifact_cards: true, ..YOUR_CREATURE };
                let copy = Effect::TokenCopyOfSlot { slot: 0, subtype: None, nonlegendary: false };
                spell(d, vec![yours], vec![copy]);
                // Overload (CR 702.96) as a kicker of the difference, as Cyclonic Rift's: "each".
                d.kicker = ManaCost::parse("{4}");
                d.kicked_spell = Some(Ability::new(vec![], vec![lane(LpGuEffect::TokenCopyOfEachYourArtifactCreature)]));
            },
        ),
        "Arcum Dagsson" => s(
            &["{T}: Target artifact creature's controller sacrifices it. That player may search their library for a noncreature artifact card, put it onto the battlefield, then shuffle."],
            |d, _| {
                let target = Filter { artifact_cards: true, ..CREATURE };
                let e = lane(LpGuEffect::ControllerSacrificesSlotMaySearchNoncreatureArtifact(0));
                activated(d, "", true, vec![target], vec![e]);
            },
        ),
        // ---- batch 3: the player's picks ----
        "Metalworker" => s(
            &["{T}: Reveal any number of artifact cards in your hand. Add {C}{C} for each card revealed this way."],
            |d, _| {
                activated(d, "", true, vec![], vec![lane(LpGuEffect::RevealArtifactsAddTwoColorlessEach)]);
            },
        ),
        "Myr Battlesphere" => s(
            &[
                "When this creature enters, create four 1/1 colorless Myr artifact creature tokens.",
                "Whenever this creature attacks, you may tap X untapped Myr you control. If you do, this creature gets +X/+0 until end of turn and deals X damage to the player or planeswalker it's attacking.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.myr, n: 4 }]);
                on(d, When::Attacks, vec![], vec![lane(LpGuEffect::MayTapMyrPumpAndDamageDefender)]);
            },
        ),
        "Muzzio, Visionary Architect" => s(
            &["{3}{U}, {T}: Look at the top X cards of your library, where X is the greatest mana value among artifacts you control. You may put an artifact card from among them onto the battlefield. Put the rest on the bottom of your library in any order."],
            |d, _| {
                activated(d, "{3}{U}", true, vec![], vec![lane(LpGuEffect::LookTopGreatestArtifactMvMayPutArtifact)]);
            },
        ),
        // ---- the deck's two late additions ----
        "Emergency Regeneration" => s(&["Artifacts you control gain hexproof and indestructible until end of turn."], |d, _| {
            let both = Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE);
            spell(d, vec![], vec![lane(LpGuEffect::GrantYourArtifactsEot(both))]);
        }),
        "Cybermen Squadron" => s(&["Nonlegendary artifact creatures you control have myriad."], |d, _| {
            // Myriad copies attack each opponent other than the defending player: in a two-player
            // game there is none, so granting myriad does nothing (multiplayer: game/seats.rs).
            d.mana_ext.artifact_creatures_myriad = true;
        }),
        // ---- engine-wide (cost reduction hook) ----
        "Etherium Sculptor" => s(&["Artifact spells you cast cost {1} less to cast."], |d, _| {
            d.lp_gu.artifact_spell_discount = 1;
        }),
        "Foundry Inspector" => s(&["Artifact spells you cast cost {1} less to cast."], |d, _| {
            d.lp_gu.artifact_spell_discount = 1;
        }),
        "Mycosynth Golem" => s(
            &["Affinity for artifacts", "Artifact creature spells you cast have affinity for artifacts."],
            |d, _| {
                d.reduction = Some(Reduction::PerArtifactYouControl);
                d.lp_gu.artifact_creature_spells_affinity = true;
            },
        ),
        // ---- engine-wide (convoke grant) ----
        "Chief Engineer" => s(&["Artifact spells you cast have convoke."], |d, _| {
            d.lp_gu.artifact_spells_convoke = true;
        }),
        // ---- engine-wide (ward grant) ----
        "Bronze Guardian" => s(
            &[
                "Ward {2}",
                "Other artifacts you control have ward {2}.",
                "Bronze Guardian's power is equal to the number of artifacts you control.",
            ],
            |d, _| {
                d.ward = ManaCost::parse("{2}");
                d.lp_gu.other_artifacts_ward = 2;
                // A characteristic-defining ability (CR 604.3): power 0 printed, +1 per artifact.
                static_on(d, Scope::This, false, Keywords::NONE);
                let s = d.statics.last_mut().expect("just added");
                (s.power, s.scale) = (1, Some(Scale::PerArtifactYouControl));
            },
        ),
        // ---- engine-wide (untap step) ----
        "Unwinding Clock" => s(&["Untap all artifacts you control during each other player's untap step."], |d, _| {
            d.lp_gu.untaps_artifacts_on_others_untap = true;
        }),
        // ---- engine-wide (each player's first main phase) ----
        "Blinkmoth Urn" => s(
            &["At the beginning of each player's first main phase, if this artifact is untapped, that player adds {C} for each artifact they control."],
            |d, _| {
                let mana = lane(LpGuEffect::ActivePlayerAddsColorlessPerArtifact);
                conditional(d, When::Never, Condition::SourceUntapped, vec![], vec![mana]);
                d.lp_gu.each_first_main_trigger = Some(d.triggers.len() - 1);
            },
        ),
        // ---- engine-wide (casting restriction) ----
        "Ethersworn Canonist" => s(
            &["Each player who has cast a nonartifact spell this turn can't cast additional nonartifact spells."],
            |d, _| d.lp_gu.nonartifact_spell_limit = true,
        ),
        // ---- engine-wide (damage prevention, enter trigger) ----
        "Losheel, Clockwork Scholar" => s(
            &[
                "Prevent all combat damage that would be dealt to attacking artifact creatures you control.",
                "Whenever one or more artifact creatures you control enter, draw a card. This ability triggers only once each turn.",
            ],
            |d, _| {
                d.lp_gu.prevent_combat_damage_to_attacking_artifact_creatures = true;
                on(d, When::LpGuArtifactCreaturesYouControlEnterOnceEachTurn, vec![], vec![draw(1)]);
            },
        ),
        // ---- engine-wide (land mana) ----
        "River of Tears" => s(&["{T}: Add {U}. If you played a land this turn, add {B} instead."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Blue]));
            d.lp_gu.black_instead_if_land_played = true;
        }),
        // ---- engine-wide (named costs) ----
        "Kuldotha Forgemaster" => s(
            &["{T}, Sacrifice three artifacts: Search your library for an artifact card, put it onto the battlefield, then shuffle."],
            |d, _| {
                let find = search(SearchFor::Artifact, SearchTo::Battlefield { tapped: false });
                let n = activated(d, "", true, vec![], vec![find]);
                d.lp_gu.named_cost = Some((n, LpGuCost::SacrificeArtifacts(3)));
            },
        ),
        "Master Transmuter" => s(
            &["{U}, {T}, Return an artifact you control to its owner's hand: You may put an artifact card from your hand onto the battlefield."],
            |d, _| {
                let n = activated(d, "{U}", true, vec![], vec![lane(LpGuEffect::MayPutArtifactFromHand)]);
                d.lp_gu.named_cost = Some((n, LpGuCost::ReturnArtifact));
            },
        ),
        _ => None,
    }
}

pub const PG_LP_GU_SCRIPTED: &[&str] = &[
    "Ancient Den",
    "Seat of the Synod",
    "Vault of Whispers",
    "Darksteel Citadel",
    "Goldmire Bridge",
    "Mistvault Bridge",
    "Razortide Bridge",
    "Academy Ruins",
    "Thought Monitor",
    "Vedalken Archmage",
    "Chief of the Foundry",
    "Filigree Attendant",
    "Master of Etherium",
    "Etched Champion",
    "Shimmer Dragon",
    "Digsite Engineer",
    "Vedalken Humiliator",
    "Unbreakable Formation",
    "Darksteel Forge",
    "Indomitable Archangel",
    "Urza, Chief Artificer",
    "Glimmervoid",
    "Scourglass",
    "Steel Overseer",
    "Memnarch",
    "March of Progress",
    "Arcum Dagsson",
    "Metalworker",
    "Myr Battlesphere",
    "Muzzio, Visionary Architect",
    "Emergency Regeneration",
    "Cybermen Squadron",
    "Etherium Sculptor",
    "Foundry Inspector",
    "Mycosynth Golem",
    "Chief Engineer",
    "Bronze Guardian",
    "Unwinding Clock",
    "Blinkmoth Urn",
    "Ethersworn Canonist",
    "Losheel, Clockwork Scholar",
    "River of Tears",
    "Kuldotha Forgemaster",
    "Master Transmuter",
];
