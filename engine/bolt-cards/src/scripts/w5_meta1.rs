//! Push 5, engine-plus-cards lane meta1: the last missing cards of real Standard meta decks, with the
//! additive pieces they needed (bolt-core game/w5c_meta.rs). Card text: assets/CMD_oracle_ext.json.
//! Tests: tests/w5_meta1.rs (cards) and tests/w5_core_meta.rs (pieces).

use super::*;
use bolt_core::effect::RestrictedManaUse;
use bolt_core::{W5cMetaCond, W5cMetaEffect, W5cMetaStaticCond, W5cMetaWhen};

fn meta(e: W5cMetaEffect) -> Effect {
    Effect::LaneW5cMeta(e)
}

fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

fn this_static(power: i32, toughness: i32, keywords: Keywords, condition: StaticCondition) -> Static {
    Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope: Scope::This,
        your_turn_only: false,
        condition: Some(condition),
        power,
        toughness,
        keywords,
        set_colors: None,
        becomes_land: false,
    }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Mono Green Landfall. The search as Evolving Wilds'; "You may behold an Elf" as the
        // existing `Effect::MayBeholdThen` (an Elf you control or an Elf card in your hand; `No`, or
        // none to behold, skips the untap); "that land" is the land the search put onto the
        // battlefield (`UntapLandsFoundSinceNote`).
        "Elven Passage" => s(
            &["{T}, Pay 1 life, Sacrifice this land: Search your library for a basic land card, put it onto the battlefield tapped, then shuffle. You may behold an Elf. If you do, untap that land."],
            |d, _| {
                d.mana_ext.behold_subtype = Some("Elf");
                let effects = vec![
                    meta(W5cMetaEffect::NoteEvents),
                    search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true }),
                    Effect::MayBeholdThen,
                    meta(W5cMetaEffect::UntapLandsFoundSinceNote),
                ];
                let n = activated(d, "", true, vec![], effects);
                d.activated[n].life = 1;
                d.activated[n].sacrifice_self = true;
            },
        ),
        // Rakdos Aggro. The instant-or-sorcery mana is restricted mana (game/restricted_mana.rs),
        // one of any color; the animation lasts for good, checked as it resolves; the cast trigger
        // is the animated land's only while its own animation makes it a creature.
        "Great Hall of the Biblioplex" => s(
            &[
                "{T}: Add {C}.",
                "{T}, Pay 1 life: Add one mana of any color. Spend this mana only to cast an instant or sorcery spell.",
                "{5}: If this land isn't a creature, it becomes a 2/4 Wizard creature with \"Whenever you cast an instant or sorcery spell, this creature gets +1/+0 until end of turn.\" It's still a land.",
            ],
            |d, _| {
                colorless(d);
                let mana = Effect::AddRestrictedMana { n: 1, use_: RestrictedManaUse::W5cMetaInstantOrSorcerySpell };
                let n = activated(d, "", true, vec![], vec![mana]);
                d.activated[n].life = 1;
                let animate = W5cMetaEffect::BecomeCreatureForGoodIfNot { power: 2, toughness: 4, subtypes: &["Wizard"] };
                activated(d, "{5}", false, vec![], vec![meta(animate)]);
                conditional(
                    d,
                    When::YouCastInstantOrSorcery,
                    Condition::W5cMeta(W5cMetaCond::AnimatedForGoodByOwnAbility),
                    vec![],
                    vec![Effect::PumpSelf { power: 1, toughness: 0 }],
                );
            },
        ),
        // UR Aggro. The creature-only {R} as Somberwald Sage's creature-spell mana
        // (`Effect::AddCreatureSpellMana`), one red.
        "Rockface Village" => s(
            &[
                "{T}: Add {C}.",
                "{T}: Add {R}. Spend this mana only to cast a creature spell.",
                "{R}, {T}: Target Lizard, Mouse, Otter, or Raccoon you control gets +1/+0 and gains haste until end of turn. Activate only as a sorcery.",
            ],
            |d, _| {
                colorless(d);
                activated(d, "", true, vec![], vec![Effect::AddCreatureSpellMana(1, Color::Red)]);
                let kin = Filter { subtypes_any: &["Lizard", "Mouse", "Otter", "Raccoon"], ..YOUR_CREATURE };
                let effects = vec![
                    Effect::Pump { slot: 0, power: 1, toughness: 0 },
                    Effect::Grant { slot: 0, keywords: Keywords::HASTE },
                ];
                let n = activated(d, "{R}", true, vec![kin], effects);
                d.activated[n].sorcery = true;
            },
        ),
        // Selesnya Landfall. Cast from a graveyard (flashback): exiled and returned transformed with
        // a finality counter as it finishes resolving. The Saga's chapters: chapter I's reveal
        // leaves a nonpermanent card on top.
        "Esper Origins // Summon: Esper Maduin" => s(
            &[
                "Surveil 2. You gain 2 life. If this spell was cast from a graveyard, exile it, then put it onto the battlefield transformed under its owner's control with a finality counter on it.",
                "Flashback {3}{G}",
                "Back: I \u{2014} Reveal the top card of your library. If it's a permanent card, put it into your hand.",
                "Back: II \u{2014} Add {G}{G}.",
                "Back: III \u{2014} Other creatures you control get +2/+2 and gain trample until end of turn.",
            ],
            |d, _| {
                let effects = vec![
                    Effect::Surveil { n: 2 },
                    Effect::GainLife { who: Who::You, n: 2 },
                    meta(W5cMetaEffect::ReturnTransformedFinalityIfCastFromGraveyard),
                ];
                spell(d, vec![], effects);
                d.flashback = ManaCost::parse("{3}{G}");
                let b = d.back.as_mut().expect("Summon: Esper Maduin");
                chapter(b, 1, Ability::new(vec![], vec![meta(W5cMetaEffect::RevealTopPermanentToHand)]));
                chapter(b, 2, Ability::new(vec![], vec![Effect::AddMana { color: Color::Green, n: 2 }]));
                let pump = Effect::PumpOthersAndGrant { power: 2, toughness: 2, keywords: Keywords::TRAMPLE };
                chapter(b, 3, Ability::new(vec![], vec![pump]));
            },
        ),
        // UR Aggro. "That player" is the caster (`Recipient::OpponentThatPlayer`); the Adventure as
        // Rimrock Knight's (`omen` + `adventure`), Disperse's bounce.
        "Scalding Viper // Steam Clean" => s(
            &[
                "Whenever an opponent casts a spell with mana value 3 or less, this creature deals 1 damage to that player.",
                "Omen: Return target nonland permanent to its owner's hand.",
            ],
            |d, _| {
                let when = When::LaneW5cMeta(W5cMetaWhen::OpponentCastsMvAtMost(3));
                on(d, when, vec![], vec![damage(1, Recipient::OpponentThatPlayer)]);
                let nonland = Filter { controller: Controller::Any, ..OPP_NONLAND };
                omen(d, Ability::new(vec![nonland], vec![Effect::Bounce(0)]));
                d.adventure = true;
            },
        ),
        // Cards exiled with it are this lane's own list (`ExileTargetCardWithSource`), counted only
        // while they stay in exile and it stays the same object.
        "Keen-Eyed Curator" => s(
            &[
                "As long as there are four or more card types among cards exiled with this creature, it gets +4/+4 and has trample.",
                "{1}: Exile target card from a graveyard.",
            ],
            |d, _| {
                let cond = StaticCondition::W5cMeta(W5cMetaStaticCond::ExiledWithCardTypesAtLeast(4));
                d.statics.push(this_static(4, 4, Keywords::TRAMPLE, cond));
                let card = graveyard_cards(false, Controller::Any);
                activated(d, "{1}", false, vec![card], vec![meta(W5cMetaEffect::ExileTargetCardWithSource(0))]);
            },
        ),
        // "You may discard two cards" only with two or more in hand; the discarded cards are the
        // caster's choice (`Decision::Discard`); the reflexive damage is a `When::Never` trigger.
        "Ill-Timed Explosion" => s(
            &["Draw two cards. Then you may discard two cards. When you do, Ill-Timed Explosion deals X damage to each creature, where X is the greatest mana value among cards discarded this way."],
            |d, _| {
                let n = d.triggers.len();
                d.triggers.push(Trigger {
                    when: When::Never,
                    ability: Ability::new(vec![], vec![meta(W5cMetaEffect::DamageEachCreatureAmount)]),
                });
                let effects = vec![
                    draw(2),
                    meta(W5cMetaEffect::MayIfHandAtLeast(2)),
                    meta(W5cMetaEffect::NoteEvents),
                    discard(2),
                    meta(W5cMetaEffect::ReflexiveGreatestDiscardedMv(n)),
                ];
                spell(d, vec![], effects);
            },
        ),
        _ => None,
    }
}

pub const W5_META1_SCRIPTED: &[&str] = &[
    "Elven Passage",
    "Great Hall of the Biblioplex",
    "Rockface Village",
    "Esper Origins // Summon: Esper Maduin",
    "Scalding Viper // Steam Clean",
    "Keen-Eyed Curator",
    "Ill-Timed Explosion",
];
