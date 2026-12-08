//! Playgroup decks, Mac lane PA: the missing cards of Grande's Maralen, Fae Ascendant (NL 553) and
//! DonSpider's Lasagna Fritters (NL 343). Card text: assets/CMD_oracle.json. Tests:
//! tests/pg_lp_pa.rs. Engine pieces: bolt-core/src/game/lp_pa.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPaEffect;

fn lane(e: LpPaEffect) -> Effect {
    Effect::LaneLpPa(e)
}

/// "target opponent"
const OPPONENT: Filter = Filter {
    controller: Controller::Opponent,
    ..Filter::PLAYER
};

/// "target enchantment"
const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

fn mill(n: u8) -> Effect {
    Effect::Mill { who: Who::You, n }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Grande: Maralen, Fae Ascendant (NL 553) ----
        "Assert Perfection" => s(
            &["Target creature you control gets +1/+0 until end of turn. It deals damage equal to its power to up to one target creature an opponent controls."],
            |d, _| {
                let mut a = Ability::new(
                    vec![YOUR_CREATURE, OPP_CREATURE],
                    vec![Effect::Pump { slot: 0, power: 1, toughness: 0 }, Effect::Bite { from: 0, to: 1 }],
                );
                a.min_targets = Some(1); // the second target is "up to one"
                d.spell = Some(a);
            },
        ),
        "Aurora Awakener" => s(
            &[
                "Vivid \u{2014} When this creature enters, reveal cards from the top of your library until you reveal X permanent cards, where X is the number of colors among permanents you control. Put any number of those permanent cards onto the battlefield, then put the rest of the revealed cards on the bottom of your library in a random order.",
            ],
            |d, _| on(d, When::Enters, vec![], vec![lane(LpPaEffect::VividRevealPermanents)]),
        ),
        "Blight Rot" => s(&["Put four -1/-1 counters on target creature."], |d, _| {
            spell(d, vec![CREATURE], vec![lane(LpPaEffect::MinusCounters { slot: 0, n: 4 })])
        }),
        "Champions of the Perfect" => s(
            &[
                "As an additional cost to cast this spell, behold an Elf and exile it.",
                "Whenever you cast a creature spell, draw a card.",
                "When this creature leaves the battlefield, return the exiled card to its owner's hand.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::LpPaBeholdAndExile("Elf"));
                on(d, When::YouCastCreature, vec![], vec![draw(1)]);
                on(d, When::LeavesBattlefield, vec![], vec![lane(LpPaEffect::ReturnBeheldCardToHand)]);
            },
        ),
        "Chomping Changeling" => s(
            &["Changeling", "When this creature enters, destroy up to one target artifact or enchantment."],
            |d, _| {
                d.changeling = true;
                let ability = up_to(vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
                d.triggers.push(Trigger { when: When::Enters, ability });
            },
        ),
        "Creakwood Safewright" => s(
            &[
                "This creature enters with three -1/-1 counters on it.",
                "At the beginning of your end step, if there is an Elf card in your graveyard and this creature has a -1/-1 counter on it, remove a -1/-1 counter from this creature.",
            ],
            |d, _| {
                d.mana_ext.enters_with_minus_counters = 3;
                let when = When::EndStep { your_turn_only: true };
                let remove = lane(LpPaEffect::RemoveMinusCounterSelf);
                conditional(d, when, Condition::LpPaElfCardAndSourceMinusCounter, vec![], vec![remove]);
            },
        ),
        "Dawnhand Eulogist" => s(
            &[
                "When this creature enters, mill three cards. Then if there is an Elf card in your graveyard, each opponent loses 2 life and you gain 2 life.",
            ],
            |d, _| {
                let effects = vec![
                    mill(3),
                    lane(LpPaEffect::StopUnlessElfCardInYourGraveyard),
                    Effect::LoseLife { who: Who::EachOpponent, n: 2 },
                    Effect::GainLife { who: Who::You, n: 2 },
                ];
                on(d, When::Enters, vec![], effects);
            },
        ),
        "Eclipsed Realms" => s(
            &[
                "As this land enters, choose Elemental, Elf, Faerie, Giant, Goblin, Kithkin, Merfolk, or Treefolk.",
                "{T}: Add {C}.",
                "{T}: Add one mana of any color. Spend this mana only to cast a spell of the chosen type or activate an ability of a source of the chosen type.",
            ],
            |d, _| {
                d.choose_creature_type = true;
                d.creature_type_choices =
                    &["Elemental", "Elf", "Faerie", "Giant", "Goblin", "Kithkin", "Merfolk", "Treefolk"];
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.any_color_for_chosen_type = true;
                d.lp_pa.chosen_type_any_spell_or_source = true;
            },
        ),
        "Harmonized Crescendo" => s(
            &["Convoke", "Choose a creature type. Draw a card for each permanent you control of that type."],
            |d, _| {
                d.mana_ext.convoke = true;
                d.lp_pa.draw_per_chosen_type = true;
                spell(d, vec![], vec![lane(LpPaEffect::ChooseTypeDrawPerPermanent)]);
            },
        ),
        "Iron-Shield Elf" => s(&["Discard a card: This creature gains indestructible until end of turn. Tap it."], |d, _| {
            let effects = vec![Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE }, Effect::TapSelf];
            let n = activated(d, "", false, vec![], effects);
            d.activated[n].discard_cost = true;
        }),
        "Lluwen, Imperfect Naturalist" => s(
            &[
                "When Lluwen enters, mill four cards, then you may put a creature or land card from among the milled cards on top of your library.",
                "{2}{B/G}{B/G}{B/G}, {T}, Discard a land card: Create a 1/1 black and green Worm creature token for each land card in your graveyard.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![lane(LpPaEffect::MillMayTopCreatureOrLand(4))]);
                let worms = lane(LpPaEffect::TokensPerLandCardInYourGraveyard(t.worm_black_green));
                let n = activated(d, "{2}{B/G}{B/G}{B/G}", true, vec![], vec![worms]);
                d.activated[n].discard_land_card = true;
            },
        ),
        "Maralen, Fae Ascendant" => s(
            &[
                "Whenever Maralen or another Elf or Faerie you control enters, exile the top two cards of target opponent's library.",
                "Once each turn, you may cast a spell with mana value less than or equal to the number of Elves and Faeries you control from among cards exiled with Maralen this turn without paying its mana cost.",
            ],
            |d, _| {
                d.lp_pa.maralen = true;
                let exile = lane(LpPaEffect::MaralenExileTopTwo { slot: 0 });
                on(d, When::Enters, vec![OPPONENT], vec![exile]);
                on(d, When::AnotherYouControlEntersWithAnySubtype(&["Elf", "Faerie"]), vec![OPPONENT], vec![exile]);
            },
        ),
        "Moonglove Extractor" => s(&["Whenever this creature attacks, you draw a card and lose 1 life."], |d, _| {
            on(d, When::Attacks, vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]);
        }),
        "Morcant's Eyes" => s(
            &[
                "At the beginning of your upkeep, surveil 1.",
                "{4}{G}{G}, Sacrifice this enchantment: Create X 2/2 black and green Elf creature tokens, where X is the number of Elf cards in your graveyard. Activate only as a sorcery.",
            ],
            |d, t| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Surveil { n: 1 }]);
                let elves = lane(LpPaEffect::TokensPerSubtypeCardInYourGraveyard("Elf", t.elf_black_green));
                let n = activated(d, "{4}{G}{G}", false, vec![], vec![elves]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Rimefire Torque" => s(
            &[
                "As this artifact enters, choose a creature type.",
                "Whenever a permanent you control of the chosen type enters, put a charge counter on this artifact.",
                "{T}, Remove three charge counters from this artifact: When you next cast an instant or sorcery spell this turn, copy it. You may choose new targets for the copy.",
            ],
            |d, _| {
                d.choose_creature_type = true;
                on(d, When::PermanentYouControlOfChosenTypeEnters, vec![], vec![Effect::KindCounterSelf(1)]);
                // The delayed trigger (Ral, Storm Conduit's): trigger 1 copies the spell in `extra`.
                on(d, When::Never, vec![], vec![Effect::CopySpellNewTargets]);
                let n = activated(d, "", true, vec![], vec![Effect::CopyNextInstantOrSorceryThisTurn(1)]);
                d.activated[n].remove_counters_self = 3;
            },
        ),
        "Scarblade Scout" => s(&["When this creature enters, mill two cards."], |d, _| {
            on(d, When::Enters, vec![], vec![mill(2)]);
        }),
        "Trystan, Callous Cultivator // Trystan, Penitent Culler" => s(
            &[
                "Whenever this creature enters or transforms into Trystan, Callous Cultivator, mill three cards. Then if there is an Elf card in your graveyard, you gain 2 life.",
                "At the beginning of your first main phase, you may pay {B}. If you do, transform Trystan.",
                "Back: Whenever this creature transforms into Trystan, Penitent Culler, mill three cards, then you may exile an Elf card from your graveyard. If you do, each opponent loses 2 life.",
                "Back: At the beginning of your first main phase, you may pay {G}. If you do, transform Trystan.",
            ],
            |d, _| {
                for when in [When::Enters, When::TransformsIntoThisFace] {
                    let gain = Effect::GainLife { who: Who::You, n: 2 };
                    on(d, when, vec![], vec![mill(3), lane(LpPaEffect::StopUnlessElfCardInYourGraveyard), gain]);
                }
                let pay_b = Effect::MayPay(ManaCost::parse("{B}").expect("cost"));
                on(d, When::FirstMainPhaseYourTurn, vec![], vec![pay_b, Effect::TransformSelf]);
                let b = d.back.as_mut().expect("Trystan, Penitent Culler");
                b.lp_pa.exile_elf_card = true;
                let drain = vec![
                    mill(3),
                    lane(LpPaEffect::MayExileElfCardFromYourGraveyard),
                    Effect::LoseLife { who: Who::EachOpponent, n: 2 },
                ];
                on(b, When::TransformsIntoThisFace, vec![], drain);
                let pay_g = Effect::MayPay(ManaCost::parse("{G}").expect("cost"));
                on(b, When::FirstMainPhaseYourTurn, vec![], vec![pay_g, Effect::TransformSelf]);
            },
        ),
        "Unforgiving Aim" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Destroy target creature with flying.",
                "\u{2022} Destroy target enchantment.",
                "\u{2022} Create a 2/2 black and green Elf creature token.",
            ],
            |d, t| {
                let flier = Filter { creature_needs_flying: true, ..CREATURE };
                modes(
                    d,
                    vec![
                        Ability::new(vec![flier], vec![Effect::Destroy(0)]),
                        Ability::new(vec![ENCHANTMENT], vec![Effect::Destroy(0)]),
                        Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: t.elf_black_green, n: 1 }]),
                    ],
                );
            },
        ),
        _ => None,
    }
}

/// Every card this lane scripts.
pub const PG_LP_PA_SCRIPTED: &[&str] = &[
    "Assert Perfection",
    "Aurora Awakener",
    "Blight Rot",
    "Champions of the Perfect",
    "Chomping Changeling",
    "Creakwood Safewright",
    "Dawnhand Eulogist",
    "Eclipsed Realms",
    "Harmonized Crescendo",
    "Iron-Shield Elf",
    "Lluwen, Imperfect Naturalist",
    "Maralen, Fae Ascendant",
    "Moonglove Extractor",
    "Morcant's Eyes",
    "Rimefire Torque",
    "Scarblade Scout",
    "Trystan, Callous Cultivator // Trystan, Penitent Culler",
    "Unforgiving Aim",
];
