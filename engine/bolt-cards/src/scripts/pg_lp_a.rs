//! Playgroup decks, Mac lane A: Adam's Angels (NL 101, commander Giada, Font of Hope).
//! Conventions: docs/lane-brief.md. Card text: assets/CMD_oracle.json. Tests: tests/pg_lp_a.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpAEffect;

fn lane(e: LpAEffect) -> Effect {
    Effect::LaneLpA(e)
}

/// A static ability on `scope` with this P/T change, keywords and condition.
fn anthem(
    d: &mut CardDef,
    scope: Scope,
    power: i32,
    toughness: i32,
    keywords: Keywords,
    condition: Option<StaticCondition>,
) {
    static_on(d, scope, false, keywords);
    let st = d.statics.last_mut().expect("just added");
    st.power = power;
    st.toughness = toughness;
    st.condition = condition;
}

/// "Cycling {cost}": "{cost}, Discard this card: Draw a card." from your hand.
fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
    d.activated[n].cycling = true;
}

const DESTROY_ALL_ARTIFACTS_AND_ENCHANTMENTS: Effect = Effect::DestroyAllMatching {
    artifacts: true,
    enchantments: true,
    creature_mv: (0, 0),
};

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Angel of Serenity" => s(
            &[
                "When this creature enters, you may exile up to three other target creatures from the battlefield and/or creature cards from graveyards.",
                "When this creature leaves the battlefield, return the exiled cards to their owners' hands.",
            ],
            |d, _| {
                // "You may ... up to three": choosing no targets is declining.
                let f = Filter {
                    players: false,
                    planeswalkers: false,
                    other: true,
                    graveyard: Some(true),
                    lpa_or_battlefield_creature: true,
                    ..Filter::ANY
                };
                let mut a = Ability::new(vec![f; 3], vec![lane(LpAEffect::SerenityExile)]);
                a.min_targets = Some(0);
                d.triggers.push(Trigger { when: When::Enters, ability: a });
                on(d, When::LeavesBattlefield, vec![], vec![lane(LpAEffect::SerenityReturn)]);
            },
        ),
        "Angel of Vitality" => s(
            &[
                "If you would gain life, you gain that much life plus 1 instead.",
                "This creature gets +2/+2 as long as you have 25 or more life.",
            ],
            |d, _| {
                d.lp_a.life_gain_plus_one = true;
                anthem(d, Scope::This, 2, 2, Keywords::NONE, Some(StaticCondition::LifeAtLeast(25)));
            },
        ),
        "Angelic Accord" => s(
            &["At the beginning of each end step, if you gained 4 or more life this turn, create a 4/4 white Angel creature token with flying."],
            |d, t| {
                let angel = Effect::CreateToken { who: Who::You, def: t.angel_4, n: 1 };
                let gained = Condition::LpALifeGainedThisTurnAtLeast(4);
                conditional(d, When::EndStep { your_turn_only: false }, gained, vec![], vec![angel]);
            },
        ),
        "Arch of Orazca" => s(
            &["Ascend", "{T}: Add {C}.", "{5}, {T}: Draw a card. Activate only if you have the city's blessing."],
            |d, _| {
                d.ascend = true;
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let n = activated(d, "{5}", true, vec![], vec![draw(1)]);
                d.activated[n].lpa_only_if = Some(Condition::YouHaveCitysBlessing);
            },
        ),
        "Arden Angel" => s(
            &["At the beginning of your upkeep, if Arden Angel is in your graveyard, roll a four-sided die. If the result is 1, return Arden Angel from your graveyard to the battlefield."],
            |d, _| on(d, When::LpAYourUpkeepInGraveyard, vec![], vec![lane(LpAEffect::RollD4ReturnSourceOn1)]),
        ),
        "Cosmos Elixir" => s(
            &["At the beginning of your end step, draw a card if your life total is greater than your starting life total. Otherwise, you gain 2 life."],
            |d, _| {
                let e = lane(LpAEffect::DrawIfAboveStartingElseGain { gain: 2 });
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![e]);
            },
        ),
        "Emeria Shepherd" => s(
            &["Landfall \u{2014} Whenever a land you control enters, you may return target nonland permanent card from your graveyard to your hand. If that land is a Plains, you may return that nonland permanent card to the battlefield instead."],
            |d, _| {
                let card = Filter { nonland_permanents: true, ..graveyard_cards(false, Controller::You) };
                may(d, When::LpALandYouControlEnters, vec![card], vec![lane(LpAEffect::ShepherdReturn)]);
            },
        ),
        "Endless Atlas" => s(
            &["{2}, {T}: Draw a card. Activate only if you control three or more lands with the same name."],
            |d, _| {
                let n = activated(d, "{2}", true, vec![], vec![draw(1)]);
                d.activated[n].lpa_only_if = Some(Condition::LpALandsWithSameNameAtLeast(3));
            },
        ),
        "Griffin Aerie" => s(
            &["At the beginning of your end step, if you gained 3 or more life this turn, create a 2/2 white Griffin creature token with flying."],
            |d, t| {
                let griffin = Effect::CreateToken { who: Who::You, def: t.griffin_flying, n: 1 };
                let gained = Condition::LpALifeGainedThisTurnAtLeast(3);
                conditional(d, When::EndStep { your_turn_only: true }, gained, vec![], vec![griffin]);
            },
        ),
        "Heirloom Blade" => s(
            &[
                "Equipped creature gets +3/+1.",
                "Whenever equipped creature dies, you may reveal cards from the top of your library until you reveal a creature card that shares a creature type with it. Put that card into your hand and the rest on the bottom of your library in a random order.",
                "Equip {1}",
            ],
            |d, _| {
                attached(d, false, 3, 1, Keywords::NONE);
                // Lane F's equipped-dies event carries the creature that died (`extra`).
                may(d, When::LpFEquippedDies, vec![], vec![lane(LpAEffect::RevealUntilSharesTypeWithExtra)]);
                equip(d, "{1}");
            },
        ),
        "Karoo" => s(
            &[
                "This land enters tapped.",
                "When this land enters, sacrifice it unless you return an untapped Plains you control to its owner's hand.",
                "{T}: Add {C}{W}.",
            ],
            |d, _| {
                d.enters_tapped = true;
                on(d, When::Enters, vec![], vec![lane(LpAEffect::ReturnUntappedSubtypeOrSacrifice("Plains"))]);
                let c = ManaSource { colorless: true, ..ManaSource::default() };
                d.paid_mana = Some((ManaCost::default(), [c, ManaSource::of(&[Color::White])]));
            },
        ),
        "Keeper of the Accord" => s(
            &[
                "At the beginning of each opponent's end step, if that player controls more creatures than you, create a 1/1 white Soldier creature token.",
                "At the beginning of each opponent's end step, if that player controls more lands than you, you may search your library for a basic Plains card, put it onto the battlefield tapped, then shuffle.",
            ],
            |d, t| {
                let each_end = When::EndStep { your_turn_only: false };
                let soldier = Effect::CreateToken { who: Who::You, def: t.soldier, n: 1 };
                conditional(d, each_end, Condition::LpAActiveOpponentControlsMoreCreatures, vec![], vec![soldier]);
                let plains = SearchFor::LandTypes { types: land_types(&["Plains"]), basic: true };
                let mut a = Ability::new(vec![], vec![search(plains, SearchTo::Battlefield { tapped: true })]);
                a.condition = Some(Condition::LpAActiveOpponentControlsMoreLands);
                a.optional = true;
                d.triggers.push(Trigger { when: each_end, ability: a });
            },
        ),
        "Kindred Boon" => s(
            &[
                "As this enchantment enters, choose a creature type.",
                "{1}{W}: Put a divinity counter on target creature you control of the chosen type.",
                "Each creature you control with a divinity counter on it has indestructible.",
            ],
            |d, _| {
                d.choose_creature_type = true;
                let chosen = Filter { of_source_chosen_type: true, ..YOUR_CREATURE };
                activated(d, "{1}{W}", false, vec![chosen], vec![lane(LpAEffect::DivinityCounter(0))]);
                static_on(d, Scope::LpAYourCreaturesWithDivinity, false, Keywords::INDESTRUCTIBLE);
            },
        ),
        "Mazemind Tome" => s(
            &[
                "{T}, Put a page counter on this artifact: Scry 1.",
                "{2}, {T}, Put a page counter on this artifact: Draw a card.",
                "When there are four or more page counters on this artifact, exile it. If you do, you gain 4 life.",
            ],
            |d, _| {
                // Page counters are its kind counters (`Object::kind_counters`).
                let n = activated(d, "", true, vec![], vec![Effect::Scry { n: 1 }]);
                d.activated[n].lpa_add_kind_counter = true;
                let n = activated(d, "{2}", true, vec![], vec![draw(1)]);
                d.activated[n].lpa_add_kind_counter = true;
                on(d, When::KindCountersReachOnThis(4), vec![], vec![lane(LpAEffect::ExileSourceThenGain(4))]);
            },
        ),
        "Oketra's Monument" => s(
            &[
                "White creature spells you cast cost {1} less to cast.",
                "Whenever you cast a creature spell, create a 1/1 white Warrior creature token with vigilance.",
            ],
            |d, t| {
                d.lp_a.white_creature_spell_discount = 1;
                let warrior = Effect::CreateToken { who: Who::You, def: t.warrior_white, n: 1 };
                let vigilance = Effect::LaneS15(bolt_core::S15Effect::GrantCreatedPermanently(Keywords::VIGILANCE));
                on(d, When::YouCastCreature, vec![], vec![warrior, vigilance]);
            },
        ),
        "Righteous Valkyrie" => s(
            &[
                "Whenever another Angel or Cleric you control enters, you gain life equal to that creature's toughness.",
                "As long as you have at least 7 life more than your starting life total, creatures you control get +2/+2.",
            ],
            |d, _| {
                let it = Filter { triggering: true, ..CREATURE };
                let when = When::AnotherYouControlEntersWithAnySubtype(&["Angel", "Cleric"]);
                on(d, when, vec![it], vec![Effect::GainLifeEqualSlotToughness(0)]);
                let seven = Some(StaticCondition::LpALifeAtLeastStartingPlus(7));
                anthem(d, Scope::YourCreatures, 2, 2, Keywords::NONE, seven);
            },
        ),
        "Search for Glory" => s(
            &["Search your library for a snow permanent card, a legendary card, or a Saga card, reveal it, put it into your hand, then shuffle. You gain 1 life for each {S} spent to cast this spell."],
            |d, _| {
                d.x_is_snow_spent = true;
                let find = search(SearchFor::LpASnowLegendaryOrSaga, SearchTo::Hand);
                spell(d, vec![], vec![find, lane(LpAEffect::GainLifeX)]);
            },
        ),
        "Speaker of the Heavens" => s(
            &["{T}: Create a 4/4 white Angel creature token with flying. Activate only if you have at least 7 life more than your starting life total and only as a sorcery."],
            |d, t| {
                let angel = Effect::CreateToken { who: Who::You, def: t.angel_4, n: 1 };
                let n = activated(d, "", true, vec![], vec![angel]);
                d.activated[n].sorcery = true;
                d.activated[n].lpa_only_if = Some(Condition::LifeAtLeastStartingPlus(7));
            },
        ),
        "The Book of Exalted Deeds" => s(
            &[
                "At the beginning of your end step, if you gained 3 or more life this turn, create a 3/3 white Angel creature token with flying.",
                "{W}{W}{W}, {T}, Exile The Book of Exalted Deeds: Put an enlightened counter on target Angel. It gains \"You can't lose the game and your opponents can't win the game.\" Activate only as a sorcery.",
            ],
            |d, t| {
                let angel = Effect::CreateToken { who: Who::You, def: t.angel_3, n: 1 };
                let gained = Condition::LpALifeGainedThisTurnAtLeast(3);
                conditional(d, When::EndStep { your_turn_only: true }, gained, vec![], vec![angel]);
                let target = Filter { subtype: Some("Angel"), ..CREATURE };
                let n = activated(d, "{W}{W}{W}", true, vec![target], vec![lane(LpAEffect::Enlighten(0))]);
                d.activated[n].exile_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Tome of Legends" => s(
            &[
                "This artifact enters with a page counter on it.",
                "Whenever your commander enters or attacks, put a page counter on this artifact.",
                "{1}, {T}, Remove a page counter from this artifact: Draw a card.",
            ],
            |d, _| {
                // Page counters are its kind counters (`Object::kind_counters`).
                d.zones.enters_with_kind_counters = 1;
                on(d, When::LpAYourCommanderEntersOrAttacks, vec![], vec![Effect::KindCounterSelf(1)]);
                let n = activated(d, "{1}", true, vec![], vec![draw(1)]);
                d.activated[n].remove_kind_counters = 1;
            },
        ),
        "Valkyrie Harbinger" => s(
            &["At the beginning of each end step, if you gained 4 or more life this turn, create a 4/4 white Angel creature token with flying and vigilance."],
            |d, t| {
                let angel = Effect::CreateToken { who: Who::You, def: t.angel_4_vigilance, n: 1 };
                let gained = Condition::LpALifeGainedThisTurnAtLeast(4);
                conditional(d, When::EndStep { your_turn_only: false }, gained, vec![], vec![angel]);
            },
        ),
        "Breathkeeper Seraph" => s(
            &[
                "Flying, soulbond",
                "As long as Breathkeeper Seraph is paired with another creature, each of those creatures has \"When this creature dies, you may return it to the battlefield under its owner's control at the beginning of your next upkeep.\"",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::FLYING);
                // Soulbond: pair as it enters, or as another creature enters while it's unpaired.
                may(d, When::Enters, vec![], vec![Effect::SoulbondPairOnEnter]);
                let it = Filter { triggering: true, ..CREATURE };
                may(d, When::AnotherCreatureYouControlEnters, vec![it], vec![Effect::SoulbondPairWith(0)]);
                d.lp_a.soulbond_dies_return = true;
                on(d, When::LpAPairedDies, vec![], vec![lane(LpAEffect::ReturnExtraAtYourNextUpkeep)]);
                may(d, When::LpAReturnAtYourUpkeep, vec![], vec![lane(LpAEffect::ReturnExtraUnderOwner)]);
            },
        ),
        "Dawnbreak Reclaimer" => s(
            &["At the beginning of your end step, choose a creature card in an opponent's graveyard, then that player chooses a creature card in your graveyard. You may return those cards to the battlefield under their owners' control."],
            |d, _| on(d, When::EndStep { your_turn_only: true }, vec![], vec![lane(LpAEffect::ReclaimerChoose)]),
        ),
        "Angelic Field Marshal" => s(
            &["Lieutenant \u{2014} As long as you control your commander, this creature gets +2/+2 and creatures you control have vigilance."],
            |d, _| {
                let commander = Some(StaticCondition::LpJControlCommander);
                anthem(d, Scope::This, 2, 2, Keywords::NONE, commander);
                anthem(d, Scope::YourCreatures, 0, 0, Keywords::VIGILANCE, commander);
            },
        ),
        "Bishop of Wings" => s(
            &[
                "Whenever an Angel you control enters, you gain 4 life.",
                "Whenever an Angel you control dies, create a 1/1 white Spirit creature token with flying.",
            ],
            |d, t| {
                on(d, When::SubtypeYouControlEnters("Angel"), vec![], vec![gain(4)]);
                // Bishop itself, if it's an Angel too, counts (it looks back as it dies).
                let spirit = Effect::CreateToken { who: Who::You, def: t.spirit, n: 1 };
                on(d, When::ThisOrAnotherYouControlDiesWithSubtype("Angel"), vec![], vec![spirit]);
            },
        ),
        "Cleansing Nova" => s(
            &["Choose one \u{2014}", "\u{2022} Destroy all creatures.", "\u{2022} Destroy all artifacts and enchantments."],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![Effect::DestroyAllCreatures]),
                        Ability::new(vec![], vec![DESTROY_ALL_ARTIFACTS_AND_ENCHANTMENTS]),
                    ],
                )
            },
        ),
        "Dismantling Wave" => s(
            &[
                "For each opponent, destroy up to one target artifact or enchantment that player controls.",
                "Cycling {6}{W}{W}",
                "When you cycle this card, destroy all artifacts and enchantments.",
            ],
            |d, _| {
                // Per opponent, up to one target (lane PD's per-player slots; one in a 1v1 game).
                let theirs = ARTIFACT_OR_ENCHANTMENT.controlled_by(Controller::Opponent);
                d.spell = Some(up_to(per_player(theirs, bolt_core::LpPdSlot::EachUpTo), per_slot(theirs, Effect::Destroy)));
                cycling(d, "{6}{W}{W}");
                on(d, When::YouCycleThis, vec![], vec![DESTROY_ALL_ARTIFACTS_AND_ENCHANTMENTS]);
            },
        ),
        "Emeria, the Sky Ruin" => s(
            &[
                "This land enters tapped.",
                "At the beginning of your upkeep, if you control seven or more Plains, you may return target creature card from your graveyard to the battlefield.",
                "{T}: Add {W}.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::White]));
                let mut a = Ability::new(vec![graveyard_cards(true, Controller::You)], vec![Effect::Reanimate(0)]);
                a.condition = Some(Condition::ControlSubtypeAtLeast("Plains", 7));
                a.optional = true;
                d.triggers.push(Trigger { when: When::Upkeep { your_turn_only: true }, ability: a });
            },
        ),
        "Invoke the Divine" => s(&["Destroy target artifact or enchantment. You gain 4 life."], |d, _| {
            spell(d, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0), gain(4)]);
        }),
        "Marble Diamond" => s(&["This artifact enters tapped.", "{T}: Add {W}."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::White]));
        }),
        "Pearl Medallion" => s(&["White spells you cast cost {1} less to cast."], |d, _| {
            d.mana_ext.colored_spell_discount = Some(([true, false, false, false, false], 1));
        }),
        "Seraph Sanctuary" => s(
            &["When this land enters, you gain 1 life.", "Whenever an Angel you control enters, you gain 1 life.", "{T}: Add {C}."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                on(d, When::Enters, vec![], vec![gain(1)]);
                on(d, When::SubtypeYouControlEnters("Angel"), vec![], vec![gain(1)]);
            },
        ),
        "Shattered Angel" => s(&["Whenever a land an opponent controls enters, you may gain 3 life."], |d, _| {
            may(d, When::LandOpponentControlsEnters, vec![], vec![gain(3)]);
        }),
        "Starnheim Aspirant" => s(&["Angel spells you cast cost {2} less to cast."], |d, _| {
            d.mana_ext.subtype_spell_discount = Some(("Angel", 2));
        }),
        _ => None,
    }
}

pub const PG_LP_A_SCRIPTED: &[&str] = &[
    "Angel of Serenity",
    "Angel of Vitality",
    "Angelic Accord",
    "Angelic Field Marshal",
    "Arch of Orazca",
    "Arden Angel",
    "Bishop of Wings",
    "Breathkeeper Seraph",
    "Cleansing Nova",
    "Dawnbreak Reclaimer",
    "Cosmos Elixir",
    "Dismantling Wave",
    "Emeria Shepherd",
    "Emeria, the Sky Ruin",
    "Endless Atlas",
    "Griffin Aerie",
    "Heirloom Blade",
    "Invoke the Divine",
    "Karoo",
    "Keeper of the Accord",
    "Kindred Boon",
    "Marble Diamond",
    "Mazemind Tome",
    "Oketra's Monument",
    "Pearl Medallion",
    "Righteous Valkyrie",
    "Search for Glory",
    "Seraph Sanctuary",
    "Shattered Angel",
    "Speaker of the Heavens",
    "Starnheim Aspirant",
    "The Book of Exalted Deeds",
    "Tome of Legends",
    "Valkyrie Harbinger",
];
