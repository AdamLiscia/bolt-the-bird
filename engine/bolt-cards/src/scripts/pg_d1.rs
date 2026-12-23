//! Playgroup decks (Nerd Leagues), lane D1 (the desktop): the cards for the deck in handoff/lanes/d1.json. Conventions:
//! docs/lane-brief.md. Card text: assets/PG_oracle.json (in the CMD pool). Tests: tests/pg_d1.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::ManaCount;

/// Any creature card (a search with no mana value limit).
const ANY_CREATURE_CARD: SearchFor = SearchFor::CreatureMvAtLeast(0);

/// An Urza land: {C}, or `n` colorless while you control Urza's Mine, Power-Plant and Tower.
fn urza_land(d: &mut CardDef, n: u8) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
    d.mana_ext.tron_amount = n;
}

/// Foretell (CR 702.143): "During your turn, you may pay {2} and exile this card from your hand
/// face down. Cast it on a later turn for its foretell cost." The card is exiled face up here.
fn foretell(d: &mut CardDef, cost: &str) {
    d.mana_ext.foretell = ManaCost::parse(cost);
    let n = activated(d, "{2}", false, vec![], vec![]);
    d.activated[n].foretell = true;
    d.activated[n].your_turn_only = true;
}

/// Exalted (CR 702.83): "Whenever a creature you control attacks alone, that creature gets +1/+1
/// until end of turn." Each instance triggers on your attack and checks for a lone attacker.
fn exalted(d: &mut CardDef) {
    on(d, When::YouAttack, vec![], vec![Effect::Exalted]);
}

/// "Enchant land", with "Whenever enchanted land is tapped for mana, its controller adds an
/// additional one mana of any color."
fn mana_aura(d: &mut CardDef) {
    d.aura = true;
    let land = Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        lands: true,
        ..Filter::ANY
    };
    d.spell = Some(Ability::new(vec![land], vec![]));
    d.mana_ext.enchanted_land_extra_any = true;
}

/// "Return a [subtype] you control to its owner's hand: Untap target creature. Activate only once
/// each turn." (Quirion Ranger, Wirewood Symbiote)
fn return_to_untap(d: &mut CardDef, sub: &'static str) {
    let n = activated(d, "", false, vec![CREATURE], vec![Effect::UntapTarget(0)]);
    d.activated[n].return_own_subtype = Some(sub);
    d.activated[n].once_each_turn = true;
}

/// Extort (CR 702.101): "Whenever you cast a spell, you may pay {W/B}. If you do, each opponent
/// loses 1 life and you gain that much life."
fn extort(d: &mut CardDef) {
    let pay = Effect::MayPay(ManaCost::parse("{W/B}").expect("cost"));
    on(
        d,
        When::YouCast,
        vec![],
        vec![
            pay,
            Effect::LoseLife {
                who: Who::EachOpponent,
                n: 1,
            },
            Effect::GainLife { who: Who::You, n: 1 },
        ],
    );
}

/// "Evoke {cost}" (CR 702.74): an alternative cost, and sacrificed when it enters if paid.
fn evoke(d: &mut CardDef, cost: &str) {
    d.alt_cost = Some((ManaCost::parse(cost).expect("cost"), 0));
    d.mana_ext.evoke = true;
    on(d, When::Enters, vec![], vec![Effect::SacrificeIfEvoked]);
}

/// "Cycling {cost}": "{cost}, Discard this card: Draw a card." from your hand.
fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
    d.activated[n].cycling = true;
}

/// "Creatures [you control] of the chosen color get +1/+1." (Caged Sun, Gauntlet of Power)
fn chosen_color_anthem(d: &mut CardDef, scope: Scope) {
    d.statics.push(Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope,
        your_turn_only: false,
        condition: None,
        power: 1,
        toughness: 1,
        keywords: Keywords::NONE,
        set_colors: None,
        becomes_land: false,
    });
}

/// Madness (CR 702.35): discarded, it's exiled and may be cast for `cost` (`Effect::MadnessCastWindow`).
fn madness(d: &mut CardDef, cost: &str) {
    d.mana_ext.madness = Some(ManaCost::parse(cost).expect("cost"));
    on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Ygra, Eater of All (Grande) ----
        "Ashnod's Altar" => s(&["Sacrifice a creature: Add {C}{C}."], |d, _| {
            // A mana ability (it resolves at once, CR 605.3a), activated at priority: the automatic
            // payer never sacrifices creatures.
            let n = activated(d, "", false, vec![], vec![Effect::AddColorless(2)]);
            d.activated[n].sacrifice_other_creature = true; // an artifact: "another" is any creature
        }),
        "Worldly Tutor" => s(&["Search your library for a creature card, reveal it, then shuffle and put the card on top."], |d, _| {
            spell(d, vec![], vec![search(ANY_CREATURE_CARD, SearchTo::Top)])
        }),
        "Warren Soultrader" => s(&["Pay 1 life, Sacrifice another creature: Create a Treasure token."], |d, t| {
            let n = activated(d, "", false, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
            d.activated[n].life = 1;
            d.activated[n].sacrifice_other_creature = true;
        }),
        "Blood Artist" => s(&["Whenever this creature or another creature dies, target player loses 1 life and you gain 1 life."], |d, _| {
            let drain = vec![Effect::LoseLife { who: Who::TargetPlayer(0), n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
            on(d, When::Dies, vec![Filter::PLAYER], drain.clone());
            on(d, When::AnotherCreatureDies, vec![Filter::PLAYER], drain);
        }),
        "Night's Whisper" => s(&["You draw two cards and lose 2 life."], |d, _| {
            spell(d, vec![], vec![draw(2), Effect::LoseLife { who: Who::You, n: 2 }])
        }),
        "Dictate of Erebos" => s(&["Whenever a creature you control dies, each opponent sacrifices a creature of their choice."], |d, _| {
            on(d, When::CreatureYouControlDies, vec![], vec![Effect::SacrificeCreatures { who: Who::EachOpponent, n: 1 }])
        }),
        "Phyrexian Altar" => s(&["Sacrifice a creature: Add one mana of any color."], |d, _| {
            // Activated at priority, like Ashnod's Altar.
            let n = activated(d, "", false, vec![], vec![Effect::AddManaAnyColor]);
            d.activated[n].sacrifice_other_creature = true;
        }),
        "Sign in Blood" => s(&["Target player draws two cards and loses 2 life."], |d, _| {
            spell(
                d,
                vec![Filter::PLAYER],
                vec![Effect::Draw { who: Who::TargetPlayer(0), n: 2 }, Effect::LoseLife { who: Who::TargetPlayer(0), n: 2 }],
            )
        }),
        "Viscera Seer" => s(&["Sacrifice a creature: Scry 1."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::Scry { n: 1 }]);
            d.activated[n].sacrifice_creature = true;
        }),
        "Blasting Station" => s(
            &["{T}, Sacrifice a creature: This artifact deals 1 damage to any target.", "Whenever a creature enters, you may untap this artifact."],
            |d, _| {
                let n = activated(d, "", true, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
                d.activated[n].sacrifice_other_creature = true;
                // "A creature": one of yours or one of the opponent's.
                may(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::UntapSelf]);
                may(d, When::CreatureOpponentControlsEnters, vec![], vec![Effect::UntapSelf]);
            },
        ),
        "Carrion Feeder" => s(&["This creature can't block.", "Sacrifice a creature: Put a +1/+1 counter on this creature."], |d, _| {
            d.cant_block = true;
            let n = activated(d, "", false, vec![], vec![Effect::CountersSelf { n: 1 }]);
            d.activated[n].sacrifice_creature = true;
        }),
        "Darkbore Pathway // Slitherbore Pathway" => s(&["{T}: Add {B}.", "Back: {T}: Add {G}."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Black]));
            d.modal_back = true;
            d.back.as_mut().expect("Slitherbore Pathway").mana = Some(ManaSource::of(&[Color::Green]));
        }),
        "Fyndhorn Elves" => s(&["{T}: Add {G}."], |d, _| d.mana = Some(ManaSource::of(&[Color::Green]))),
        "Krosan Grip" => s(&["Split second", "Destroy target artifact or enchantment."], |d, _| {
            d.split_second = true;
            spell(d, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
        }),
        "Abrupt Decay" => s(&["This spell can't be countered.", "Destroy target nonland permanent with mana value 3 or less."], |d, _| {
            d.uncounterable = true;
            let f = Filter { controller: Controller::Any, max_mana_value: Some(3), ..OPP_NONLAND };
            spell(d, vec![f], vec![Effect::Destroy(0)]);
        }),
        "Elves of Deep Shadow" => s(&["{T}: Add {B}. This creature deals 1 damage to you."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Black]));
            d.mana_tap_damage = 1;
        }),
        // ---- Raggadragga, Goreguts Boss (Adam) ----
        "Beast Whisperer" => s(&["Whenever you cast a creature spell, draw a card."], |d, _| {
            on(d, When::YouCastCreature, vec![], vec![draw(1)])
        }),
        "Staff of Domination" => s(
            &[
                "{1}: Untap this artifact.",
                "{2}, {T}: You gain 1 life.",
                "{3}, {T}: Untap target creature.",
                "{4}, {T}: Tap target creature.",
                "{5}, {T}: Draw a card.",
            ],
            |d, _| {
                activated(d, "{1}", false, vec![], vec![Effect::UntapSelf]);
                activated(d, "{2}", true, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
                activated(d, "{3}", true, vec![CREATURE], vec![Effect::UntapTarget(0)]);
                activated(d, "{4}", true, vec![CREATURE], vec![Effect::Tap(0)]);
                activated(d, "{5}", true, vec![], vec![draw(1)]);
            },
        ),
        "Fires of Yavimaya" => s(
            &["Creatures you control have haste.", "Sacrifice this enchantment: Target creature gets +2/+2 until end of turn."],
            |d, _| {
                static_on(d, Scope::YourCreatures, false, Keywords::HASTE);
                let n = activated(d, "", false, vec![CREATURE], vec![Effect::Pump { slot: 0, power: 2, toughness: 2 }]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Wirewood Lodge" => s(&["{T}: Add {C}.", "{G}, {T}: Untap target Elf."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            // Elves are creatures (an Elf can only be a creature or a kindred card).
            let elf = Filter { subtype: Some("Elf"), ..CREATURE };
            activated(d, "{G}", true, vec![elf], vec![Effect::UntapTarget(0)]);
        }),
        "Boreal Druid" => s(&["{T}: Add {C}."], |d, _| d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() })),
        "Cragcrown Pathway // Timbercrown Pathway" => s(&["{T}: Add {R}.", "Back: {T}: Add {G}."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Red]));
            d.modal_back = true;
            d.back.as_mut().expect("Timbercrown Pathway").mana = Some(ManaSource::of(&[Color::Green]));
        }),
        "Marwyn, the Nurturer" => s(
            &["Whenever another Elf you control enters, put a +1/+1 counter on Marwyn.", "{T}: Add an amount of {G} equal to Marwyn's power."],
            |d, _| {
                on(d, When::AnotherYouControlEntersWithSubtype("Elf"), vec![], vec![Effect::CountersSelf { n: 1 }]);
                d.mana = Some(ManaSource::of(&[Color::Green]));
                d.mana_equal_power = true;
            },
        ),
        "Nature's Claim" => s(&["Destroy target artifact or enchantment. Its controller gains 4 life."], |d, _| {
            spell(d, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0), Effect::GainLife { who: Who::ControllerOf(0), n: 4 }])
        }),
        "Viridian Joiner" => s(&["{T}: Add an amount of {G} equal to this creature's power."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Green]));
            d.mana_equal_power = true;
        }),
        "Vitalize" => s(&["Untap all creatures you control."], |d, _| spell(d, vec![], vec![Effect::UntapCreaturesYouControl])),
        // ---- Atla Palani, Nest Tender (RuricMo) ----
        "Aura Shards" => s(&["Whenever a creature you control enters, you may destroy target artifact or enchantment."], |d, _| {
            // An enchantment: "a creature you control" is always another permanent.
            may(d, When::AnotherCreatureYouControlEnters, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)])
        }),
        "Impact Tremors" => s(&["Whenever a creature you control enters, this enchantment deals 1 damage to each opponent."], |d, _| {
            on(d, When::AnotherCreatureYouControlEnters, vec![], vec![damage(1, Recipient::EachOpponent)])
        }),
        "Goblin Bombardment" => s(&["Sacrifice a creature: This enchantment deals 1 damage to any target."], |d, _| {
            let n = activated(d, "", false, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
            d.activated[n].sacrifice_other_creature = true; // an enchantment: any creature
        }),
        "High Market" => s(&["{T}: Add {C}.", "{T}, Sacrifice a creature: You gain 1 life."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            let n = activated(d, "", true, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
            d.activated[n].sacrifice_other_creature = true; // a land: any creature
        }),
        "Jetmir's Garden" => s(&["This land enters tapped.", "Cycling {3}"], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Red, Color::Green, Color::White]));
            cycling(d, "{3}");
        }),
        "Jungle Shrine" => s(&["This land enters tapped.", "{T}: Add {R}, {G}, or {W}."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Red, Color::Green, Color::White]));
        }),
        "Fanatical Devotion" => s(&["Sacrifice a creature: Regenerate target creature."], |d, _| {
            let n = activated(d, "", false, vec![CREATURE], vec![Effect::Regenerate(0)]);
            d.activated[n].sacrifice_other_creature = true;
        }),
        "Samut, Voice of Dissent" => s(&["Other creatures you control have haste.", "{W}, {T}: Untap another target creature."], |d, _| {
            static_on(d, Scope::OtherYourCreatures, false, Keywords::HASTE);
            activated(d, "{W}", true, vec![Filter { other: true, ..CREATURE }], vec![Effect::UntapTarget(0)]);
        }),
        "Sheltering Landscape" => s(
            &[
                "{T}: Add {C}.",
                "{T}, Sacrifice this land: Search your library for a basic Mountain, Forest, or Plains card, put it onto the battlefield tapped, then shuffle.",
                "Cycling {R}{G}{W}",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let what = SearchFor::LandTypes { types: land_types(&["Mountain", "Forest", "Plains"]), basic: true };
                let n = activated(d, "", true, vec![], vec![search(what, SearchTo::Battlefield { tapped: true })]);
                d.activated[n].sacrifice_self = true;
                cycling(d, "{R}{G}{W}");
            },
        ),
        // ---- Karador, Ghost Chieftain (Grande) ----
        "Wood Elves" => s(
            &["When this creature enters, search your library for a Forest card, put that card onto the battlefield, then shuffle."],
            |d, _| {
                let forest = SearchFor::LandTypes { types: land_types(&["Forest"]), basic: false };
                on(d, When::Enters, vec![], vec![search(forest, SearchTo::Battlefield { tapped: false })]);
            },
        ),
        "Acidic Slime" => s(&["When this creature enters, destroy target artifact, enchantment, or land."], |d, _| {
            let f = Filter { lands: true, ..ARTIFACT_OR_ENCHANTMENT };
            on(d, When::Enters, vec![f], vec![Effect::Destroy(0)]);
        }),
        "Eladamri's Call" => s(&["Search your library for a creature card, reveal that card, put it into your hand, then shuffle."], |d, _| {
            spell(d, vec![], vec![search(ANY_CREATURE_CARD, SearchTo::Hand)])
        }),
        "Avacyn's Pilgrim" => s(&["{T}: Add {W}."], |d, _| d.mana = Some(ManaSource::of(&[Color::White]))),
        "Utter End" => s(&["Exile target nonland permanent."], |d, _| {
            spell(d, vec![Filter { controller: Controller::Any, ..OPP_NONLAND }], vec![Effect::Exile(0)])
        }),
        "Wight of the Reliquary" => s(
            &[
                "This creature gets +1/+1 for each creature card in your graveyard.",
                "{T}, Sacrifice another creature: Search your library for a land card, put it onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                d.pt_per_graveyard_creature = true;
                let n = activated(d, "", true, vec![], vec![search(SearchFor::Land, SearchTo::Battlefield { tapped: true })]);
                d.activated[n].sacrifice_other_creature = true;
            },
        ),
        // ---- Ral, Monsoon Mage // Ral, Leyline Prodigy (Time) ----
        "Gilded Lotus" => s(&["{T}: Add three mana of any one color."], |d, _| {
            d.mana = Some(ManaSource::of(&Color::ALL));
            d.mana_amount = 3;
        }),
        "Ash Barrens" => s(&["{T}: Add {C}.", "Basic landcycling {1}"], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            let n = activated(d, "{1}", false, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
            d.activated[n].from_hand_discard = true;
            d.activated[n].cycling = true;
        }),
        "Dismiss" => s(&["Counter target spell.", "Draw a card."], |d, _| spell(d, vec![SPELL], vec![Effect::Counter(0), draw(1)])),
        "Exclude" => s(&["Counter target creature spell.", "Draw a card."], |d, _| {
            spell(d, vec![Filter { spell_creature: Some(true), ..SPELL }], vec![Effect::Counter(0), draw(1)])
        }),
        "Gitaxian Probe" => s(&["Look at target player's hand.", "Draw a card."], |d, _| {
            // Looking at a hand is information only: no rules effect.
            spell(d, vec![Filter::PLAYER], vec![draw(1)])
        }),
        "Jwari Disruption // Jwari Ruins" => s(
            &["Counter target spell unless its controller pays {1}.", "Back: This land enters tapped.", "Back: {T}: Add {U}."],
            |d, _| {
                spell(d, vec![SPELL], vec![Effect::CounterUnlessPays(0, 1, 1)]);
                d.modal_back = true;
                let b = d.back.as_mut().expect("Jwari Ruins");
                b.enters_tapped = true;
                b.mana = Some(ManaSource::of(&[Color::Blue]));
            },
        ),
        "Lightning Bolt" => s(&["Lightning Bolt deals 3 damage to any target."], |d, _| {
            spell(d, vec![Filter::ANY], vec![damage(3, Recipient::Target(0))])
        }),
        "Neutralize" => s(&["Counter target spell.", "Cycling {2}"], |d, _| {
            spell(d, vec![SPELL], vec![Effect::Counter(0)]);
            cycling(d, "{2}");
        }),
        "Opportunity" => s(&["Target player draws four cards."], |d, _| {
            spell(d, vec![Filter::PLAYER], vec![Effect::Draw { who: Who::TargetPlayer(0), n: 4 }])
        }),
        "Prophetic Bolt" => s(
            &["Prophetic Bolt deals 4 damage to any target. Look at the top four cards of your library. Put one of those cards into your hand and the rest on the bottom of your library in any order."],
            |d, _| {
                let look = Effect::LookAtTop { n: 4, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: LookRest::BottomAnyOrderTakeOne };
                spell(d, vec![Filter::ANY], vec![damage(4, Recipient::Target(0)), look]);
            },
        ),
        "Rewind" => s(&["Counter target spell. Untap up to four lands."], |d, _| {
            // "Up to four lands": your own tapped ones, as Palinchron's.
            spell(d, vec![SPELL], vec![Effect::Counter(0), Effect::UntapLands(4)])
        }),
        // ---- Zacama, Primal Calamity (DonSpider) ----
        "Karametra, God of Harvests" => s(
            &[
                "As long as your devotion to green and white is less than seven, Karametra isn't a creature.",
                "Whenever you cast a creature spell, you may search your library for a Forest or Plains card, put it onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                d.creature_unless_devotion = Some(([true, false, false, false, true], 7));
                let what = SearchFor::LandTypes { types: land_types(&["Forest", "Plains"]), basic: false };
                may(d, When::YouCastCreature, vec![], vec![search(what, SearchTo::Battlefield { tapped: true })]);
            },
        ),
        "Stony Silence" => s(&["Activated abilities of artifacts can't be activated."], |d, _| d.stops_artifact_abilities = true),
        "Sunhome, Fortress of the Legion" => s(&["{T}: Add {C}.", "{2}{R}{W}, {T}: Target creature gains double strike until end of turn."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            activated(d, "{2}{R}{W}", true, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::DOUBLE_STRIKE }]);
        }),
        "Wilderness Reclamation" => s(&["At the beginning of your end step, untap all lands you control."], |d, _| {
            on(d, When::EndStep { your_turn_only: true }, vec![], vec![Effect::UntapLandsYouControl])
        }),
        "Zacama, Primal Calamity" => s(
            &[
                "When Zacama enters, if you cast it, untap all lands you control.",
                "{2}{R}: Zacama deals 3 damage to target creature.",
                "{2}{G}: Destroy target artifact or enchantment.",
                "{2}{W}: You gain 3 life.",
            ],
            |d, _| {
                on_if(d, Condition::CastIt, vec![], vec![Effect::UntapLandsYouControl]);
                activated(d, "{2}{R}", false, vec![CREATURE], vec![damage(3, Recipient::Target(0))]);
                activated(d, "{2}{G}", false, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
                activated(d, "{2}{W}", false, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]);
            },
        ),
        // ---- core theme d1 (mana, costs and keywords): the cards its pieces unblock ----
        "Ignoble Hierarch" => s(&["Exalted", "{T}: Add {B}, {R}, or {G}."], |d, _| {
            exalted(d);
            d.mana = Some(ManaSource::of(&[Color::Black, Color::Red, Color::Green]));
        }),
        "Glen Elendra Archmage" => s(&["{U}, Sacrifice this creature: Counter target noncreature spell.", "Persist"], |d, _| {
            let n = activated(d, "{U}", false, vec![Filter { spell_creature: Some(false), ..SPELL }], vec![Effect::Counter(0)]);
            d.activated[n].sacrifice_self = true;
            on(d, When::Dies, vec![], vec![Effect::Persist]);
        }),
        "Gray Merchant of Asphodel" => s(
            &["When this creature enters, each opponent loses X life, where X is your devotion to black. You gain life equal to the life lost this way."],
            |d, _| on(d, When::Enters, vec![], vec![Effect::DrainDevotion([false, false, true, false, false])]),
        ),
        "Nykthos, Shrine to Nyx" => s(
            &["{T}: Add {C}.", "{2}, {T}: Choose a color. Add an amount of mana of that color equal to your devotion to that color."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                // The color is chosen as it's activated: one ability per color (as Koma's modes). It uses
                // the stack, like the Altars' mana.
                for c in Color::ALL {
                    activated(d, "{2}", true, vec![], vec![Effect::AddManaDevotion(c)]);
                }
            },
        ),
        "Cabal Coffers" => s(&["{2}, {T}: Add {B} for each Swamp you control."], |d, _| {
            let count = ManaCount::YouControlSubtype("Swamp");
            activated(d, "{2}", true, vec![], vec![Effect::AddManaPerCount { color: Color::Black, count }]);
        }),
        "Cabal Stronghold" => s(&["{T}: Add {C}.", "{3}, {T}: Add {B} for each basic Swamp you control."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            let count = ManaCount::YouControlBasicSubtype("Swamp");
            activated(d, "{3}", true, vec![], vec![Effect::AddManaPerCount { color: Color::Black, count }]);
        }),
        "Priest of Titania" => s(&["{T}: Add {G} for each Elf on the battlefield."], |d, _| {
            let count = ManaCount::OnBattlefieldSubtype("Elf");
            activated(d, "", true, vec![], vec![Effect::AddManaPerCount { color: Color::Green, count }]);
        }),
        "Heronblade Elite" => s(
            &[
                "Whenever another Human you control enters, put a +1/+1 counter on this creature.",
                "{T}: Add X mana of any one color, where X is this creature's power.",
            ],
            |d, _| {
                on(d, When::AnotherYouControlEntersWithSubtype("Human"), vec![], vec![Effect::CountersSelf { n: 1 }]);
                // One ability per color, on the stack (as Nykthos).
                for c in Color::ALL {
                    activated(d, "", true, vec![], vec![Effect::AddManaSourcePower(c)]);
                }
            },
        ),
        "Into the Story" => s(
            &["This spell costs {3} less to cast if an opponent has seven or more cards in their graveyard.", "Draw four cards."],
            |d, _| {
                d.reduction = Some(Reduction::IfOpponentGraveyardAtLeast(7, 3));
                spell(d, vec![], vec![draw(4)]);
            },
        ),
        "Phyrexian Tower" => s(&["{T}: Add {C}.", "{T}, Sacrifice a creature: Add {B}{B}."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            // A mana ability activated at priority, like the Altars'.
            let n = activated(d, "", true, vec![], vec![Effect::AddMana { color: Color::Black, n: 2 }]);
            d.activated[n].sacrifice_other_creature = true; // a land: any creature
        }),
        "Sunbaked Canyon" => s(&["{T}, Pay 1 life: Add {R} or {W}.", "{1}, {T}, Sacrifice this land: Draw a card."], |d, _| {
            // A mana ability activated at priority, like the Altars'.
            let n = activated(d, "", true, vec![], vec![Effect::AddManaEither(Color::Red, Color::White)]);
            d.activated[n].life = 1;
            let n = activated(d, "{1}", true, vec![], vec![draw(1)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Wild Cantor" => s(&["Sacrifice this creature: Add one mana of any color."], |d, _| {
            // A mana ability activated at priority, like the Altars'.
            let n = activated(d, "", false, vec![], vec![Effect::AddManaAnyColor]);
            d.activated[n].sacrifice_self = true;
        }),
        "Kozilek, Butcher of Truth" => s(
            &[
                "When you cast this spell, draw four cards.",
                "Annihilator 4",
                "When Kozilek is put into a graveyard from anywhere, its owner shuffles their graveyard into their library.",
            ],
            |d, _| {
                on(d, When::CastThisSpell, vec![], vec![draw(4)]);
                // Annihilator 4: the defending player (game/mp_pd.rs).
                on(d, When::Attacks, vec![], vec![Effect::SacrificePermanents { who: Who::OpponentThatPlayer, n: 4 }]);
                on(d, When::PutIntoGraveyardFromAnywhere, vec![], vec![Effect::OwnerShufflesGraveyardIntoLibrary]);
            },
        ),
        "Noise Marine" => s(
            &[
                "Cascade",
                "Sonic Blaster — When this creature enters, it deals damage equal to the number of spells you've cast this turn to any target.",
            ],
            |d, _| {
                on(d, When::CastThisSpell, vec![], vec![Effect::Cascade]);
                on(d, When::Enters, vec![Filter::ANY], vec![Effect::DamagePerSpellsCastThisTurn(0)]);
            },
        ),
        "Baleful Mastery" => s(
            &[
                "You may pay {1}{B} rather than pay this spell's mana cost.",
                "If the {1}{B} cost was paid, an opponent draws a card.",
                "Exile target creature or planeswalker.",
            ],
            |d, _| {
                d.alt_cost = Some((ManaCost::parse("{1}{B}").expect("cost"), 0)); // 0 creatures: always
                spell(d, vec![CREATURE_OR_PLANESWALKER], vec![Effect::OpponentDrawsIfAltCost(1), Effect::Exile(0)]);
            },
        ),
        "Nature's Will" => s(
            &["Whenever one or more creatures you control deal combat damage to a player, tap all lands that player controls and untap all lands you control."],
            |d, _| {
                // "That player": the damaged player (more than two players: game/mp_pd.rs).
                let tap = Effect::LaneMpPd(bolt_core::MpPdEffect::TapThatPlayersLands);
                on(d, When::YourCreaturesDealCombatDamageToPlayer, vec![], vec![tap, Effect::UntapLandsYouControl]);
            },
        ),
        "Jeska's Will" => s(
            &[
                "Choose one. If you control a commander as you cast this spell, you may choose both instead.",
                "• Add {R} for each card in target opponent's hand.",
                "• Exile the top three cards of your library. You may play them this turn.",
            ],
            |d, _| {
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                let mana = Effect::AddManaPerHandSize { color: Color::Red, slot: 0 };
                let exile = Effect::ExileTopToPlayThisTurn(3);
                d.modes = vec![
                    Ability::new(vec![opp], vec![mana]),
                    Ability::new(vec![], vec![exile]),
                    Ability::new(vec![opp], vec![mana, exile]),
                ];
                d.last_mode_needs_commander = true;
            },
        ),
        "Karmic Guide" => s(
            &[
                "Flying, protection from black",
                "Echo {3}{W}{W}",
                "When this creature enters, return target creature card from your graveyard to the battlefield.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::FLYING);
                static_on(d, Scope::This, false, Keywords::NONE);
                d.statics.last_mut().expect("just added").protection = [false, false, true, false, false];
                let echo = ManaCost::parse("{3}{W}{W}").expect("cost");
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Echo(echo)]);
                on(d, When::Enters, vec![graveyard_cards(true, Controller::You)], vec![Effect::Reanimate(0)]);
            },
        ),
        // ---- d1 core, batch 3: static cost reductions ----
        "Jukai Naturalist" => s(&["Enchantment spells you cast cost {1} less to cast."], |d, _| {
            d.mana_ext.enchantment_spell_discount = 1;
        }),
        "Bontu's Monument" => s(
            &[
                "Black creature spells you cast cost {1} less to cast.",
                "Whenever you cast a creature spell, each opponent loses 1 life and you gain 1 life.",
            ],
            |d, _| {
                d.mana_ext.black_creature_spell_discount = 1;
                on(
                    d,
                    When::YouCastCreature,
                    vec![],
                    vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, Effect::GainLife { who: Who::You, n: 1 }],
                );
            },
        ),
        "Animar, Soul of Elements" => s(
            &[
                "Protection from white and from black",
                "Whenever you cast a creature spell, put a +1/+1 counter on Animar.",
                "Creature spells you cast cost {1} less to cast for each +1/+1 counter on Animar.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                d.statics.last_mut().expect("just added").protection = [true, false, true, false, false];
                on(d, When::YouCastCreature, vec![], vec![Effect::CountersSelf { n: 1 }]);
                d.mana_ext.creature_discount_per_counter = true;
            },
        ),
        // ---- d1 core, batch 3: {C} in costs ----
        "Rise of the Eldrazi" => s(
            &[
                "This spell can't be countered.",
                "Destroy target permanent. Target player draws four cards. Take an extra turn after this one.",
                "Exile Rise of the Eldrazi.",
            ],
            |d, _| {
                d.uncounterable = true;
                let permanent = Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, ..Filter::ANY };
                spell(
                    d,
                    vec![permanent, Filter::PLAYER],
                    vec![Effect::Destroy(0), Effect::Draw { who: Who::TargetPlayer(1), n: 4 }, Effect::ExtraTurn, Effect::ExileSourceSpell],
                );
            },
        ),
        // ---- d1 core, batch 3: fear, and lands that enter tapped unless ----
        "Shizo, Death's Storehouse" => s(
            &["{T}: Add {B}.", "{B}, {T}: Target legendary creature gains fear until end of turn."],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Black]));
                let legendary = Filter { legendary_only: true, ..Filter::CREATURE };
                activated(d, "{B}", true, vec![legendary], vec![Effect::Grant { slot: 0, keywords: Keywords::FEAR }]);
            },
        ),
        "Haunted Ridge" => s(
            &["This land enters tapped unless you control two or more other lands.", "{T}: Add {B} or {R}."],
            |d, _| {
                d.mana_ext.enters_tapped_unless_other_lands = 2;
                d.mana = Some(ManaSource::of(&[Color::Black, Color::Red]));
            },
        ),
        "Overgrown Farmland" => s(
            &["This land enters tapped unless you control two or more other lands.", "{T}: Add {G} or {W}."],
            |d, _| {
                d.mana_ext.enters_tapped_unless_other_lands = 2;
                d.mana = Some(ManaSource::of(&[Color::Green, Color::White]));
            },
        ),
        // ---- d1 core, batch 3: pay X life ----
        "Toxic Deluge" => s(
            &["As an additional cost to cast this spell, pay X life.", "All creatures get -X/-X until end of turn."],
            |d, _| {
                d.mana_ext.pay_x_life = true;
                spell(d, vec![], vec![Effect::AllCreaturesGetMinusX]);
            },
        ),
        // ---- d1 core, batch 3: mana Auras and extra mana ----
        "Fertile Ground" => s(
            &["Enchant land", "Whenever enchanted land is tapped for mana, its controller adds an additional one mana of any color."],
            |d, _| mana_aura(d),
        ),
        "Trace of Abundance" => s(
            &[
                "Enchant land",
                "Enchanted land has shroud.",
                "Whenever enchanted land is tapped for mana, its controller adds an additional one mana of any color.",
            ],
            |d, _| {
                mana_aura(d);
                attached(d, false, 0, 0, Keywords::SHROUD);
            },
        ),
        "Buried in the Garden" => s(
            &[
                "Enchant land",
                "When this Aura enters, exile target nonland permanent you don't control until this Aura leaves the battlefield.",
                "Whenever enchanted land is tapped for mana, its controller adds an additional one mana of any color.",
            ],
            |d, _| {
                mana_aura(d);
                // "you don't control": the one opponent's.
                on(d, When::Enters, vec![OPP_NONLAND], vec![Effect::ExileUntilSourceLeaves(0)]);
            },
        ),
        "Crypt Ghast" => s(
            &["Extort", "Whenever you tap a Swamp for mana, add an additional {B}."],
            |d, _| {
                extort(d);
                d.mana_ext.your_subtype_lands_add = Some(("Swamp", Color::Black));
            },
        ),
        "Chromatic Lantern" => s(
            &["Lands you control have \"{T}: Add one mana of any color.\"", "{T}: Add one mana of any color."],
            |d, _| {
                d.mana_ext.lands_tap_any_color = true;
                d.mana = Some(ManaSource::of(&Color::ALL));
            },
        ),
        "Grove of the Burnwillows" => s(
            &["{T}: Add {C}.", "{T}: Add {R} or {G}. Each opponent gains 1 life."],
            |d, _| {
                let mut m = ManaSource::of(&[Color::Red, Color::Green]);
                m.colorless = true;
                d.mana = Some(m);
                d.mana_ext.colored_gives_opponent_life = true;
            },
        ),
        // ---- d1 core, batch 3: evoke ----
        "Mulldrifter" => s(
            &["When this creature enters, draw two cards.", "Evoke {2}{U}"],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(2)]);
                evoke(d, "{2}{U}");
            },
        ),
        "Reveillark" => s(
            &[
                "When this creature leaves the battlefield, return up to two target creature cards with power 2 or less from your graveyard to the battlefield.",
                "Evoke {5}{W}",
            ],
            |d, _| {
                let f = Filter { creature_max_power: Some(2), ..graveyard_cards(true, Controller::You) };
                let ability = up_to(vec![f, f], vec![Effect::Reanimate(0), Effect::Reanimate(1)]);
                d.triggers.push(Trigger { when: When::LeavesBattlefield, ability });
                evoke(d, "{5}{W}");
            },
        ),
        // ---- d1 core, batch 3: convoke ----
        "Chord of Calling" => s(
            &[
                "Convoke",
                "Search your library for a creature card with mana value X or less, put it onto the battlefield, then shuffle.",
            ],
            |d, _| {
                d.mana_ext.convoke = true;
                let to = SearchTo::Battlefield { tapped: false };
                spell(d, vec![], vec![Effect::Search { what: SearchFor::CreatureMvAtMostX, to, n: 1, kicked_n: None }]);
            },
        ),
        // ---- d1 core, batch 3: alternative costs ----
        "Force of Will" => s(
            &[
                "You may pay 1 life and exile a blue card from your hand rather than pay this spell's mana cost.",
                "Counter target spell.",
            ],
            |d, _| {
                d.mana_ext.pitch_with_life = Some((1, 1));
                spell(d, vec![SPELL], vec![Effect::Counter(0)]);
            },
        ),
        // ---- d1 core, batch 3: Eldrazi Spawn, Spawn and Elf Druid tokens ----
        "Unfathomable Truths" => s(
            &[
                "Devoid",
                "Draw three cards and create a 0/1 colorless Eldrazi Spawn creature token with \"Sacrifice this token: Add {C}.\"",
            ],
            |d, t| {
                // Devoid: the card's colors are already none (CR 702.114a).
                d.colors = [false; 5];
                spell(d, vec![], vec![draw(3), Effect::CreateToken { who: Who::You, def: t.eldrazi_spawn, n: 1 }]);
            },
        ),
        "Magnus the Red" => s(
            &[
                "Unearthly Power — Instant and sorcery spells you cast cost {1} less to cast for each creature token you control.",
                "Blade of Magnus — Whenever Magnus the Red deals combat damage to a player, create a 3/3 red Spawn creature token.",
            ],
            |d, t| {
                d.mana_ext.instant_sorcery_discount_per_creature_token = true;
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::CreateToken { who: Who::You, def: t.spawn_3, n: 1 }]);
            },
        ),
        "Freyalise, Llanowar's Fury" => s(
            &[
                "+2: Create a 1/1 green Elf Druid creature token with \"{T}: Add {G}.\"",
                "−2: Destroy target artifact or enchantment.",
                "−6: Draw a card for each green creature you control.",
                "Freyalise, Llanowar's Fury can be your commander.",
            ],
            |d, t| {
                loyalty(d, 2, Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: t.elf_druid, n: 1 }]));
                loyalty(d, -2, Ability::new(vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]));
                loyalty(d, -6, Ability::new(vec![], vec![Effect::DrawPerCreatureYouControlOfColor(Color::Green)]));
                // "can be your commander": a deckbuilding permission; the engine takes any commander.
            },
        ),
        // ---- d1 core, batch 4: colored discounts and extra mana ----
        "Ruby Medallion" => s(&["Red spells you cast cost {1} less to cast."], |d, _| {
            d.red_spell_discount = 1;
        }),
        "Jet Medallion" => s(&["Black spells you cast cost {1} less to cast."], |d, _| {
            d.mana_ext.colored_spell_discount = Some(([false, false, true, false, false], 1));
        }),
        "Stormscape Familiar" => s(&["White spells and black spells you cast cost {1} less to cast."], |d, _| {
            d.mana_ext.colored_spell_discount = Some(([true, false, true, false, false], 1));
        }),
        "Zendikar Resurgent" => s(
            &[
                "Whenever you tap a land for mana, add one mana of any type that land produced.",
                "Whenever you cast a creature spell, draw a card.",
            ],
            |d, _| {
                d.lands_add_same = true;
                on(d, When::YouCastCreature, vec![], vec![draw(1)]);
            },
        ),
        "Dictate of Karametra" => s(
            &["Whenever a player taps a land for mana, that player adds one mana of any type that land produced."],
            |d, _| d.mana_ext.all_lands_add_same = true,
        ),
        "Leyline of Abundance" => s(
            &[
                "If this card is in your opening hand, you may begin the game with it on the battlefield.",
                "Whenever you tap a creature for mana, add an additional {G}.",
                "{6}{G}{G}: Put a +1/+1 counter on each creature you control.",
            ],
            |d, _| {
                d.leyline = true;
                d.mana_ext.your_creatures_add = Some(Color::Green);
                activated(d, "{6}{G}{G}", false, vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }]);
            },
        ),
        // ---- d1 core, batch 4: escape ----
        "Woe Strider" => s(
            &[
                "When this creature enters, create a 0/1 white Goat creature token.",
                "Sacrifice another creature: Scry 1.",
                "Escape—{3}{B}{B}, Exile four other cards from your graveyard.",
                "This creature escapes with two +1/+1 counters on it.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.goat, n: 1 }]);
                let n = activated(d, "", false, vec![], vec![Effect::Scry { n: 1 }]);
                d.activated[n].sacrifice_other_creature = true;
                d.mana_ext.escape = Some((ManaCost::parse("{3}{B}{B}").expect("cost"), 4, 2));
            },
        ),
        // ---- d1 core, batch 6: alternative costs of life, sacrifices and taps; ability cost
        // reduction; {Q}; shadow; first-creature-spell discount ----
        "Demon of Death's Gate" => s(
            &["You may pay 6 life and sacrifice three black creatures rather than pay this spell's mana cost."],
            |d, _| {
                d.mana_ext.alt_cost_ext = Some(bolt_core::card::AltCostExt {
                    life: 6,
                    sacrifice: 3,
                    sacrifice_color: Some(2),
                    ..Default::default()
                });
            },
        ),
        "Sephara, Sky's Blade" => s(
            &[
                "You may pay {W} and tap four untapped creatures you control with flying rather than pay this spell's mana cost.",
                "Other creatures you control with flying have indestructible.",
            ],
            |d, _| {
                d.mana_ext.alt_cost_ext = Some(bolt_core::card::AltCostExt {
                    mana: ManaCost::parse("{W}").expect("cost"),
                    tap: 4,
                    tap_keywords: Keywords::FLYING,
                    ..Default::default()
                });
                d.statics.push(Static {
                    subtype: None,
                    lose_abilities: false,
                    base_pt: None,
                    protection: [false; 5],
                    scale: None,
                    scope: Scope::OtherYourFliers,
                    your_turn_only: false,
                    condition: None,
                    power: 0,
                    toughness: 0,
                    keywords: Keywords::INDESTRUCTIBLE,
                    set_colors: None,
                    becomes_land: false,
                });
            },
        ),
        "Zirda, the Dawnwaker" => s(
            &[
                "Companion — Each permanent card in your starting deck has an activated ability.",
                "Abilities you activate that aren't mana abilities cost {2} less to activate. This effect can't reduce the mana in that cost to less than one mana.",
                "{1}, {T}: Target creature can't block this turn.",
            ],
            |d, _| {
                // Companion is a deckbuilding choice; the engine plays it from the deck.
                d.mana_ext.ability_discount = 2;
                activated(d, "{1}", true, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::CANT_BLOCK }]);
            },
        ),
        "Umbral Mantle" => s(
            &["Equipped creature has \"{3}, {Q}: This creature gets +2/+2 until end of turn.\"", "Equip {0}"],
            |d, _| {
                let n = activated(d, "{3}", false, vec![], vec![Effect::PumpAttached { power: 2, toughness: 2 }]);
                d.activated[n].granted_to_attached = true;
                d.activated[n].untap_attached = true;
                equip(d, "{0}");
            },
        ),
        "Survival of the Fittest" => s(
            &["{G}, Discard a creature card: Search your library for a creature card, reveal that card, put it into your hand, then shuffle."],
            |d, _| {
                let n = activated(d, "{G}", false, vec![], vec![search(SearchFor::CreatureMvAtLeast(0), SearchTo::Hand)]);
                d.activated[n].discard_creature_card = true;
            },
        ),
        "Selhoff Entomber" => s(&["{T}, Discard a creature card: Draw a card."], |d, _| {
            let n = activated(d, "", true, vec![], vec![draw(1)]);
            d.activated[n].discard_creature_card = true;
        }),
        "Tortured Existence" => s(
            &["{B}, Discard a creature card: Return target creature card from your graveyard to your hand."],
            |d, _| {
                let n = activated(d, "{B}", false, vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]);
                d.activated[n].discard_creature_card = true;
            },
        ),
        "Mind Over Matter" => s(&["Discard a card: You may tap or untap target artifact, creature, or land."], |d, _| {
            let f = Filter { artifacts: true, lands: true, ..CREATURE };
            d.activated.push(Activated {
                discard_any_card: true,
                ability: up_to(vec![f], vec![Effect::TapOrUntap(0)]),
                ..Activated::default()
            });
        }),
        "Looter il-Kor" => s(&["Whenever this creature deals damage to an opponent, draw a card, then discard a card."], |d, _| {
            on(d, When::DealsDamageToOpponent, vec![], vec![draw(1), discard(1)])
        }),
        "Shadow in the Warp" => s(
            &[
                "The first creature spell you cast each turn costs {2} less to cast.",
                "Whenever an opponent casts their first noncreature spell each turn, this enchantment deals 2 damage to that player.",
            ],
            |d, _| {
                d.mana_ext.first_creature_spell_discount = 2;
                on(d, When::OpponentCastsFirstNoncreature, vec![], vec![damage(2, Recipient::OpponentThatPlayer)]);
            },
        ),
        // ---- d1 core, batch 7: return-lands alternative costs, sacrifice-a-land, land costs on
        // abilities, partial pain ----
        "Gush" => s(
            &[
                "You may return two Islands you control to their owner's hand rather than pay this spell's mana cost.",
                "Draw two cards.",
            ],
            |d, _| {
                d.mana_ext.alt_cost_ext = Some(bolt_core::card::AltCostExt {
                    return_lands: 2,
                    return_subtype: Some("Island"),
                    ..Default::default()
                });
                spell(d, vec![], vec![draw(2)]);
            },
        ),
        "Thwart" => s(
            &[
                "You may return three Islands you control to their owner's hand rather than pay this spell's mana cost.",
                "Counter target spell.",
            ],
            |d, _| {
                d.mana_ext.alt_cost_ext = Some(bolt_core::card::AltCostExt {
                    return_lands: 3,
                    return_subtype: Some("Island"),
                    ..Default::default()
                });
                spell(d, vec![SPELL], vec![Effect::Counter(0)]);
            },
        ),
        "Harrow" => s(
            &[
                "As an additional cost to cast this spell, sacrifice a land.",
                "Search your library for up to two basic land cards, put them onto the battlefield, then shuffle.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeLand);
                let to = SearchTo::Battlefield { tapped: false };
                spell(d, vec![], vec![Effect::Search { what: SearchFor::BasicLand, to, n: 2, kicked_n: None }]);
            },
        ),
        "Trade Routes" => s(
            &["{1}: Return target land you control to its owner's hand.", "{1}, Discard a land card: Draw a card."],
            |d, _| {
                let land = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    lands: true,
                    controller: Controller::You,
                    ..Filter::ANY
                };
                activated(d, "{1}", false, vec![land], vec![Effect::Bounce(0)]);
                let n = activated(d, "{1}", false, vec![], vec![draw(1)]);
                d.activated[n].discard_land_card = true;
            },
        ),
        "Murmuring Bosk" => s(
            &[
                "As this land enters, you may reveal a Treefolk card from your hand. If you don't, this land enters tapped.",
                "{T}: Add {W} or {B}. This land deals 1 damage to you.",
            ],
            |d, _| {
                d.enters_tapped_unless_reveal = Some(["Treefolk", "Treefolk"]);
                // Its Forest type's {G}, and the painful {W} or {B}.
                d.mana = Some(ManaSource::of(&[Color::White, Color::Black, Color::Green]));
                d.mana_ext.pain_colors = [true, false, true, false, false];
            },
        ),
        "Natural Order" => s(
            &[
                "As an additional cost to cast this spell, sacrifice a green creature.",
                "Search your library for a green creature card, put it onto the battlefield, then shuffle.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeCreatureOfColor(4));
                let to = SearchTo::Battlefield { tapped: false };
                spell(d, vec![], vec![search(SearchFor::ColoredCreatureMvAtMost(4, u32::MAX), to)]);
            },
        ),
        "Sylvan Safekeeper" => s(&["Sacrifice a land: Target creature you control gains shroud until end of turn."], |d, _| {
            let n = activated(d, "", false, vec![YOUR_CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::SHROUD }]);
            d.activated[n].sacrifice_land = true;
        }),
        "Once Upon a Time" => s(
            &[
                "If this spell is the first spell you've cast this game, you may cast it without paying its mana cost.",
                "Look at the top five cards of your library. You may reveal a creature or land card from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                d.mana_ext.alt_cost_ext =
                    Some(bolt_core::card::AltCostExt { first_spell_this_game: true, ..Default::default() });
                let look = Effect::LookAtTop { n: 5, pick: Pick::CreatureOrLand, chosen_to: LookTo::Hand, rest_to: LookRest::BottomRandom };
                spell(d, vec![], vec![look]);
            },
        ),
        "Mana Confluence" => s(&["{T}, Pay 1 life: Add one mana of any color."], |d, _| {
            d.mana = Some(ManaSource::of(&Color::ALL));
            d.mana_ext.mana_life_cost = 1;
        }),
        "Urza's Mine" => s(
            &["{T}: Add {C}. If you control an Urza's Power-Plant and an Urza's Tower, add {C}{C} instead."],
            |d, _| urza_land(d, 2),
        ),
        "Urza's Power Plant" => s(
            &["{T}: Add {C}. If you control an Urza's Mine and an Urza's Tower, add {C}{C} instead."],
            |d, _| urza_land(d, 2),
        ),
        "Urza's Tower" => s(
            &["{T}: Add {C}. If you control an Urza's Mine and an Urza's Power-Plant, add {C}{C}{C} instead."],
            |d, _| urza_land(d, 3),
        ),
        // ---- d1 core, batch 8 ----
        "K'rrik, Son of Yawgmoth" => s(
            &[
                "For each {B} in a cost, you may pay 2 life rather than pay that mana.",
                "Whenever you cast a black spell, put a +1/+1 counter on K'rrik.",
            ],
            |d, _| {
                // The engine pays mana first and 2 life only for the {B} the mana can't pay.
                d.mana_ext.black_pips_for_life = true;
                on(d, When::YouCastColor(2), vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Meloku the Clouded Mirror" => s(
            &["{1}, Return a land you control to its owner's hand: Create a 1/1 blue Illusion creature token with flying."],
            |d, t| {
                let n = activated(d, "{1}", false, vec![], vec![Effect::CreateToken { who: Who::You, def: t.illusion_flying, n: 1 }]);
                d.activated[n].return_land = true;
            },
        ),
        "The Shire" => s(
            &[
                "The Shire enters tapped unless you control a legendary creature.",
                "{T}: Add {G}.",
                "{1}{G}, {T}, Tap an untapped creature you control: Create a Food token.",
            ],
            |d, t| {
                d.mana_ext.enters_tapped_unless_legendary_creature = true;
                d.mana = Some(ManaSource::of(&[Color::Green]));
                let n = activated(d, "{1}{G}", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
            },
        ),
        // ---- d1 core, batch 9: improvise, multikicker, forage, restricted and conditional mana ----
        "Universal Surveillance" => s(&["Improvise", "Draw X cards."], |d, _| {
            d.mana_ext.improvise = true;
            spell(d, vec![], vec![Effect::DrawX]);
        }),
        "Inspiring Statuary" => s(&["Nonartifact spells you cast have improvise."], |d, _| {
            d.mana_ext.nonartifact_spells_improvise = true;
        }),
        "Kappa Cannoneer" => s(
            &[
                "Improvise",
                "Ward {4}",
                "Whenever this creature or another artifact you control enters, put a +1/+1 counter on this creature. It can't be blocked this turn.",
            ],
            |d, _| {
                d.mana_ext.improvise = true;
                d.ward = ManaCost::parse("{4}");
                // It's an artifact itself, so "an artifact you control enters" covers it too.
                let unblockable = Effect::GrantSelf { keywords: Keywords::UNBLOCKABLE };
                on(d, When::ArtifactYouControlEnters, vec![], vec![Effect::CountersSelf { n: 1 }, unblockable]);
            },
        ),
        "Drift of Phantasms" => s(&["Transmute {1}{U}{U}"], |d, _| {
            // Transmute (CR 702.53): discard it from your hand, as a sorcery.
            let n = activated(d, "{1}{U}{U}", false, vec![], vec![search(SearchFor::ManaValue(3), SearchTo::Hand)]);
            d.activated[n].from_hand_discard = true;
            d.activated[n].sorcery = true;
        }),
        "Crystal Vein" => s(&["{T}: Add {C}.", "{T}, Sacrifice this land: Add {C}{C}."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            // Activated at priority, like Ashnod's Altar: the automatic payer only taps it for {C}.
            let n = activated(d, "", true, vec![], vec![Effect::AddColorless(2)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Eldrazi Temple" => s(
            &[
                "{T}: Add {C}.",
                "{T}: Add {C}{C}. Spend this mana only to cast colorless Eldrazi spells or activate abilities of colorless Eldrazi.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.mana_ext.colorless_eldrazi_amount = 2;
            },
        ),
        "Shrine of the Forsaken Gods" => s(
            &[
                "{T}: Add {C}.",
                "{T}: Add {C}{C}. Spend this mana only to cast colorless spells. Activate only if you control seven or more lands.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.mana_ext.colorless_spell_amount_with_lands = Some((2, 7));
            },
        ),
        "Nimbus Maze" => s(
            &[
                "{T}: Add {C}.",
                "{T}: Add {W}. Activate only if you control an Island.",
                "{T}: Add {U}. Activate only if you control a Plains.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.mana_ext.colors_if_you_control = [Some("Island"), Some("Plains"), None, None, None];
            },
        ),
        "Everflowing Chalice" => s(
            &[
                "Multikicker {2}",
                "This artifact enters with a charge counter on it for each time it was kicked.",
                "{T}: Add {C} for each charge counter on this artifact.",
            ],
            |d, _| {
                d.mana_ext.multikicker = ManaCost::parse("{2}");
                d.mana_ext.charge_per_kick = true;
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.mana_ext.mana_per_kind_counter = true;
            },
        ),
        "Hall of the Bandit Lord" => s(
            &[
                "Hall of the Bandit Lord enters tapped.",
                "{T}, Pay 3 life: Add {C}. If that mana is spent on a creature spell, it gains haste.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.mana_ext.mana_life_cost = 3;
                d.mana_ext.creature_spell_haste = true;
            },
        ),
        "Feed the Cycle" => s(
            &["As an additional cost to cast this spell, forage or pay {B}.", "Destroy target creature or planeswalker."],
            |d, _| {
                d.extra_cost = Some(ExtraCost::ForageOrPay(ManaCost::parse("{B}").expect("cost")));
                spell(d, vec![CREATURE_OR_PLANESWALKER], vec![Effect::Destroy(0)]);
            },
        ),
        "Blazemire Verge" => s(&["{T}: Add {B}.", "{T}: Add {R}. Activate only if you control a Swamp or a Mountain."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Black]));
            d.extra_color_if_you_control = Some((Color::Red, ["Swamp", "Mountain"]));
        }),
        "Bleachbone Verge" => s(&["{T}: Add {B}.", "{T}: Add {W}. Activate only if you control a Plains or a Swamp."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Black]));
            d.extra_color_if_you_control = Some((Color::White, ["Plains", "Swamp"]));
        }),
        "Floodfarm Verge" => s(&["{T}: Add {W}.", "{T}: Add {U}. Activate only if you control a Plains or an Island."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::White]));
            d.extra_color_if_you_control = Some((Color::Blue, ["Plains", "Island"]));
        }),
        "Gloomlake Verge" => s(&["{T}: Add {U}.", "{T}: Add {B}. Activate only if you control an Island or a Swamp."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Blue]));
            d.extra_color_if_you_control = Some((Color::Black, ["Island", "Swamp"]));
        }),
        "Wastewood Verge" => s(&["{T}: Add {G}.", "{T}: Add {B}. Activate only if you control a Swamp or a Forest."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Green]));
            d.extra_color_if_you_control = Some((Color::Black, ["Swamp", "Forest"]));
        }),
        "Tainted Peak" => s(&["{T}: Add {C}.", "{T}: Add {B} or {R}. Activate only if you control a Swamp."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::of(&[Color::Black, Color::Red]) });
            d.colored_mana_only_if_you_control = Some("Swamp");
        }),
        // ---- d1 core, batch 11: undying keyword, activation conditions ----
        "Minas Tirith" => s(
            &[
                "Minas Tirith enters tapped unless you control a legendary creature.",
                "{T}: Add {W}.",
                "{1}{W}, {T}: Draw a card. Activate only if you attacked with two or more creatures this turn.",
            ],
            |d, _| {
                d.mana_ext.enters_tapped_unless_legendary_creature = true;
                d.mana = Some(ManaSource::of(&[Color::White]));
                let n = activated(d, "{1}{W}", true, vec![], vec![draw(1)]);
                d.activated[n].min_attackers_this_turn = 2;
            },
        ),
        "Watcher of the Spheres" => s(
            &[
                "Creature spells with flying you cast cost {1} less to cast.",
                "Whenever another creature you control with flying enters, this creature gets +1/+1 until end of turn.",
            ],
            |d, _| {
                d.mana_ext.flying_creature_spell_discount = 1;
                let pump = Effect::PumpSelf { power: 1, toughness: 1 };
                on(d, When::AnotherCreatureWithFlyingYouControlEnters, vec![], vec![pump]);
            },
        ),
        "Desecrate Reality" => s(
            &[
                "For each opponent, exile up to one target permanent that player controls with an even mana value.",
                "Adamant — If at least three colorless mana was spent to cast this spell, return a permanent card with an odd mana value from your graveyard to the battlefield.",
            ],
            |d, _| {
                // Per opponent, up to one target (lane PD's per-player slots; one in a 1v1 game).
                let even = Filter {
                    players: false,
                    planeswalkers: false,
                    creatures: false,
                    any_permanent: true,
                    mana_value_even: true,
                    controller: Controller::Opponent,
                    ..Filter::ANY
                };
                let mut effects = per_slot(even, Effect::Exile);
                effects.extend([Effect::StopUnlessCondition, Effect::ReturnOddManaValuePermanentToBattlefield]);
                let mut a = up_to(per_player(even, bolt_core::LpPdSlot::EachUpTo), effects);
                a.condition = Some(Condition::ColorlessSpentAtLeast(3));
                d.spell = Some(a);
            },
        ),
        "Spire of Industry" => s(
            &["{T}: Add {C}.", "{T}, Pay 1 life: Add one mana of any color. Activate only if you control an artifact."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::of(&Color::ALL) });
                d.mana_ext.colored_life_cost = true;
                d.mana_ext.colored_only_with_artifact = true;
            },
        ),
        "Chandra's Incinerator" => s(
            &[
                "This spell costs {X} less to cast, where X is the total amount of noncombat damage dealt to your opponents this turn.",
                "Whenever a source you control deals noncombat damage to an opponent, this creature deals that much damage to target creature or planeswalker that player controls.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::NoncombatDamageToOpponentsThisTurn);
                // "That player": the damaged opponent (more than two players: game/mp_pd.rs).
                let theirs = Filter { players: false, mp_that_player: true, ..Filter::ANY }.controlled_by(Controller::Opponent);
                on(d, When::YourSourceDealsNoncombatDamageToOpponent, vec![theirs], vec![Effect::DamageAmountTo(0)]);
            },
        ),
        "Behold the Multiverse" => s(&["Scry 2, then draw two cards.", "Foretell {1}{U}"], |d, _| {
            spell(d, vec![], vec![Effect::Scry { n: 2 }, draw(2)]);
            foretell(d, "{1}{U}");
        }),
        "Eye of Ugin" => s(
            &[
                "Colorless Eldrazi spells you cast cost {2} less to cast.",
                "{7}, {T}: Search your library for a colorless creature card, reveal it, put it into your hand, then shuffle.",
            ],
            |d, _| {
                d.mana_ext.colorless_eldrazi_spell_discount = 2;
                activated(d, "{7}", true, vec![], vec![search(SearchFor::ColorlessCreature, SearchTo::Hand)]);
            },
        ),
        "War Room" => s(
            &[
                "{T}: Add {C}.",
                "{3}, {T}, Pay life equal to the number of colors in your commanders' color identity: Draw a card.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let n = activated(d, "{3}", true, vec![], vec![draw(1)]);
                d.activated[n].life_per_commander_color = true;
            },
        ),
        // ---- d1 core, batch 14: kick count with {X}, fabricate, Treasure and Talent mana, retrace,
        // creature-only mana, Darksteel Monolith ----
        "Pride of the Clouds" => s(
            &[
                "This creature gets +1/+1 for each other creature on the battlefield with flying.",
                "Forecast — {2}{W}{U}, Reveal this creature from your hand: Create a 1/1 white and blue Bird creature token with flying.",
            ],
            |d, t| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness, st.scale) = (1, 1, Some(Scale::PerOtherCreatureWithFlying));
                let bird = Effect::CreateToken { who: Who::You, def: t.bird_flying_wu, n: 1 };
                let n = activated(d, "{2}{W}{U}", false, vec![], vec![bird]);
                d.activated[n].forecast = true;
                d.activated[n].once_each_turn = true;
            },
        ),
        "Marionette Apprentice" => s(
            &[
                "Fabricate 1",
                "Whenever another creature or artifact you control is put into a graveyard from the battlefield, each opponent loses 1 life.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::Fabricate { n: 1, servo: t.servo }]);
                let drain = Effect::LoseLife { who: Who::EachOpponent, n: 1 };
                on(d, When::AnotherCreatureOrArtifactYouControlToGraveyardFromBattlefield, vec![], vec![drain]);
            },
        ),
        "Marionette Master" => s(
            &[
                "Fabricate 3",
                "Whenever an artifact you control is put into a graveyard from the battlefield, target opponent loses life equal to this creature's power.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::Fabricate { n: 3, servo: t.servo }]);
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                on(
                    d,
                    When::ArtifactYouControlToGraveyardFromBattlefield,
                    vec![opp],
                    vec![Effect::LoseLifeSourcePower(Who::TargetPlayer(0))],
                );
            },
        ),
        "Food Chain" => s(
            &["Exile a creature you control: Add X mana of any one color, where X is 1 plus the exiled creature's mana value. Spend this mana only to cast creature spells."],
            |d, _| {
                // Activated at priority, like Ashnod's Altar.
                let n = activated(d, "", false, vec![], vec![Effect::AddCreatureSpellManaExtraMvPlusOne]);
                d.activated[n].exile_creature_you_control = true;
                d.activated[n].victim_in_extra = true;
            },
        ),
        "Waves of Aggression" => s(
            &[
                "Untap all creatures that attacked this turn. After this main phase, there is an additional combat phase followed by an additional main phase.",
                "Retrace",
            ],
            |d, _| {
                spell(d, vec![], vec![Effect::UntapCreaturesAttackedThisTurn, Effect::AdditionalCombatAndMain]);
                d.mana_ext.retrace = true;
            },
        ),
        "Darksteel Monolith" => s(
            &["Once each turn, you may pay {0} rather than pay the mana cost for a colorless spell you cast from your hand."],
            |d, _| d.mana_ext.colorless_free_once_each_turn = true,
        ),
        // ---- The Gitrog, Ravenous Ride (RuricMo) ----
        "Witch's Cottage" => s(
            &[
                "This land enters tapped unless you control three or more other Swamps.",
                "When this land enters untapped, you may put target creature card from your graveyard on top of your library.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Black]));
                d.mana_ext.enters_tapped_unless_other_subtype = Some(("Swamp", 3));
                may(d, When::EntersUntapped, vec![graveyard_cards(true, Controller::You)], vec![Effect::ToLibrary(0, true)]);
            },
        ),
        "Jarad, Golgari Lich Lord" => s(
            &[
                "Jarad gets +1/+1 for each creature card in your graveyard.",
                "{1}{B}{G}, Sacrifice another creature: Each opponent loses life equal to the sacrificed creature's power.",
                "Sacrifice a Swamp and a Forest: Return this card from your graveyard to your hand.",
            ],
            |d, _| {
                d.pt_per_graveyard_creature = true;
                let n = activated(d, "{1}{B}{G}", false, vec![], vec![Effect::LoseLifeAmount(Who::EachOpponent)]);
                d.activated[n].sacrifice_other_creature = true;
                d.activated[n].amount_from_victim_power = true;
                let n = activated(d, "", false, vec![], vec![Effect::ReturnSelfToHand]);
                d.activated[n].from_graveyard = true;
                d.activated[n].sacrifice_two_subtypes = Some(["Swamp", "Forest"]);
            },
        ),
        "Sunbird's Invocation" => s(
            &["Whenever you cast a spell from your hand, reveal the top X cards of your library, where X is that spell's mana value. You may cast a spell with mana value X or less from among cards revealed this way without paying its mana cost. Put the rest on the bottom of your library in a random order."],
            |d, _| on(d, When::YouCastSpellFromHand, vec![], vec![Effect::RevealTopMvMayCastOneFree]),
        ),
        "The Gitrog, Ravenous Ride" => s(
            &[
                "Whenever The Gitrog deals combat damage to a player, you may sacrifice a creature that saddled it this turn. If you do, draw X cards, then put up to X land cards from your hand onto the battlefield tapped, where X is the sacrificed creature's power.",
                "Saddle 1",
            ],
            |d, _| {
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::SacrificeSaddlerDrawXLandsX]);
                let n = activated(d, "", false, vec![], vec![Effect::BecomeSaddled]);
                d.activated[n].saddle = 1;
                d.activated[n].sorcery = true;
                d.activated[n].victim_in_extra = true;
            },
        ),
        // ---- Karador, Ghost Chieftain ----
        "Karador, Ghost Chieftain" => s(
            &[
                "This spell costs {1} less to cast for each creature card in your graveyard.",
                "Once during each of your turns, you may cast a creature spell from your graveyard.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::PerCreatureCardInYourGraveyard);
                d.mana_ext.creature_from_graveyard_once_each_turn = true;
            },
        ),
        // ---- Animar, Soul of Elements ----
        "Walking Ballista" => s(
            &[
                "This creature enters with X +1/+1 counters on it.",
                "{4}: Put a +1/+1 counter on this creature.",
                "Remove a +1/+1 counter from this creature: It deals 1 damage to any target.",
            ],
            |d, _| {
                d.enters_with_x_counters = true;
                activated(d, "{4}", false, vec![], vec![Effect::CountersSelf { n: 1 }]);
                let n = activated(d, "", false, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
                d.activated[n].remove_plus_counters = 1;
            },
        ),
        "Somberwald Sage" => s(
            &["{T}: Add three mana of any one color. Spend this mana only to cast creature spells."],
            |d, _| {
                // One ability per color (as Kami of Whispered Hopes), all three of that color.
                for c in Color::ALL {
                    activated(d, "", true, vec![], vec![Effect::AddCreatureSpellMana(3, c)]);
                }
            },
        ),
        "Vizier of the Menagerie" => s(
            &[
                "You may look at the top card of your library any time.",
                "You may cast creature spells from the top of your library.",
                "You can spend mana of any type to cast creature spells.",
            ],
            |d, _| {
                // Looking at the top card any time is information only.
                d.top_spells_creatures = true;
                d.mana_ext.creature_spells_any_type_mana = true;
            },
        ),
        // ---- Lonis, Genetics Expert ----
        "Argent Sphinx" => s(
            &["Metalcraft — {U}: Exile this creature. Return it to the battlefield under your control at the beginning of the next end step. Activate only if you control three or more artifacts."],
            |d, _| {
                let n = activated(d, "{U}", false, vec![], vec![Effect::FlickerSelf]);
                d.activated[n].min_artifacts = 3;
            },
        ),
        // ---- Oloro, Ageless Ascetic ----
        "Mystic Gate" => s(&["{T}: Add {C}.", "{W/U}, {T}: Add {W}{W}, {W}{U}, or {U}{U}."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            let wu = [Color::White, Color::Blue];
            d.paid_mana = Some((ManaCost::parse("{W/U}").expect("a mana cost"), [ManaSource::of(&wu), ManaSource::of(&wu)]));
        }),
        "Karlov of the Ghost Council" => s(
            &[
                "Whenever you gain life, put two +1/+1 counters on Karlov.",
                "{W}{B}, Remove six +1/+1 counters from Karlov: Exile target creature.",
            ],
            |d, _| {
                on(d, When::YouGainLife, vec![], vec![Effect::CountersSelf { n: 2 }]);
                let n = activated(d, "{W}{B}", false, vec![CREATURE], vec![Effect::Exile(0)]);
                d.activated[n].remove_plus_counters = 6;
            },
        ),
        // ---- Korvold, Fae-Cursed King ----
        "Miren, the Moaning Well" => s(
            &["{T}: Add {C}.", "{3}, {T}, Sacrifice a creature: You gain life equal to the sacrificed creature's toughness."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let n = activated(d, "{3}", true, vec![], vec![Effect::GainLifeAmount]);
                d.activated[n].sacrifice_other_creature = true;
                d.activated[n].amount_from_victim_toughness = true;
            },
        ),
        // ---- Raggadragga, Goreguts Boss ----
        "Topiary Lecturer" => s(
            &["Increment", "{T}: Add an amount of {G} equal to this creature's power."],
            |d, _| {
                on(d, When::YouCast, vec![], vec![Effect::IncrementSelf]);
                activated(d, "", true, vec![], vec![Effect::AddManaSourcePower(Color::Green)]);
            },
        ),
        // ---- Najeela, the Blade-Blossom ----
        "Champion of Lambholt" => s(
            &[
                "Creatures with power less than this creature's power can't block creatures you control.",
                "Whenever another creature you control enters, put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                d.mana_ext.smaller_cant_block_yours = true;
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        // ---- Oloro, Ageless Ascetic ----
        "Will, Scion of Peace" => s(
            &["{T}: Spells you cast this turn that are white and/or blue cost {X} less to cast, where X is the amount of life you gained this turn. Activate only as a sorcery."],
            |d, _| {
                let n = activated(d, "", true, vec![], vec![Effect::WhiteBlueSpellsCostLessLifeGainedThisTurn]);
                d.activated[n].sorcery = true;
            },
        ),
        // ---- Ral, Monsoon Mage ----
        "High Tide" => s(
            &["Until end of turn, whenever a player taps an Island for mana, that player adds an additional {U}."],
            |d, _| spell(d, vec![], vec![Effect::IslandsAddExtraBlueThisTurn]),
        ),
        // ---- Ghyrson Starn, Kelermorph ----
        "Pyromatics" => s(&["Replicate {1}{R}", "Pyromatics deals 1 damage to any target."], |d, _| {
            d.mana_ext.multikicker = ManaCost::parse("{1}{R}");
            on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpellPerReplicate]);
            spell(d, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
        }),
        // ---- Atla Palani, Nest Tender ----
        "Rith's Grove" => s(
            &[
                "When this land enters, sacrifice it unless you return a non-Lair land you control to its owner's hand.",
                "{T}: Add {R}, {G}, or {W}.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::ReturnNonSubtypeLandOrSacrificeSelf("Lair")]);
                d.mana = Some(ManaSource::of(&[Color::Red, Color::Green, Color::White]));
            },
        ),
        // ---- Raffine, Scheming Seer ----
        "Momo, Friendly Flier" => s(
            &[
                "The first non-Lemur creature spell with flying you cast during each of your turns costs {1} less to cast.",
                "Whenever another creature you control with flying enters, Momo gets +1/+1 until end of turn.",
            ],
            |d, _| {
                d.mana_ext.first_flier_discount_your_turn = 1;
                on(d, When::AnotherCreatureWithFlyingYouControlEnters, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
            },
        ),
        // ---- idea decks ----
        "Path of Ancestry" => s(
            &[
                "This land enters tapped.",
                "{T}: Add one mana of any color in your commander's color identity. When that mana is spent to cast a creature spell that shares a creature type with your commander, scry 1.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana_commander_identity = true;
                d.mana_ext.scry_if_commander_type_creature = true;
                on(d, When::ManaSpentOnCommanderTypeCreature, vec![], vec![Effect::Scry { n: 1 }]);
            },
        ),
        "Rain of Riches" => s(
            &[
                "When this enchantment enters, create two Treasure tokens.",
                "The first spell you cast each turn that mana from a Treasure was spent to cast has cascade.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 2 }]);
                on(d, When::YouCast, vec![], vec![Effect::StopUnlessFirstTreasureSpellThisTurn, Effect::Cascade]);
            },
        ),
        // ---- Najeela, the Blade-Blossom ----
        "Make Disappear" => s(
            &["Casualty 1", "Counter target spell unless its controller pays {2}."],
            |d, _| {
                d.extra_cost = Some(ExtraCost::Casualty(1));
                on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpellIfCasualty]);
                spell(d, vec![SPELL], vec![Effect::CounterUnlessPays(0, 2, 2)]);
            },
        ),
        // ---- idea decks: Hearthhull, Kenrith ----
        "Vernal Fen" => s(&["This land enters tapped unless you control two or more basic lands."], |d, _| {
            d.enters_tapped_unless_basics = 2;
            d.mana = Some(ManaSource::of(&[Color::Black, Color::Green]));
        }),
        "Tropical Island" => s(&[], |d, _| d.mana = Some(ManaSource::of(&[Color::Green, Color::Blue]))),
        "Underground Sea" => s(&[], |d, _| d.mana = Some(ManaSource::of(&[Color::Blue, Color::Black]))),
        "Volcanic Island" => s(&[], |d, _| d.mana = Some(ManaSource::of(&[Color::Blue, Color::Red]))),
        "Noble Hierarch" => s(&["Exalted", "{T}: Add {G}, {W}, or {U}."], |d, _| {
            exalted(d);
            d.mana = Some(ManaSource::of(&[Color::Green, Color::White, Color::Blue]));
        }),
        "Dark Ritual" => s(&["Add {B}{B}{B}."], |d, _| {
            spell(d, vec![], vec![Effect::AddMana { color: Color::Black, n: 3 }]);
        }),
        // ---- idea decks: Sephiroth ----
        "Culling the Weak" => s(&["As an additional cost to cast this spell, sacrifice a creature.", "Add {B}{B}{B}{B}."], |d, _| {
            d.extra_cost = Some(ExtraCost::SacrificeCreature);
            spell(d, vec![], vec![Effect::AddMana { color: Color::Black, n: 4 }]);
        }),
        "Blood Pet" => s(&["Sacrifice this creature: Add {B}."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Black]));
            d.sac_for_mana = true;
            d.mana_ext.sac_mana_no_tap = true;
        }),
        // ---- idea decks: Niv-Mizzet ----
        "Unexpected Assistance" => s(&["Convoke", "Draw three cards, then discard a card."], |d, _| {
            d.mana_ext.convoke = true;
            spell(d, vec![], vec![draw(3), discard(1)]);
        }),
        // ---- Ral, Monsoon Mage ----
        "Emry, Lurker of the Loch" => s(
            &[
                "Affinity for artifacts",
                "When Emry enters, mill four cards.",
                "{T}: Choose target artifact card in your graveyard. You may cast that card this turn.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::PerArtifactYouControl);
                on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 4 }]);
                let card = Filter { artifact_cards: true, ..graveyard_cards(false, Controller::You) };
                activated(d, "", true, vec![card], vec![Effect::PlayableThisTurn(0)]);
            },
        ),
        // ---- Atraxa, Praetors' Voice ----
        "Nissa, Ascended Animist" => s(
            &[
                "Compleated",
                "+1: Create an X/X green Phyrexian Horror creature token, where X is Nissa's loyalty.",
                "\u{2212}1: Destroy target artifact or enchantment.",
                "\u{2212}7: Until end of turn, creatures you control get +1/+1 for each Forest you control and gain trample.",
            ],
            |d, t| {
                d.mana_ext.compleated = true;
                loyalty(d, 1, Ability::new(vec![], vec![Effect::CreateTokenXxSourceLoyalty { def: t.phyrexian_horror_x }]));
                loyalty(d, -1, Ability::new(vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]));
                let pump = Effect::PumpYourCreaturesPerSubtype { sub: "Forest", keywords: Keywords::TRAMPLE };
                loyalty(d, -7, Ability::new(vec![], vec![pump]));
            },
        ),
        "Wash Away" => s(
            &["Cleave {1}{U}{U}", "Counter target spell [that wasn't cast from its owner's hand]."],
            |d, _| {
                // Uncleaved, a spell cast from its owner's hand isn't a legal target.
                d.mana_ext.cleave = ManaCost::parse("{1}{U}{U}");
                let target = Filter { spell_not_from_hand_unless_alt: true, ..SPELL };
                spell(d, vec![target], vec![Effect::Counter(0)]);
            },
        ),
        // ---- idea decks: Tifa; Atla Palani ----
        "Brokers Hideout" => s(
            &["When this land enters, sacrifice it. When you do, search your library for a basic Forest, Plains, or Island card, put it onto the battlefield tapped, then shuffle and you gain 1 life."],
            |d, _| {
                let what = SearchFor::LandTypes { types: land_types(&["Forest", "Plains", "Island"]), basic: true };
                let effects = vec![
                    Effect::SacrificeSource,
                    search(what, SearchTo::Battlefield { tapped: true }),
                    Effect::GainLife { who: Who::You, n: 1 },
                ];
                on(d, When::Enters, vec![], effects);
            },
        ),
        "Riveteers Overlook" => s(
            &["When this land enters, sacrifice it. When you do, search your library for a basic Swamp, Mountain, or Forest card, put it onto the battlefield tapped, then shuffle and you gain 1 life."],
            |d, _| {
                let what = SearchFor::LandTypes { types: land_types(&["Swamp", "Mountain", "Forest"]), basic: true };
                let effects = vec![
                    Effect::SacrificeSource,
                    search(what, SearchTo::Battlefield { tapped: true }),
                    Effect::GainLife { who: Who::You, n: 1 },
                ];
                on(d, When::Enters, vec![], effects);
            },
        ),
        "Cabaretti Courtyard" => s(
            &["When this land enters, sacrifice it. When you do, search your library for a basic Mountain, Forest, or Plains card, put it onto the battlefield tapped, then shuffle and you gain 1 life."],
            |d, _| {
                let what = SearchFor::LandTypes { types: land_types(&["Mountain", "Forest", "Plains"]), basic: true };
                let effects = vec![
                    Effect::SacrificeSource,
                    search(what, SearchTo::Battlefield { tapped: true }),
                    Effect::GainLife { who: Who::You, n: 1 },
                ];
                on(d, When::Enters, vec![], effects);
            },
        ),
        // ---- Ghyrson Starn, Kelermorph ----
        "Sorcerer Class" => s(
            &[
                "When this Class enters, draw two cards, then discard two cards.",
                "{U}{R}: Level 2",
                "Creatures you control have \"{T}: Add {U} or {R}. Spend this mana only to cast an instant or sorcery spell or to gain a Class level.\"",
                "{3}{U}{R}: Level 3",
                "Whenever you cast an instant or sorcery spell, that spell deals damage to each opponent equal to the number of instant and sorcery spells you've cast this turn.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(2), discard(2)]);
                let n = activated(d, "{U}{R}", false, vec![], vec![Effect::ClassLevelUp(2)]);
                d.activated[n].sorcery = true;
                d.activated[n].level_up_to = 2;
                d.mana_ext.creatures_tap_for_instant_sorcery = Some((2, [false, true, false, true, false]));
                let n = activated(d, "{3}{U}{R}", false, vec![], vec![Effect::ClassLevelUp(3)]);
                d.activated[n].sorcery = true;
                d.activated[n].level_up_to = 3;
                let mut burn = Ability::new(vec![], vec![Effect::ExtraDamagesEachOpponentInstantsSorceriesThisTurn]);
                burn.condition = Some(Condition::ClassLevelAtLeast(3));
                d.triggers.push(Trigger { when: When::YouCastInstantOrSorceryCounted, ability: burn });
            },
        ),
        // ---- idea decks: Neriv, Hearthhull, Niv-Mizzet ----
        "Bogslither's Embrace" => s(
            &["As an additional cost to cast this spell, blight 1 or pay {3}.", "Exile target creature."],
            |d, _| {
                d.extra_cost = Some(ExtraCost::BlightOrPay(1, ManaCost::parse("{3}").expect("cost")));
                spell(d, vec![CREATURE], vec![Effect::Exile(0)]);
            },
        ),
        "Wild Unraveling" => s(
            &["As an additional cost to cast this spell, blight 2 or pay {1}.", "Counter target spell."],
            |d, _| {
                d.extra_cost = Some(ExtraCost::BlightOrPay(2, ManaCost::parse("{1}").expect("cost")));
                spell(d, vec![SPELL], vec![Effect::Counter(0)]);
            },
        ),
        "Firdoch Core" => s(
            &["Changeling", "{T}: Add one mana of any color.", "{4}: This artifact becomes a 4/4 artifact creature until end of turn."],
            |d, _| {
                d.changeling = true;
                d.mana = Some(ManaSource::of(&Color::ALL));
                let animate = Effect::BecomeCreatureUntilEot { power: 4, toughness: 4, subtype: "", keywords: Keywords::NONE };
                activated(d, "{4}", false, vec![], vec![animate]);
            },
        ),
        "Lavaleaper" => s(
            &["All creatures have haste.", "Whenever a player taps a basic land for mana, that player adds one mana of any type that land produced."],
            |d, _| {
                static_on(d, Scope::CreaturesWithFlying, false, Keywords::HASTE);
                static_on(d, Scope::CreaturesWithoutFlying, false, Keywords::HASTE);
                d.mana_ext.basic_lands_add_extra = true;
            },
        ),
        "Iridescent Vinelasher" => s(
            &["Offspring {2}", "Landfall — Whenever a land you control enters, this creature deals 1 damage to target opponent."],
            |d, _| {
                d.offspring = ManaCost::parse("{2}");
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent); // "target opponent"
                on(d, When::LandYouControlEnters, vec![opp], vec![damage(1, Recipient::Target(0))]);
            },
        ),
        "Orcish Lumberjack" => s(
            &["{T}, Sacrifice a Forest: Add three mana in any combination of {R} and/or {G}."],
            |d, _| {
                // One ability per combination: {R}{R}{R}, {R}{R}{G}, {R}{G}{G}, {G}{G}{G}.
                for reds in (0..=3u8).rev() {
                    let mut effects = Vec::new();
                    if reds > 0 {
                        effects.push(Effect::AddMana { color: Color::Red, n: reds });
                    }
                    if reds < 3 {
                        effects.push(Effect::AddMana { color: Color::Green, n: 3 - reds });
                    }
                    let n = activated(d, "", true, vec![], effects);
                    d.activated[n].sacrifice_subtype = Some("Forest");
                }
            },
        ),
        "Disruptor of Currents" => s(
            &["Convoke", "When this creature enters, return up to one other target nonland permanent to its owner's hand."],
            |d, _| {
                d.mana_ext.convoke = true;
                let other = Filter { controller: Controller::Any, other: true, ..OPP_NONLAND };
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![other], vec![Effect::Bounce(0)]) });
            },
        ),
        // ---- idea decks: Tifa ----
        "Roaring Earth" => s(
            &[
                "Landfall — Whenever a land you control enters, put a +1/+1 counter on target creature or Vehicle you control.",
                "Channel — {X}{G}{G}, Discard this card: Put X +1/+1 counters on target land you control. It becomes a 0/0 green Spirit creature with haste. It's still a land.",
            ],
            |d, _| {
                // Simplification: a Vehicle isn't a target unless it's a creature; the Spirit keeps
                // the land's colors.
                on(d, When::LandYouControlEnters, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, controller: Controller::You, ..Filter::ANY };
                let n = activated(d, "{X}{G}{G}", false, vec![land], vec![Effect::AwakenX { slot: 0, subtype: "Spirit" }]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        // ---- idea decks: Sephiroth, Tifa ----
        "Cabal Ritual" => s(
            &["Add {B}{B}{B}.", "Threshold — Add {B}{B}{B}{B}{B} instead if there are seven or more cards in your graveyard."],
            |d, _| {
                let three = Effect::AddMana { color: Color::Black, n: 3 };
                let two = Effect::AddMana { color: Color::Black, n: 2 };
                let mut a = Ability::new(vec![], vec![three, Effect::StopUnlessCondition, two]);
                a.condition = Some(Condition::Threshold);
                d.spell = Some(a);
            },
        ),
        "Volrath's Stronghold" => s(
            &["{T}: Add {C}.", "{1}{B}, {T}: Put target creature card from your graveyard on top of your library."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                activated(d, "{1}{B}", true, vec![graveyard_cards(true, Controller::You)], vec![Effect::ToLibrary(0, true)]);
            },
        ),
        "Crop Rotation" => s(
            &["As an additional cost to cast this spell, sacrifice a land.", "Search your library for a land card, put that card onto the battlefield, then shuffle."],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeLand);
                spell(d, vec![], vec![search(SearchFor::Land, SearchTo::Battlefield { tapped: false })]);
            },
        ),
        // ---- idea decks: Sephiroth ----
        "Snuff Out" => s(
            &[
                "If you control a Swamp, you may pay 4 life rather than pay this spell's mana cost.",
                "Destroy target nonblack creature. It can't be regenerated.",
            ],
            |d, _| {
                d.mana_ext.alt_cost_ext = Some(bolt_core::card::AltCostExt {
                    life: 4,
                    if_you_control: Some("Swamp"),
                    ..Default::default()
                });
                spell(d, vec![Filter { not_color: Some(2), ..CREATURE }], vec![Effect::DestroyNoRegen(0)]);
            },
        ),
        "Spymaster's Vault" => s(
            &[
                "This land enters tapped unless you control a Swamp.",
                "{T}: Add {B}.",
                "{B}, {T}: Target creature you control connives X, where X is the number of creatures that died this turn.",
            ],
            |d, _| {
                d.enters_tapped_unless = Some(["Swamp", "Swamp"]);
                d.mana = Some(ManaSource::of(&[Color::Black]));
                activated(d, "{B}", true, vec![YOUR_CREATURE], vec![Effect::ConniveDiedThisTurn(0)]);
            },
        ),
        "The Black Gate" => s(
            &[
                "As The Black Gate enters, you may pay 3 life. If you don't, it enters tapped.",
                "{T}: Add {B}.",
                "{1}{B}, {T}: Choose a player with the most life or tied for most life. Target creature can't be blocked by creatures that player controls this turn.",
            ],
            |d, _| {
                // One opponent: see `Effect::GrantUnblockableIfBlockersMostLife`.
                d.shock_land = true;
                d.zones.shock_life = 3;
                d.mana = Some(ManaSource::of(&[Color::Black]));
                activated(d, "{1}{B}", true, vec![CREATURE], vec![Effect::GrantUnblockableIfBlockersMostLife(0)]);
            },
        ),
        // ---- idea decks: Tifa ----
        "Escape Tunnel" => s(
            &[
                "{T}, Sacrifice this land: Search your library for a basic land card, put it onto the battlefield tapped, then shuffle.",
                "{T}, Sacrifice this land: Target creature with power 2 or less can't be blocked this turn.",
            ],
            |d, _| {
                let n = activated(d, "", true, vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true })]);
                d.activated[n].sacrifice_self = true;
                let small = Filter { creature_max_power: Some(2), ..CREATURE };
                let n = activated(d, "", true, vec![small], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Invigorate" => s(
            &[
                "If you control a Forest, rather than pay this spell's mana cost, you may have an opponent gain 3 life.",
                "Target creature gets +4/+4 until end of turn.",
            ],
            |d, _| {
                d.mana_ext.alt_cost_ext = Some(bolt_core::card::AltCostExt {
                    opponent_gains: 3,
                    if_you_control: Some("Forest"),
                    ..Default::default()
                });
                spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: 4, toughness: 4 }]);
            },
        ),
        "Tifa's Limit Break" => s(
            &[
                "Tiered",
                "• Somersault — {0} — Target creature gets +2/+2 until end of turn.",
                "• Meteor Strikes — {2} — Double target creature's power and toughness until end of turn.",
                "• Final Heaven — {6}{G} — Triple target creature's power and toughness until end of turn.",
            ],
            |d, _| {
                // Tiered: exactly one mode, each with its additional cost.
                d.modes = vec![
                    Ability::new(vec![CREATURE], vec![Effect::Pump { slot: 0, power: 2, toughness: 2 }]),
                    Ability::new(vec![CREATURE], vec![Effect::DoublePowerToughness(0)]),
                    Ability::new(vec![CREATURE], vec![Effect::TriplePowerToughness(0)]),
                ];
                d.mode_costs = ["{0}", "{2}", "{6}{G}"].map(|c| ManaCost::parse(c).expect("cost")).to_vec();
            },
        ),
        // ---- idea decks: Zurgo ----
        "Pyrrhic Strike" => s(
            &[
                "As an additional cost to cast this spell, you may blight 2.",
                "Choose one. If this spell's additional cost was paid, choose both instead.",
                "• Destroy target artifact or enchantment.",
                "• Destroy target creature with mana value 3 or greater.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::BlightOrPay(2, ManaCost::default()));
                d.mana_ext.blight_chooses_last_mode = true;
                let big = Filter { min_mana_value: Some(3), ..CREATURE };
                d.modes = vec![
                    Ability::new(vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]),
                    Ability::new(vec![big], vec![Effect::Destroy(0)]),
                    Ability::new(vec![ARTIFACT_OR_ENCHANTMENT, big], vec![Effect::Destroy(0), Effect::Destroy(1)]),
                ];
            },
        ),
        // ---- idea decks: Kenrith ----
        "Chrome Mox" => s(
            &[
                "Imprint — When this artifact enters, you may exile a nonartifact, nonland card from your hand.",
                "{T}: Add one mana of any of the exiled card's colors.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::ImprintNonartifactNonlandFromHand]);
                d.mana = Some(ManaSource::of(&Color::ALL));
                d.mana_ext.mana_imprinted_colors = true;
            },
        ),
        "Mox Diamond" => s(
            &[
                "If this artifact would enter, you may discard a land card instead. If you do, put this artifact onto the battlefield. If you don't, put it into its owner's graveyard.",
                "{T}: Add one mana of any color.",
            ],
            |d, _| {
                // Asked as the spell resolves, before it would enter (CR 614.1c). Simplification: put
                // onto the battlefield by an effect instead of cast, it isn't asked.
                d.mana_ext.enters_discard_land_or_graveyard = true;
                d.mana = Some(ManaSource::of(&Color::ALL));
            },
        ),
        "Elvish Spirit Guide" => s(&["Exile this card from your hand: Add {G}."], |d, _| {
            // On the stack, like Phyrexian Altar.
            let n = activated(d, "", false, vec![], vec![Effect::AddMana { color: Color::Green, n: 1 }]);
            d.activated[n].from_hand_exile = true;
        }),
        "Lion's Eye Diamond" => s(
            &["Discard your hand, Sacrifice this artifact: Add three mana of any one color. Activate only as an instant."],
            |d, _| {
                // A mana ability (CR 605.1a): no stack, the color asked as it resolves.
                let n = activated(d, "", false, vec![], vec![Effect::AddManaOneColor(3)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].discard_hand = true;
            },
        ),
        // ---- idea decks: Sephiroth ----
        "Westvale Abbey // Ormendahl, Profane Prince" => s(
            &[
                "{T}: Add {C}.",
                "{5}, {T}, Pay 1 life: Create a 1/1 white and black Human Cleric creature token.",
                "{5}, {T}, Sacrifice five creatures: Transform this land, then untap it.",
            ],
            |d, t| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let n = activated(d, "{5}", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.human_cleric, n: 1 }]);
                d.activated[n].life = 1;
                let n = activated(d, "{5}", true, vec![], vec![Effect::TransformSelf, Effect::UntapSelf]);
                d.activated[n].sacrifice_n_creatures = 5;
            },
        ),
        "Tekuthal, Inquiry Dominus" => s(
            &[
                "If you would proliferate, proliferate twice instead.",
                "{1}{U/P}{U/P}, Remove three counters from among other artifacts, creatures, and planeswalkers you control: Put an indestructible counter on Tekuthal.",
            ],
            |d, _| {
                d.proliferate_twice = true;
                let n = activated(d, "{1}{U}{U}", false, vec![], vec![Effect::KeywordCounterSelf(Keywords::INDESTRUCTIBLE)]);
                d.activated[n].phyrexian = [0, 2, 0, 0, 0];
                d.activated[n].remove_counters_from_others = 3;
            },
        ),
        "Deathrite Shaman" => s(
            &[
                "{T}: Exile target land card from a graveyard. Add one mana of any color.",
                "{B}, {T}: Exile target instant or sorcery card from a graveyard. Each opponent loses 2 life.",
                "{G}, {T}: Exile target creature card from a graveyard. You gain 2 life.",
            ],
            |d, _| {
                // The mana ability goes on the stack, like Phyrexian Altar (it has a target).
                let card = Filter { players: false, creatures: false, planeswalkers: false, graveyard: Some(false), ..Filter::ANY };
                let land = Filter { land_cards: true, ..card };
                activated(d, "", true, vec![land], vec![Effect::Exile(0), Effect::AddManaAnyColor]);
                let spell_card = Filter { instant_or_sorcery: true, ..card };
                activated(d, "{B}", true, vec![spell_card], vec![Effect::Exile(0), Effect::LoseLife { who: Who::EachOpponent, n: 2 }]);
                let creature = Filter { graveyard: Some(true), ..card };
                activated(d, "{G}", true, vec![creature], vec![Effect::Exile(0), Effect::GainLife { who: Who::You, n: 2 }]);
            },
        ),
        // ---- Raffine ----
        "Glen Elendra Guardian" => s(
            &[
                "This creature enters with a -1/-1 counter on it.",
                "{1}{U}, Remove a counter from this creature: Counter target noncreature spell. Its controller draws a card.",
            ],
            |d, _| {
                d.mana_ext.enters_with_minus_counters = 1;
                let noncreature = Filter { spell_creature: Some(false), ..SPELL };
                let n = activated(
                    d,
                    "{1}{U}",
                    false,
                    vec![noncreature],
                    vec![Effect::Draw { who: Who::ControllerOf(0), n: 1 }, Effect::Counter(0)],
                );
                d.activated[n].remove_counters_self = 1;
            },
        ),
        // ---- Raggadragga ----
        "Comet Storm" => s(
            &[
                "Multikicker {1}",
                "Choose any target, then choose another target for each time this spell was kicked. Comet Storm deals X damage to each of them.",
            ],
            |d, _| {
                // Up to seven kicks (eight targets): more than a 1v1 board offers.
                d.mana_ext.multikicker = ManaCost::parse("{1}");
                let mut a = Ability::new(
                    vec![Filter::ANY; 8],
                    (0..8).map(|i| Effect::DamageX { to: Recipient::Target(i) }).collect(),
                );
                a.min_targets = Some(1);
                a.targets_one_plus_kicks = true;
                d.lp_pb.distinct_player_targets = true; // "another target"
                d.spell = Some(a);
            },
        ),
        // ---- Hearthhull, Neriv ----
        "Changeling Wayfinder" => s(
            &["Changeling", "When this creature enters, you may search your library for a basic land card, reveal it, put it into your hand, then shuffle."],
            |d, _| {
                // Searching may find nothing, which covers "you may".
                d.changeling = true;
                on(d, When::Enters, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
            },
        ),
        "Reaping Willow" => s(
            &[
                "This creature enters with two -1/-1 counters on it.",
                "{1}{W/B}, Remove two counters from this creature: Return target creature card with mana value 3 or less from your graveyard to the battlefield. Activate only as a sorcery.",
            ],
            |d, _| {
                d.mana_ext.enters_with_minus_counters = 2;
                let card = Filter { max_mana_value: Some(3), ..graveyard_cards(true, Controller::You) };
                let n = activated(d, "{1}{W/B}", false, vec![card], vec![Effect::Reanimate(0)]);
                d.activated[n].remove_counters_self = 2;
                d.activated[n].sorcery = true;
            },
        ),
        "Flitterwing Nuisance" => s(
            &[
                "This creature enters with a -1/-1 counter on it.",
                "{2}{U}, Remove a counter from this creature: Whenever a creature you control deals combat damage to a player or planeswalker this turn, draw a card.",
            ],
            |d, _| {
                d.mana_ext.enters_with_minus_counters = 1;
                // The draw goes on the stack only from the delayed entry (as Glimpse of Nature).
                let k = d.triggers.len();
                on(d, When::Never, vec![], vec![draw(1)]);
                let when = When::YourCreatureDealsCombatDamageToPlayerOrPlaneswalkerThisTurn;
                let n = activated(d, "{2}{U}", false, vec![], vec![Effect::DelayedThisTurn { when, trigger: k }]);
                d.activated[n].remove_counters_self = 1;
            },
        ),
        "Forbidden Orchard" => s(
            &[
                "{T}: Add one mana of any color.",
                "Whenever you tap this land for mana, target opponent creates a 1/1 colorless Spirit creature token.",
            ],
            |d, t| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                on(d, When::TappedForMana, vec![Filter::PLAYER.controlled_by(Controller::Opponent)], vec![Effect::CreateToken { who: Who::TargetPlayer(0), def: t.spirit_colorless, n: 1 }]);
            },
        ),
        // ---- Vaevictis ----
        "Three Tree City" => s(
            &[
                "As Three Tree City enters, choose a creature type.",
                "{T}: Add {C}.",
                "{2}, {T}: Choose a color. Add an amount of mana of that color equal to the number of creatures you control of the chosen type.",
            ],
            |d, _| {
                // The second ability goes on the stack, like Phyrexian Altar.
                d.choose_creature_type = true;
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                activated(d, "{2}", true, vec![], vec![Effect::AddManaOneColorPerChosenType]);
            },
        ),
        "Flare of Malice" => s(
            &[
                "You may sacrifice a nontoken black creature rather than pay this spell's mana cost.",
                "Each opponent sacrifices a creature or planeswalker with the greatest mana value among creatures and planeswalkers they control.",
            ],
            |d, _| {
                d.mana_ext.alt_sacrifice_nontoken_color = Some(2);
                spell(d, vec![], vec![Effect::OpponentSacrificesGreatestMvCreatureOrPlaneswalker]);
            },
        ),
        "Scuzzback Scrounger" => s(
            &["At the beginning of your first main phase, you may blight 1. If you do, create a Treasure token."],
            |d, t| {
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                on(d, When::FirstMainPhaseYourTurn, vec![], vec![Effect::MayBlightThen(1), treasure]);
            },
        ),
        "Mina and Denn, Wildborn" => s(
            &[
                "You may play an additional land on each of your turns.",
                "{R}{G}, Return a land you control to its owner's hand: Target creature gains trample until end of turn.",
            ],
            |d, _| {
                d.extra_land_drops = 1;
                let n = activated(d, "{R}{G}", false, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE }]);
                d.activated[n].return_land = true;
            },
        ),
        "Wild Growth" => s(
            &["Enchant land", "Whenever enchanted land is tapped for mana, its controller adds an additional {G}."],
            |d, _| {
                mana_aura(d);
                d.mana_ext.enchanted_land_extra_color = Some(4);
            },
        ),
        "Utopia Sprawl" => s(
            &[
                "Enchant Forest",
                "As this Aura enters, choose a color.",
                "Whenever enchanted Forest is tapped for mana, its controller adds an additional one mana of the chosen color.",
            ],
            |d, _| {
                mana_aura(d);
                let forest = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    lands: true,
                    subtype: Some("Forest"),
                    ..Filter::ANY
                };
                d.spell = Some(Ability::new(vec![forest], vec![]));
                d.choose_color = true;
                d.mana_ext.enchanted_land_extra_color = Some(5);
            },
        ),
        "Shimmerwilds Growth" => s(
            &[
                "Enchant land",
                "As this Aura enters, choose a color.",
                "Enchanted land is the chosen color.",
                "Whenever enchanted land is tapped for mana, its controller adds an additional one mana of the chosen color.",
            ],
            |d, _| {
                // Simplification: the land doesn't become the chosen color (only its mana matters).
                mana_aura(d);
                d.choose_color = true;
                d.mana_ext.enchanted_land_extra_color = Some(5);
            },
        ),
        "Concordant Crossroads" => s(&["All creatures have haste."], |d, _| {
            static_on(d, Scope::YourCreatures, false, Keywords::HASTE);
            static_on(d, Scope::OpponentsCreatures, false, Keywords::HASTE);
        }),
        "Quirion Ranger" => s(
            &["Return a Forest you control to its owner's hand: Untap target creature. Activate only once each turn."],
            |d, _| return_to_untap(d, "Forest"),
        ),
        "Scryb Ranger" => s(
            &[
                "Flying, protection from blue",
                "Return a Forest you control to its owner's hand: Untap target creature. Activate only once each turn.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::FLASH).with(Keywords::FLYING);
                static_on(d, Scope::This, false, Keywords::NONE);
                d.statics.last_mut().expect("just added").protection = [false, true, false, false, false];
                return_to_untap(d, "Forest");
            },
        ),
        "Wirewood Symbiote" => s(
            &["Return an Elf you control to its owner's hand: Untap target creature. Activate only once each turn."],
            |d, _| return_to_untap(d, "Elf"),
        ),
        "Wolfwillow Haven" => s(
            &[
                "Enchant land",
                "Whenever enchanted land is tapped for mana, its controller adds an additional {G}.",
                "{4}{G}, Sacrifice this Aura: Create a 2/2 green Wolf creature token. Activate only during your turn.",
            ],
            |d, t| {
                mana_aura(d);
                d.mana_ext.enchanted_land_extra_color = Some(4);
                let wolf = Effect::CreateToken { who: Who::You, def: t.wolf_green, n: 1 };
                let n = activated(d, "{4}{G}", false, vec![], vec![wolf]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].your_turn_only = true;
            },
        ),
        "Earthcraft" => s(&["Tap an untapped creature you control: Untap target basic land."], |d, _| {
            let basic = Filter {
                players: false,
                creatures: false,
                planeswalkers: false,
                lands: true,
                basic_only: true,
                ..Filter::ANY
            };
            let n = activated(d, "", false, vec![basic], vec![Effect::UntapTarget(0)]);
            d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
        }),
        "Gravecrawler" => s(
            &[
                "This creature can't block.",
                "You may cast this card from your graveyard as long as you control a Zombie.",
            ],
            |d, _| {
                d.cant_block = true;
                d.mana_ext.cast_from_graveyard_if_control = Some("Zombie");
            },
        ),
        "Timeline Culler" => s(
            &[
                "You may cast this card from your graveyard using its warp ability.",
                "Warp—{B}, Pay 2 life.",
            ],
            |d, _| {
                d.warp = ManaCost::parse("{B}");
                d.mana_ext.warp_from_graveyard = true;
                d.mana_ext.warp_life = 2;
            },
        ),
        "Herald of Leshrac" => s(
            &[
                "Cumulative upkeep—Gain control of a land you don't control.",
                "This creature gets +1/+1 for each land you control but don't own.",
                "When this creature leaves the battlefield, each player gains control of each land they own that you control.",
            ],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::CumulativeUpkeepGainLand]);
                d.mana_ext.pt_per_land_controlled_not_owned = true;
                on(d, When::LeavesBattlefield, vec![], vec![Effect::OwnersRegainLandsYouControl]);
            },
        ),
        "Gemstone Caverns" => s(
            &[
                "If this card is in your opening hand and you're not the starting player, you may begin the game with Gemstone Caverns on the battlefield with a luck counter on it. If you do, exile a card from your hand.",
                "{T}: Add {C}. If Gemstone Caverns has a luck counter on it, instead add one mana of any color.",
            ],
            |d, _| {
                d.begins_game_with_luck_counter = true; // lane B's pregame action
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.mana_ext.any_color_with_kind_counter = true;
            },
        ),
        "Ral, Monsoon Mage // Ral, Leyline Prodigy" => s(
            &[
                "Instant and sorcery spells you cast cost {1} less to cast.",
                "Whenever you cast an instant or sorcery spell during your turn, flip a coin. If you lose the flip, Ral deals 1 damage to you. If you win the flip, you may exile Ral. If you do, return him to the battlefield transformed under his owner's control.",
                "Back: Ral enters with an additional loyalty counter on him for each instant and sorcery spell you've cast this turn.",
                "Back: +1: Until your next turn, instant and sorcery spells you cast cost {1} less to cast.",
                "Back: −2: Ral deals 2 damage divided as you choose among one or two targets. Draw a card if you control a blue permanent other than Ral.",
                "Back: −8: Exile the top eight cards of your library. You may cast instant and sorcery spells from among them this turn without paying their mana costs.",
            ],
            |d, _| {
                d.mana_ext.instant_sorcery_discount = 1;
                let mut flip = Ability::new(
                    vec![],
                    vec![
                        Effect::Subsystem(bolt_core::SubsystemEffect::FlipCoinLoseDamageYouElseContinue(1)),
                        Effect::MayContinue,
                        Effect::ExileSelfReturn { transformed: true },
                    ],
                );
                flip.condition = Some(Condition::YourTurn);
                d.triggers.push(Trigger { when: When::YouCastInstantOrSorcery, ability: flip });
                let b = d.back.as_mut().expect("Ral, Leyline Prodigy");
                b.loyalty_plus_instants_sorceries_cast = true; // lane B's 99c53b6
                loyalty(b, 1, Ability::new(vec![], vec![Effect::InstantSorceryDiscountUntilYourNextTurn(1)]));
                let mut fire = Ability::new(
                    vec![Filter::ANY, Filter::ANY],
                    vec![Effect::DividedDamage, Effect::DrawIfControlAnotherOfColor(Color::Blue)],
                );
                fire.min_targets = Some(1);
                fire.divide = 2;
                loyalty(b, -2, fire);
                loyalty(b, -8, Ability::new(vec![], vec![Effect::ExileTopCastInstantsSorceriesFreeThisTurn(8)]));
            },
        ),
        "Urza's Incubator" => s(
            &["As this artifact enters, choose a creature type.", "Creature spells of the chosen type cost {2} less to cast."],
            |d, _| {
                d.choose_creature_type = true;
                d.mana_ext.chosen_type_creature_discount = 2;
            },
        ),
        "Haven of the Spirit Dragon" => s(
            &[
                "{T}: Add {C}.",
                "{T}: Add one mana of any color. Spend this mana only to cast a Dragon creature spell.",
                "{2}, {T}, Sacrifice this land: Return target Dragon creature card or Ugin planeswalker card from your graveyard to your hand.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.mana_ext.any_color_for_subtype_creature = Some("Dragon");
                // A Dragon or Ugin card (a Dragon creature card or an Ugin planeswalker card in print).
                let card = Filter { subtypes_any: &["Dragon", "Ugin"], ..graveyard_cards(false, Controller::You) };
                let n = activated(d, "{2}", true, vec![card], vec![Effect::Bounce(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Crypt of Agadeem" => s(
            &["This land enters tapped.", "{T}: Add {B}.", "{2}, {T}: Add {B} for each black creature card in your graveyard."],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Black]));
                let count = ManaCount::CreatureCardsOfColorInYourGraveyard(Color::Black as u8);
                activated(d, "{2}", true, vec![], vec![Effect::AddManaPerCount { color: Color::Black, count }]);
            },
        ),
        "Nesting Grounds" => s(
            &[
                "{T}: Add {C}.",
                "{1}, {T}: Move a counter from target permanent you control onto a second target permanent. Activate only as a sorcery.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let permanent = Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, ..Filter::ANY };
                let yours = Filter { controller: Controller::You, ..permanent };
                let n = activated(d, "{1}", true, vec![yours, permanent], vec![Effect::MoveCounterBetweenTargets { from: 0, to: 1 }]);
                d.activated[n].sorcery = true;
            },
        ),
        "Inkmoth Nexus" => s(
            &[
                "{T}: Add {C}.",
                "{1}: This land becomes a 1/1 Phyrexian Blinkmoth artifact creature with flying and infect until end of turn. It's still a land.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 1,
                    toughness: 1,
                    subtypes: &["Phyrexian", "Blinkmoth"],
                    keywords: Keywords::FLYING,
                    colors: None,
                    artifact: true,
                    all_creature_types: false,
                };
                activated(d, "{1}", false, vec![], vec![animate, Effect::SourceGainsInfectUntilEot]);
            },
        ),
        "Hushwood Verge" => s(&["{T}: Add {G}.", "{T}: Add {W}. Activate only if you control a Forest or a Plains."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Green]));
            d.extra_color_if_you_control = Some((Color::White, ["Forest", "Plains"]));
        }),
        "Tainted Field" => s(&["{T}: Add {C}.", "{T}: Add {W} or {B}. Activate only if you control a Swamp."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::of(&[Color::White, Color::Black]) });
            d.colored_mana_only_if_you_control = Some("Swamp");
        }),
        "Gaea's Cradle" => s(&["{T}: Add {G} for each creature you control."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Green]));
            d.mana_per_creature = true;
        }),
        "Thalia, Guardian of Thraben" => s(&["Noncreature spells cost {1} more to cast."], |d, _| {
            d.mana_ext.noncreature_spell_tax = 1;
        }),
        "Oakhame Adversary" => s(
            &[
                "This spell costs {2} less to cast if an opponent controls a green permanent.",
                "Whenever this creature deals combat damage to a player, draw a card.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::IfOpponentControlsColor(Color::Green as u8, 2));
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1)]);
            },
        ),
        "Nogi, Draco-Zealot" => s(
            &[
                "Dragon spells you cast cost {1} less to cast.",
                "Whenever Nogi attacks, if you control three or more Dragons, until end of turn, Nogi becomes a Dragon with base power and toughness 5/5 and gains flying.",
            ],
            |d, _| {
                d.mana_ext.subtype_spell_discount = Some(("Dragon", 1));
                let become_ = Effect::BecomeCreatureUntilEot { power: 5, toughness: 5, subtype: "Dragon", keywords: Keywords::FLYING };
                conditional(d, When::Attacks, Condition::ControlSubtypeAtLeast("Dragon", 3), vec![], vec![become_]);
            },
        ),
        "Klauth, Unrivaled Ancient" => s(
            &["Whenever Klauth attacks, add X mana in any combination of colors, where X is the total power of attacking creatures. Spend this mana only to cast spells. Until end of turn, you don't lose this mana as steps and phases end."],
            |d, _| {
                on(d, When::Attacks, vec![], vec![Effect::AddSpellManaUntilEotPerAttackingPower]);
            },
        ),
        "Dragon Broodmother" => s(
            &["At the beginning of each upkeep, create a 1/1 red and green Dragon creature token with flying and devour 2."],
            |d, t| {
                on(d, When::Upkeep { your_turn_only: false }, vec![], vec![Effect::CreateToken { who: Who::You, def: t.dragon_devour, n: 1 }]);
            },
        ),
        "Cradle Clearcutter" => s(
            &["Prototype {2}{G} — 1/3", "{T}: Add an amount of {G} equal to this creature's power."],
            |d, _| {
                let cost = ManaCost::parse("{2}{G}").expect("cost");
                d.mana_ext.prototype = Some((cost, 1, 3, [false, false, false, false, true]));
                activated(d, "", true, vec![], vec![Effect::AddManaSourcePower(Color::Green)]);
            },
        ),
        // ---- d1 core, batch 50: the source among its tapped-for-cost permanents; double strike after N noncreature spells ----
        "Heritage Druid" => s(&["Tap three untapped Elves you control: Add {G}{G}{G}."], |d, _| {
            // A mana ability; the Druid may be one of the three, summoning sick or not (no {T}).
            let n = activated(d, "", false, vec![], vec![Effect::AddMana { color: Color::Green, n: 3 }]);
            d.activated[n].tap_named_permanent = Some(Filter { subtype: Some("Elf"), ..YOUR_CREATURE });
            d.activated[n].tap_named_count = 3;
            d.activated[n].tap_named_includes_source = true;
        }),
        "Lyse Hext" => s(
            &[
                "Prowess",
                "Noncreature spells you cast cost {1} less to cast.",
                "As long as you've cast two or more noncreature spells this turn, Lyse Hext has double strike.",
            ],
            |d, _| {
                on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
                d.mana_ext.noncreature_spell_discount = 1;
                d.mana_ext.double_strike_after_noncreature_casts = 2;
            },
        ),
        // ---- d1 core, batch 50: evoke by pitching; opponents' artifacts enter tapped; mana once each turn ----
        "Endurance" => s(
            &[
                "When this creature enters, up to one target player puts all the cards from their graveyard on the bottom of their library in a random order.",
                "Evoke—Exile a green card from your hand.",
            ],
            |d, _| {
                d.triggers.push(Trigger {
                    when: When::Enters,
                    ability: up_to(vec![Filter::PLAYER], vec![Effect::PlayerGraveyardToBottomRandom(0)]),
                });
                d.mana_ext.pitch_with_life = Some((4, 0)); // a green card, no life
                d.mana_ext.evoke = true;
                d.mana_ext.evoke_by_pitch = true;
                on(d, When::Enters, vec![], vec![Effect::SacrificeIfEvoked]);
            },
        ),
        "Manglehorn" => s(
            &["When this creature enters, you may destroy target artifact.", "Artifacts your opponents control enter tapped."],
            |d, _| {
                may(d, When::Enters, vec![ARTIFACT], vec![Effect::Destroy(0)]);
                d.mana_ext.opponents_artifacts_enter_tapped = true;
            },
        ),
        "Carpet of Flowers" => s(
            &["At the beginning of each of your main phases, if you haven't added mana with this ability this turn, you may add X mana of any one color, where X is the number of Islands target opponent controls."],
            // "Target opponent" (no target): the opponent chosen as it resolves (game/mp_pd.rs).
            |d, _| {
                for when in [When::FirstMainPhaseYourTurn, When::PostcombatMainYourTurn] {
                    let add = bolt_core::MpPdEffect::AddManaOneColorPerChosenOpponentSubtype("Island");
                    may(d, when, vec![], vec![Effect::LaneMpPd(add)]);
                }
            },
        ),
        // ---- d1 core, batch 51: escape for every nonland card in your graveyard; level up ----
        "Underworld Breach" => s(
            &[
                "Each nonland card in your graveyard has escape. The escape cost is equal to the card's mana cost plus exile three other cards from your graveyard.",
                "At the beginning of the end step, sacrifice this enchantment.",
            ],
            |d, _| {
                d.mana_ext.graveyard_nonland_escape = 3;
                on(d, When::EndStep { your_turn_only: false }, vec![], vec![Effect::SacrificeSource]);
            },
        ),
        "Joraga Treespeaker" => s(
            &["Level up {1}{G}", "LEVEL 1-4", "1/2", "{T}: Add {G}{G}.", "LEVEL 5+", "1/4", "Elves you control have \"{T}: Add {G}{G}.\""],
            |d, _| {
                let n = activated(d, "{1}{G}", false, vec![], vec![Effect::KindCounterSelf(1)]);
                d.activated[n].sorcery = true; // "Level up only as a sorcery."
                d.mana = Some(ManaSource::of(&[Color::Green]));
                d.mana_amount = 2;
                d.mana_ext.mana_min_kind_counters = 1;
                d.mana_ext.level_pt = [(1, 1, 2), (5, 1, 4)];
                d.mana_ext.your_subtype_taps_for_two_green_at = Some(("Elf", 5));
            },
        ),
        "Light Up the Stage" => s(
            &["Spectacle {R}", "Exile the top two cards of your library. Until the end of your next turn, you may play those cards."],
            |d, _| {
                spell(d, vec![], vec![Effect::ExileTopToPlayAll(2)]);
                d.alt_cost = Some((ManaCost::parse("{R}").expect("cost"), 0));
                d.mana_ext.spectacle = true;
            },
        ),
        // ---- d1 core, batch 53: restricted mana for big spells; "transforms into" triggers ----
        "Ashling, Rekindled // Ashling, Rimebound" => s(
            &[
                "Whenever this creature enters or transforms into Ashling, Rekindled, you may discard a card. If you do, draw a card.",
                "At the beginning of your first main phase, you may pay {U}. If you do, transform Ashling.",
                "Back: Whenever this creature transforms into Ashling, Rimebound and at the beginning of your first main phase, add two mana of any one color. Spend this mana only to cast spells with mana value 4 or greater.",
                "Back: At the beginning of your first main phase, you may pay {R}. If you do, transform Ashling.",
            ],
            |d, _| {
                for when in [When::Enters, When::TransformsIntoThisFace] {
                    on(d, when, vec![], vec![Effect::MayDiscardToDraw]);
                }
                let pay_u = Effect::MayPay(ManaCost::parse("{U}").expect("cost"));
                on(d, When::FirstMainPhaseYourTurn, vec![], vec![pay_u, Effect::TransformSelf]);
                let b = d.back.as_mut().expect("Ashling, Rimebound");
                for when in [When::TransformsIntoThisFace, When::FirstMainPhaseYourTurn] {
                    on(b, when, vec![], vec![Effect::AddManaOneColorForBigSpells { n: 2, min_mv: 4 }]);
                }
                let pay_r = Effect::MayPay(ManaCost::parse("{R}").expect("cost"));
                on(b, When::FirstMainPhaseYourTurn, vec![], vec![pay_r, Effect::TransformSelf]);
            },
        ),
        // ---- d1 core, batch 54 (Bruna, Olivia): discard-or-life, sacrifice-or-discard and discard-N costs ----
        "Bitter Triumph" => s(
            &["As an additional cost to cast this spell, discard a card or pay 3 life.", "Destroy target creature or planeswalker."],
            |d, _| {
                d.extra_cost = Some(ExtraCost::DiscardOrPayLife(3));
                spell(d, vec![Filter { players: false, ..Filter::ANY }], vec![Effect::Destroy(0)]);
            },
        ),
        "Cathartic Reunion" => s(
            &["As an additional cost to cast this spell, discard two cards.", "Draw three cards."],
            |d, _| {
                d.extra_cost = Some(ExtraCost::DiscardCards(2));
                spell(d, vec![], vec![draw(3)]);
            },
        ),
        "Demand Answers" => s(
            &["As an additional cost to cast this spell, sacrifice an artifact or discard a card.", "Draw two cards."],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeArtifactOrDiscard);
                spell(d, vec![], vec![draw(2)]);
            },
        ),
        "Neheb, the Eternal" => s(
            &[
                "Afflict 3",
                "At the beginning of each of your postcombat main phases, add {R} for each 1 life your opponents have lost this turn.",
            ],
            |d, _| {
                // Afflict 3 (CR 702.130): "Whenever this creature becomes blocked, defending player loses 3 life."
                on(d, When::BecomesBlocked, vec![], vec![Effect::LoseLife { who: Who::OpponentThatPlayer, n: 3 }]);
                on(d, When::PostcombatMainYourTurn, vec![], vec![Effect::AddRedPerOpponentLifeLostThisTurn]);
            },
        ),
        "Ozai, the Phoenix King" => s(
            &[
                "Trample, firebending 4, haste",
                "If you would lose unspent mana, that mana becomes red instead.",
                "Ozai has flying and indestructible as long as you have six or more unspent mana.",
            ],
            |d, _| {
                // Firebending 4: "Whenever this creature attacks, add {R}{R}{R}{R}. This mana lasts
                // until end of combat." Ozai's own replacement keeps it (as red) past combat anyway.
                on(d, When::Attacks, vec![], vec![Effect::AddMana { color: Color::Red, n: 4 }]);
                d.mana_ext.unspent_mana_becomes_red = true;
                d.mana_ext.flying_indestructible_with_unspent_mana = 6;
            },
        ),
        "Sazacap's Brew" => s(
            &[
                "Gift a tapped Fish",
                "As an additional cost to cast this spell, discard a card.",
                "Target player draws two cards. If the gift was promised, target creature you control gets +2/+0 until end of turn.",
            ],
            |d, t| {
                d.kicker = Some(ManaCost::default()); // the gift is promised: cast kicked
                d.extra_cost = Some(ExtraCost::DiscardCards(1));
                spell(d, vec![Filter::PLAYER], vec![Effect::Draw { who: Who::TargetPlayer(0), n: 2 }]);
                d.kicked_spell = Some(Ability::new(
                    vec![Filter::PLAYER, YOUR_CREATURE],
                    vec![
                        Effect::GiftTappedToken(t.fish),
                        Effect::Draw { who: Who::TargetPlayer(0), n: 2 },
                        Effect::Pump { slot: 1, power: 2, toughness: 0 },
                    ],
                ));
            },
        ),
        "Valeria Richards, Precocious" => s(
            &["Noncreature spells you cast cost {1} less to cast.", "Whenever you cast your first noncreature spell each turn, draw a card."],
            |d, _| {
                d.mana_ext.noncreature_spell_discount = 1;
                on(d, When::YouCastFirstNoncreature, vec![], vec![draw(1)]);
            },
        ),
        "Ayara, First of Locthwain" => s(
            &[
                "Whenever Ayara or another black creature you control enters, each opponent loses 1 life and you gain 1 life.",
                "{T}, Sacrifice another black creature: Draw a card.",
            ],
            |d, _| {
                let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
                on(d, When::Enters, vec![], drain.clone());
                on(d, When::AnotherCreatureYouControlEntersWithColor(Color::Black as usize), vec![], drain);
                let n = activated(d, "", true, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_other_creature = true;
                d.activated[n].sacrifice_other_color = Some(Color::Black as u8);
            },
        ),
        "Weftstalker Ardent" => s(
            &["Whenever another creature or artifact you control enters, this creature deals 1 damage to each opponent.", "Warp {R}"],
            |d, _| {
                on(d, When::AnotherCreatureOrArtifactYouControlEnters, vec![], vec![damage(1, Recipient::EachOpponent)]);
                d.warp = ManaCost::parse("{R}");
            },
        ),
        "Liege of the Hollows" => s(
            &["When this creature dies, each player may pay any amount of mana. Then each player creates a number of 1/1 green Squirrel creature tokens equal to the amount of mana they paid this way."],
            |d, t| {
                on(d, When::Dies, vec![], vec![Effect::EachPlayerMayPayAnyManaForTokens { def: t.squirrel }]);
            },
        ),
        "Nahiri's Lithoforming" => s(
            &["Sacrifice X lands. For each land sacrificed this way, draw a card. You may play X additional lands this turn. Lands you control enter tapped this turn."],
            |d, _| {
                // d3's SacrificeXLandsDrawEach (the player picks each land) and ExtraLandsThisTurnX.
                spell(
                    d,
                    vec![],
                    vec![Effect::SacrificeXLandsDrawEach, Effect::ExtraLandsThisTurnX, Effect::YourLandsEnterTappedThisTurn],
                );
            },
        ),
        "Castle Garenbrig" => s(
            &[
                "This land enters tapped unless you control a Forest.",
                "{T}: Add {G}.",
                "{2}{G}{G}, {T}: Add six {G}. Spend this mana only to cast creature spells or activate abilities of creatures.",
            ],
            |d, _| {
                d.mana_ext.enters_tapped_unless_other_subtype = Some(("Forest", 1));
                d.mana = Some(ManaSource::of(&[Color::Green]));
                activated(d, "{2}{G}{G}", true, vec![], vec![Effect::AddCreatureSpellOrAbilityMana(6, Color::Green)]);
            },
        ),
        // ---- Ral ----
        "Braid of Fire" => s(&["Cumulative upkeep—Add {R}."], |d, _| {
            on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::CumulativeUpkeepAddMana(Color::Red)]);
        }),
        // ---- Atla Palani ----
        "Instill Energy" => s(
            &[
                "Enchant creature",
                "Enchanted creature can attack as though it had haste.",
                "{0}: Untap enchanted creature. Activate only during your turn and only once each turn.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.mana_ext.enchanted_attacks_as_haste = true;
                let n = activated(d, "{0}", false, vec![], vec![Effect::UntapAttached]);
                d.activated[n].your_turn_only = true;
                d.activated[n].once_each_turn = true;
            },
        ),
        // ---- Ral (Time's deck): a Praetor's Saga, a splitting Horror ----
        "Jin-Gitaxias // The Great Synthesis" => s(
            &[
                "Ward {2}",
                "Whenever you cast a noncreature spell with mana value 3 or greater, draw a card.",
                "{3}{U}: Exile Jin-Gitaxias, then return it to the battlefield transformed under its owner's control. Activate only as a sorcery and only if you have seven or more cards in hand.",
                "Back: I — Draw cards equal to the number of cards in your hand. You have no maximum hand size for as long as you control this Saga.",
                "Back: II — Return all non-Phyrexian creatures to their owners' hands.",
                "Back: III — You may cast any number of spells from your hand without paying their mana costs. Exile this Saga, then return it to the battlefield .",
            ],
            |d, _| {
                d.ward = ManaCost::parse("{2}");
                on(d, When::YouCastNoncreatureMvAtLeast(3), vec![], vec![draw(1)]);
                let n = activated(d, "{3}{U}", false, vec![], vec![Effect::ExileSelfReturn { transformed: true }]);
                d.activated[n].sorcery = true;
                d.activated[n].min_cards_in_hand = 7;
                let b = d.back.as_mut().expect("The Great Synthesis");
                b.no_max_hand_size = true;
                chapter(b, 1, Ability::new(vec![], vec![Effect::DrawPerCardInHand]));
                chapter(b, 2, Ability::new(vec![], vec![Effect::BounceAllCreaturesExceptSubtype("Phyrexian")]));
                let free = Effect::MayCastAnyFromHandFree;
                chapter(b, 3, Ability::new(vec![], vec![free, Effect::ExileSelfReturn { transformed: false }]));
            },
        ),
        "Rings of Brighthearth" => s(
            &["Whenever you activate an ability, if it isn't a mana ability, you may pay {2}. If you do, copy that ability. You may choose new targets for the copy."],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{2}").expect("cost"));
                on(d, When::YouActivateNonManaAbility, vec![], vec![pay, Effect::CopyExtraAbility]);
            },
        ),
        "Pink Horror" => s(
            &[
                "Coruscating Flames — Whenever you cast an instant or sorcery spell, this creature deals 2 damage to any target.",
                "Split — When this creature dies, create two 2/2 blue and red Demon Horror creature tokens named Blue Horror with \"Whenever you cast an instant or sorcery spell, this token deals 1 damage to any target.\"",
            ],
            |d, t| {
                let two = Effect::Damage { amount: 2, kicked: None, to: Recipient::Target(0) };
                on(d, When::YouCastInstantOrSorcery, vec![Filter::ANY], vec![two]);
                on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.blue_horror, n: 2 }]);
            },
        ),
        // ---- Wave A lands and rocks (coverage plan) ----
        "Boros Garrison" => s(
            &["This land enters tapped.", "When this land enters, return a land you control to its owner's hand.", "{T}: Add {R}{W}."],
            |d, _| {
                d.enters_tapped = true;
                on(d, When::Enters, vec![], vec![Effect::ReturnLandYouControl]);
                d.paid_mana = Some((ManaCost::default(), [ManaSource::of(&[Color::Red]), ManaSource::of(&[Color::White])]));
            },
        ),
        "Dimir Aqueduct" => s(
            &["This land enters tapped.", "When this land enters, return a land you control to its owner's hand.", "{T}: Add {U}{B}."],
            |d, _| {
                d.enters_tapped = true;
                on(d, When::Enters, vec![], vec![Effect::ReturnLandYouControl]);
                d.paid_mana = Some((ManaCost::default(), [ManaSource::of(&[Color::Blue]), ManaSource::of(&[Color::Black])]));
            },
        ),
        "Izzet Boilerworks" => s(
            &["This land enters tapped.", "When this land enters, return a land you control to its owner's hand.", "{T}: Add {U}{R}."],
            |d, _| {
                d.enters_tapped = true;
                on(d, When::Enters, vec![], vec![Effect::ReturnLandYouControl]);
                d.paid_mana = Some((ManaCost::default(), [ManaSource::of(&[Color::Blue]), ManaSource::of(&[Color::Red])]));
            },
        ),
        "Orzhov Basilica" => s(
            &["This land enters tapped.", "When this land enters, return a land you control to its owner's hand.", "{T}: Add {W}{B}."],
            |d, _| {
                d.enters_tapped = true;
                on(d, When::Enters, vec![], vec![Effect::ReturnLandYouControl]);
                d.paid_mana = Some((ManaCost::default(), [ManaSource::of(&[Color::White]), ManaSource::of(&[Color::Black])]));
            },
        ),
        "Fortified Village" => s(
            &[
                "As this land enters, you may reveal a Forest or Plains card from your hand. If you don't, this land enters tapped.",
                "{T}: Add {G} or {W}.",
            ],
            |d, _| {
                d.enters_tapped_unless_reveal = Some(["Forest", "Plains"]);
                d.mana = Some(ManaSource::of(&[Color::Green, Color::White]));
            },
        ),
        "Shineshadow Snarl" => s(
            &[
                "As this land enters, you may reveal a Plains or Swamp card from your hand. If you don't, this land enters tapped.",
                "{T}: Add {W} or {B}.",
            ],
            |d, _| {
                d.enters_tapped_unless_reveal = Some(["Plains", "Swamp"]);
                d.mana = Some(ManaSource::of(&[Color::White, Color::Black]));
            },
        ),
        "Talisman of Conviction" => s(
            &["{T}: Add {C}.", "{T}: Add {R} or {W}. This artifact deals 1 damage to you."],
            |d, _| {
                d.mana = Some(ManaSource {
                    colorless: true,
                    ..ManaSource::of(&[Color::Red, Color::White])
                });
                d.pain_colored = true;
            },
        ),
        "Talisman of Unity" => s(
            &["{T}: Add {C}.", "{T}: Add {G} or {W}. This artifact deals 1 damage to you."],
            |d, _| {
                d.mana = Some(ManaSource {
                    colorless: true,
                    ..ManaSource::of(&[Color::Green, Color::White])
                });
                d.pain_colored = true;
            },
        ),
        "Temple of Silence" => s(
            &["This land enters tapped.", "When this land enters, scry 1.", "{T}: Add {W} or {B}."],
            |d, _| {
                d.enters_tapped = true;
                on(d, When::Enters, vec![], vec![Effect::Scry { n: 1 }]);
                d.mana = Some(ManaSource::of(&[Color::White, Color::Black]));
            },
        ),
        // ---- Wave A: slow, fast and cycling lands, Grand Coliseum ----
        "Dreamroot Cascade" => s(
            &["This land enters tapped unless you control two or more other lands.", "{T}: Add {G} or {U}."],
            |d, _| {
                d.mana_ext.enters_tapped_unless_other_lands = 2;
                d.mana = Some(ManaSource::of(&[Color::Green, Color::Blue]));
            },
        ),
        "Stormcarved Coast" => s(
            &["This land enters tapped unless you control two or more other lands.", "{T}: Add {U} or {R}."],
            |d, _| {
                d.mana_ext.enters_tapped_unless_other_lands = 2;
                d.mana = Some(ManaSource::of(&[Color::Blue, Color::Red]));
            },
        ),
        "Deathcap Glade" => s(
            &["This land enters tapped unless you control two or more other lands.", "{T}: Add {B} or {G}."],
            |d, _| {
                d.mana_ext.enters_tapped_unless_other_lands = 2;
                d.mana = Some(ManaSource::of(&[Color::Black, Color::Green]));
            },
        ),
        "Shipwreck Marsh" => s(
            &["This land enters tapped unless you control two or more other lands.", "{T}: Add {U} or {B}."],
            |d, _| {
                d.mana_ext.enters_tapped_unless_other_lands = 2;
                d.mana = Some(ManaSource::of(&[Color::Blue, Color::Black]));
            },
        ),
        "Rockfall Vale" => s(
            &["This land enters tapped unless you control two or more other lands.", "{T}: Add {R} or {G}."],
            |d, _| {
                d.mana_ext.enters_tapped_unless_other_lands = 2;
                d.mana = Some(ManaSource::of(&[Color::Red, Color::Green]));
            },
        ),
        "Spirebluff Canal" => s(
            &["This land enters tapped unless you control two or fewer other lands.", "{T}: Add {U} or {R}."],
            |d, _| {
                d.enters_tapped_unless_at_most_lands = Some(2);
                d.mana = Some(ManaSource::of(&[Color::Blue, Color::Red]));
            },
        ),
        "Grand Coliseum" => s(
            &["This land enters tapped.", "{T}: Add {C}.", "{T}: Add one mana of any color. This land deals 1 damage to you."],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource {
                    colorless: true,
                    ..ManaSource::of(&Color::ALL)
                });
                d.pain_colored = true;
            },
        ),
        "Scattered Groves" => s(&["This land enters tapped.", "Cycling {2}"], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Green, Color::White]));
            let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
            d.activated[n].from_hand_discard = true;
            d.activated[n].cycling = true;
        }),
        "Raugrin Triome" => s(&["This land enters tapped.", "Cycling {3}"], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Blue, Color::Red, Color::White]));
            let n = activated(d, "{3}", false, vec![], vec![draw(1)]);
            d.activated[n].from_hand_discard = true;
            d.activated[n].cycling = true;
        }),
        "Indatha Triome" => s(&["This land enters tapped.", "Cycling {3}"], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::White, Color::Black, Color::Green]));
            let n = activated(d, "{3}", false, vec![], vec![draw(1)]);
            d.activated[n].from_hand_discard = true;
            d.activated[n].cycling = true;
        }),
        // ---- Wave A: Triomes, mana creatures, removal ----
        "Spara's Headquarters" => s(&["This land enters tapped.", "Cycling {3}"], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Green, Color::White, Color::Blue]));
            let n = activated(d, "{3}", false, vec![], vec![draw(1)]);
            d.activated[n].from_hand_discard = true;
            d.activated[n].cycling = true;
        }),
        "Xander's Lounge" => s(&["This land enters tapped.", "Cycling {3}"], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Blue, Color::Black, Color::Red]));
            let n = activated(d, "{3}", false, vec![], vec![draw(1)]);
            d.activated[n].from_hand_discard = true;
            d.activated[n].cycling = true;
        }),
        "Leaden Myr" => s(&["{T}: Add {B}."], |d, _| d.mana = Some(ManaSource::of(&[Color::Black]))),
        "Copper Myr" => s(&["{T}: Add {G}."], |d, _| d.mana = Some(ManaSource::of(&[Color::Green]))),
        "Great Forest Druid" => s(&["{T}: Add one mana of any color."], |d, _| {
            d.mana = Some(ManaSource::of(&Color::ALL));
        }),
        "Magus of the Coffers" => s(&["{2}, {T}: Add {B} for each Swamp you control."], |d, _| {
            let count = ManaCount::YouControlSubtype("Swamp");
            activated(d, "{2}", true, vec![], vec![Effect::AddManaPerCount { color: Color::Black, count }]);
        }),
        "Magus of the Library" => s(
            &["{T}: Add {C}.", "{T}: Draw a card. Activate only if you have exactly seven cards in hand."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let n = activated(d, "", true, vec![], vec![draw(1)]);
                d.activated[n].exact_cards_in_hand = 7;
            },
        ),
        "Bedevil" => s(&["Destroy target artifact, creature, or planeswalker."], |d, _| {
            spell(d, vec![Filter { artifacts: true, ..CREATURE_OR_PLANESWALKER }], vec![Effect::Destroy(0)]);
        }),
        "Vindicate" => s(&["Destroy target permanent."], |d, _| {
            let any = Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, ..Filter::ANY };
            spell(d, vec![any], vec![Effect::Destroy(0)]);
        }),
        // ---- Wave A: tutors and ramp ----
        "Fabricate" => s(&["Search your library for an artifact card, reveal it, put it into your hand, then shuffle."], |d, _| {
            spell(d, vec![], vec![search(SearchFor::Artifact, SearchTo::Hand)]);
        }),
        "Beseech the Queen" => s(
            &["Search your library for a card with mana value less than or equal to the number of lands you control, reveal it, put it into your hand, then shuffle."],
            |d, _| spell(d, vec![], vec![search(SearchFor::ManaValueAtMostLands, SearchTo::Hand)]),
        ),
        "Sylvan Scrying" => s(&["Search your library for a land card, reveal it, put it into your hand, then shuffle."], |d, _| {
            spell(d, vec![], vec![search(SearchFor::Land, SearchTo::Hand)]);
        }),
        "Circuitous Route" => s(
            &["Search your library for up to two basic land cards and/or Gate cards, put them onto the battlefield tapped, then shuffle."],
            |d, _| {
                let what = SearchFor::BasicLandOrGate;
                spell(d, vec![], vec![Effect::Search { what, to: SearchTo::Battlefield { tapped: true }, n: 2, kicked_n: None }]);
            },
        ),
        "Open the Gates" => s(
            &["Search your library for a basic land card or Gate card, reveal it, put it into your hand, then shuffle."],
            |d, _| spell(d, vec![], vec![search(SearchFor::BasicLandOrGate, SearchTo::Hand)]),
        ),
        // ---- Wave A: evolve and offspring dorks, Monuments, Sphere, Argoth ----
        "Gyre Sage" => s(
            &["Evolve", "{T}: Add {G} for each +1/+1 counter on this creature."],
            |d, _| {
                let that = Filter { triggering: true, ..CREATURE };
                on(d, When::AnotherCreatureYouControlEnters, vec![that], vec![Effect::Evolve(0)]);
                let count = ManaCount::PlusCountersOnSource;
                activated(d, "", true, vec![], vec![Effect::AddManaPerCount { color: Color::Green, count }]);
            },
        ),
        "Tender Wildguide" => s(
            &["Offspring {2}", "{T}: Add one mana of any color.", "{T}: Put a +1/+1 counter on this creature."],
            |d, _| {
                d.offspring = ManaCost::parse("{2}");
                d.mana = Some(ManaSource::of(&Color::ALL));
                activated(d, "", true, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Eldrazi Monument" => s(
            &[
                "Creatures you control get +1/+1 and have flying and indestructible.",
                "At the beginning of your upkeep, sacrifice a creature. If you can't, sacrifice this artifact.",
            ],
            |d, _| {
                static_on(d, Scope::YourCreatures, false, Keywords::FLYING.with(Keywords::INDESTRUCTIBLE));
                let st = d.statics.last_mut().expect("just added");
                st.power = 1;
                st.toughness = 1;
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::SacrificeCreatureElseSource]);
            },
        ),
        "Forsaken Monument" => s(
            &[
                "Colorless creatures you control get +2/+2.",
                "Whenever you tap a permanent for {C}, add an additional {C}.",
                "Whenever you cast a colorless spell, you gain 2 life.",
            ],
            |d, _| {
                static_on(d, Scope::OtherYourColorlessCreatures, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = 2;
                st.toughness = 2;
                d.mana_ext.colorless_adds_c = true;
                on(d, When::YouCastColorless, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
            },
        ),
        "Glistening Sphere" => s(
            &[
                "This artifact enters tapped.",
                "When this artifact enters, proliferate.",
                "{T}: Add one mana of any color.",
                "Corrupted — {T}: Add three mana of any one color. Activate only if an opponent has three or more poison counters.",
            ],
            |d, _| {
                d.enters_tapped = true;
                on(d, When::Enters, vec![], vec![Effect::Proliferate]);
                d.mana = Some(ManaSource::of(&Color::ALL));
                let n = activated(d, "", true, vec![], vec![Effect::AddManaOneColor(3)]);
                d.activated[n].opponent_min_poison = 3;
            },
        ),
        "Argoth, Sanctum of Nature" => s(
            &[
                "This land enters tapped unless you control a legendary green creature.",
                "{T}: Add {G}.",
                "{2}{G}{G}, {T}: Create a 2/2 green Bear creature token, then mill three cards. Activate only as a sorcery.",
            ],
            |d, t| {
                d.mana_ext.enters_tapped_unless_legendary_green_creature = true;
                d.mana = Some(ManaSource::of(&[Color::Green]));
                let bear = Effect::CreateToken { who: Who::You, def: t.bear, n: 1 };
                let n = activated(d, "{2}{G}{G}", true, vec![], vec![bear, Effect::Mill { who: Who::You, n: 3 }]);
                d.activated[n].sorcery = true;
            },
        ),
        "Thran Portal" => s(
            &[
                "This land enters tapped unless you control two or fewer other lands.",
                "As this land enters, choose a basic land type.",
                "This land is the chosen type in addition to its other types.",
                "Mana abilities of this land cost an additional 1 life to activate.",
            ],
            |d, _| {
                d.enters_tapped_unless_at_most_lands = Some(2);
                d.mana_ext.choose_basic_land_type = true;
                d.mana_ext.mana_life_cost = 1;
            },
        ),
        // ---- Ragavan (new pool) ----
        "Ragavan, Nimble Pilferer" => s(
            &[
                "Whenever Ragavan deals combat damage to a player, create a Treasure token and exile the top card of that player's library. Until end of turn, you may cast that card.",
                "Dash {1}{R}",
            ],
            |d, t| {
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![treasure, Effect::ExileTopOfDamagedCastThisTurn]);
                d.alt_cost = Some((ManaCost::parse("{1}{R}").expect("cost"), 0));
                d.mana_ext.dash = true;
            },
        ),
        // ---- Selvala, Heart of the Wilds (RuricMo) ----
        "Blighted Woodland" => s(
            &[
                "{T}: Add {C}.",
                "{3}{G}, {T}, Sacrifice this land: Search your library for up to two basic land cards, put them onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let two = Effect::Search { what: SearchFor::BasicLand, to: SearchTo::Battlefield { tapped: true }, n: 2, kicked_n: None };
                let n = activated(d, "{3}{G}", true, vec![], vec![two]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Ghost Quarter" => s(
            &[
                "{T}: Add {C}.",
                "{T}, Sacrifice this land: Destroy target land. Its controller may search their library for a basic land card, put it onto the battlefield, then shuffle.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
                let n = activated(d, "", true, vec![land], vec![Effect::DestroyControllerMayFetchBasic(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Voyaging Satyr" => s(&["{T}: Untap target land."], |d, _| {
            let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
            activated(d, "", true, vec![land], vec![Effect::UntapTarget(0)]);
        }),
        "Krosan Restorer" => s(
            &[
                "{T}: Untap target land.",
                "Threshold — {T}: Untap up to three target lands. Activate only if there are seven or more cards in your graveyard.",
            ],
            |d, _| {
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
                activated(d, "", true, vec![land], vec![Effect::UntapTarget(0)]);
                d.activated.push(Activated {
                    tap: true,
                    ability: up_to(
                        vec![land, land, land],
                        vec![Effect::UntapTarget(0), Effect::UntapTarget(1), Effect::UntapTarget(2)],
                    ),
                    needs_threshold: true,
                    ..Activated::default()
                });
            },
        ),
        // ---- Saskia the Unyielding (RuricMo) ----
        "Windbrisk Heights" => s(
            &[
                "Hideaway 4",
                "This land enters tapped.",
                "{T}: Add {W}.",
                "{W}, {T}: You may play the exiled card without paying its mana cost if you attacked with three or more creatures this turn.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Hideaway(4)]);
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::White]));
                activated(d, "{W}", true, vec![], vec![Effect::PlayHideaway(2)]);
            },
        ),
        "Blade of Selves" => s(
            &[
                "Equipped creature has myriad.",
                "Equip {4}",
            ],
            |d, _| {
                // Myriad (CR 702.116) copies for each opponent other than the defending player:
                // none in a 1v1 game (multiplayer: game/seats.rs).
                d.mana_ext.equipped_myriad = true;
                equip(d, "{4}");
            },
        ),
        // ---- Kokusho, the Evening Star (Grande) ----
        "Vampiric Rites" => s(&["{1}{B}, Sacrifice a creature: You gain 1 life and draw a card."], |d, _| {
            let n = activated(d, "{1}{B}", false, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }, draw(1)]);
            d.activated[n].sacrifice_creature = true;
        }),
        "Strands of Night" => s(
            &["{B}{B}, Pay 2 life, Sacrifice a Swamp: Return target creature card from your graveyard to the battlefield."],
            |d, _| {
                let n = activated(d, "{B}{B}", false, vec![graveyard_cards(true, Controller::You)], vec![Effect::Reanimate(0)]);
                d.activated[n].life = 2;
                d.activated[n].sacrifice_subtype = Some("Swamp");
            },
        ),
        "Soldevi Adnate" => s(
            &["{T}, Sacrifice a black or artifact creature: Add an amount of {B} equal to the sacrificed creature's mana value."],
            |d, _| {
                let n = activated(d, "", true, vec![], vec![Effect::AddManaExtraMv(Color::Black)]);
                d.activated[n].sacrifice_creature = true;
                d.activated[n].sacrifice_creature_color_or_artifact = Some(2);
                d.activated[n].victim_in_extra = true;
            },
        ),
        "Illuminor Szeras" => s(
            &["Secrets of the Soul — {T}, Sacrifice another creature: Add an amount of {B} equal to the sacrificed creature's mana value."],
            |d, _| {
                let n = activated(d, "", true, vec![], vec![Effect::AddManaExtraMv(Color::Black)]);
                d.activated[n].sacrifice_other_creature = true;
                d.activated[n].victim_in_extra = true;
            },
        ),
        "Nirkana Revenant" => s(
            &["Whenever you tap a Swamp for mana, add an additional {B}.", "{B}: This creature gets +1/+1 until end of turn."],
            |d, _| {
                d.mana_ext.your_subtype_lands_add = Some(("Swamp", Color::Black));
                activated(d, "{B}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
            },
        ),
        "Caged Sun" => s(
            &[
                "As this artifact enters, choose a color.",
                "Creatures you control of the chosen color get +1/+1.",
                "Whenever a land's ability causes you to add one or more mana of the chosen color, add an additional one mana of that color.",
            ],
            |d, _| {
                d.choose_color = true;
                d.mana_ext.chosen_color_lands_add = true;
                chosen_color_anthem(d, Scope::YourCreaturesOfChosenColor);
            },
        ),
        "Gauntlet of Power" => s(
            &[
                "As this artifact enters, choose a color.",
                "Creatures of the chosen color get +1/+1.",
                "Whenever a basic land is tapped for mana of the chosen color, its controller adds an additional one mana of that color.",
            ],
            |d, _| {
                d.choose_color = true;
                d.mana_ext.chosen_color_basics_add = true;
                chosen_color_anthem(d, Scope::CreaturesOfChosenColor);
            },
        ),
        "Extraplanar Lens" => s(
            &[
                "Imprint — When this artifact enters, you may exile target land you control.",
                "Whenever a land with the same name as the exiled card is tapped for mana, its controller adds one mana of any type that land produced.",
            ],
            |d, _| {
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, controller: Controller::You, ..Filter::ANY };
                may(d, When::Enters, vec![land], vec![Effect::ExileTargetImprint(0)]);
                d.mana_ext.imprinted_name_lands_add_same = true;
            },
        ),
        "Yawgmoth's Will" => s(
            &[
                "Until end of turn, you may play lands and cast spells from your graveyard.",
                "If a card would be put into your graveyard from anywhere this turn, exile that card instead.",
            ],
            |d, _| spell(d, vec![], vec![Effect::PlayFromYourGraveyardThisTurn]),
        ),
        // ---- Chulane, Teller of Tales (Adam) ----
        "Farhaven Elf" => s(
            &["When this creature enters, you may search your library for a basic land card, put it onto the battlefield tapped, then shuffle."],
            |d, _| on(d, When::Enters, vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true })]),
        ),
        "Sylvan Ranger" => s(
            &["When this creature enters, you may search your library for a basic land card, reveal it, put it into your hand, then shuffle."],
            |d, _| on(d, When::Enters, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]),
        ),
        "Uro, Titan of Nature's Wrath" => s(
            &[
                "When Uro enters, sacrifice it unless it escaped.",
                "Whenever Uro enters or attacks, you gain 3 life and draw a card, then you may put a land card from your hand onto the battlefield.",
                "Escape—{G}{G}{U}{U}, Exile five other cards from your graveyard.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::SacrificeSourceUnlessEscaped]);
                let gain = vec![Effect::GainLife { who: Who::You, n: 3 }, draw(1), Effect::MayPutLandFromHand];
                on(d, When::Enters, vec![], gain.clone());
                on(d, When::Attacks, vec![], gain);
                d.mana_ext.escape = Some((ManaCost::parse("{G}{G}{U}{U}").expect("cost"), 5, 0));
            },
        ),
        "Illusionist's Bracers" => s(
            &[
                "Whenever an ability of equipped creature is activated, if it isn't a mana ability, copy that ability. You may choose new targets for the copy.",
                "Equip {3}",
            ],
            |d, _| {
                on(d, When::YouActivateNonManaAbility, vec![], vec![Effect::CopyExtraAbility]);
                d.mana_ext.copies_equipped_abilities = true;
                equip(d, "{3}");
            },
        ),
        // ---- Zhulodok, Void Gorger (Adam) ----
        "Emrakul, the World Anew" => s(
            &[
                "When you cast this spell, gain control of all creatures target player controls.",
                "Flying, protection from spells and from permanents that were cast this turn",
                "When Emrakul leaves the battlefield, sacrifice all creatures you control.",
                "Madness—Pay six {C}.",
            ],
            |d, _| {
                on(d, When::YouCastThis, vec![Filter::PLAYER], vec![Effect::GainControlAllCreaturesOfTarget(0)]);
                d.keywords = d.keywords.with(Keywords::FLYING);
                d.mana_ext.protection_from_spells_and_cast_this_turn = true;
                on(d, When::LeavesBattlefield, vec![], vec![Effect::SacrificeAllCreaturesYouControl]);
                madness(d, "{C}{C}{C}{C}{C}{C}");
            },
        ),
        // ---- Kynaios and Tiro of Meletis (Adam) ----
        "Electrodominance" => s(
            &["Electrodominance deals X damage to any target. You may cast a spell with mana value X or less from your hand without paying its mana cost."],
            |d, _| spell(d, vec![Filter::ANY], vec![Effect::DamageX { to: Recipient::Target(0) }, Effect::MayCastFromHandFreeMvAtMostX]),
        ),
        "Vedalken Orrery" => s(&["You may cast spells as though they had flash."], |d, _| d.grants_flash = true),
        "Whispersilk Cloak" => s(&["Equipped creature can't be blocked and has shroud.", "Equip {2}"], |d, _| {
            attached(d, false, 0, 0, Keywords::UNBLOCKABLE.with(Keywords::SHROUD));
            equip(d, "{2}");
        }),
        // ---- Muldrotha, the Gravetide (Adam) ----
        "Springleaf Drum" => s(&["{T}, Tap an untapped creature you control: Add one mana of any color."], |d, _| {
            let n = activated(d, "", true, vec![], vec![Effect::AddManaAnyColor]);
            d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
        }),
        "Lofty Dreams" => s(
            &["Convoke", "Enchant creature", "When this Aura enters, draw a card.", "Enchanted creature gets +2/+2 and has flying."],
            |d, _| {
                d.mana_ext.convoke = true;
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                on(d, When::Enters, vec![], vec![draw(1)]);
                attached(d, false, 2, 2, Keywords::FLYING);
            },
        ),
        "Prismatic Undercurrents" => s(
            &[
                "Vivid — When this enchantment enters, search your library for up to X basic land cards, where X is the number of colors among permanents you control. Reveal those cards, put them into your hand, then shuffle.",
                "You may play an additional land on each of your turns.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::SearchBasicsToHandPerColorsAmongYours]);
                d.extra_land_drops = 1;
            },
        ),
        "Lys Alana Dignitary" => s(
            &[
                "As an additional cost to cast this spell, behold an Elf or pay {2}.",
                "{T}: Add {G}{G}. Activate only if there is an Elf card in your graveyard.",
            ],
            |d, _| {
                d.behold = Behold::OrPay(ManaCost { generic: 2, ..ManaCost::default() });
                d.mana_ext.behold_subtype = Some("Elf");
                d.mana = Some(ManaSource::of(&[Color::Green]));
                d.mana_amount = 2;
                d.mana_ext.mana_only_if_graveyard_subtype = Some("Elf");
            },
        ),
        "Wistfulness" => s(
            &[
                "When this creature enters, if {G}{G} was spent to cast it, exile target artifact or enchantment an opponent controls.",
                "When this creature enters, if {U}{U} was spent to cast it, draw two cards, then discard a card.",
                "Evoke {G/U}{G/U}",
            ],
            |d, _| {
                let (gg, uu) = ([0, 0, 0, 0, 2], [0, 2, 0, 0, 0]);
                let theirs = Filter { controller: Controller::Opponent, ..ARTIFACT_OR_ENCHANTMENT };
                on_if(
                    d,
                    Condition::ManaSpentToCastIncludes(gg),
                    vec![theirs],
                    vec![Effect::Exile(0)],
                );
                on_if(
                    d,
                    Condition::ManaSpentToCastIncludes(uu),
                    vec![],
                    vec![draw(2), discard(1)],
                );
                evoke(d, "{G/U}{G/U}");
                d.mana_ext.cast_only_from_single_color_pool = true;
            },
        ),
        "Dawnhand Dissident" => s(
            &[
                "{T}, Blight 1: Surveil 1.",
                "{T}, Blight 2: Exile target card from a graveyard.",
                "During your turn, you may cast creature spells from among cards you own exiled with this creature by removing three counters from among creatures you control in addition to paying their other costs.",
            ],
            |d, _| {
                let n = activated(d, "", true, vec![], vec![Effect::Surveil { n: 1 }]);
                d.activated[n].blight = 1;
                let n = activated(d, "", true, vec![graveyard_cards(false, Controller::Any)], vec![Effect::ExileCardWithSource(0)]);
                d.activated[n].blight = 2;
                d.mana_ext.cast_exiled_creatures_removing_counters = 3;
            },
        ),
        _ => None,
    }
}

/// This lane's scripted playgroup cards (checked against their text in `lib.rs`).
pub const PG_D1_SCRIPTED: &[&str] = &[
    // Ygra, Eater of All (Grande)
    "Ashnod's Altar",
    "Worldly Tutor",
    "Warren Soultrader",
    "Blood Artist",
    "Night's Whisper",
    "Dictate of Erebos",
    "Phyrexian Altar",
    "Sign in Blood",
    "Viscera Seer",
    "Blasting Station",
    "Carrion Feeder",
    "Darkbore Pathway // Slitherbore Pathway",
    "Fyndhorn Elves",
    "Krosan Grip",
    "Abrupt Decay",
    "Elves of Deep Shadow",
    // Raggadragga, Goreguts Boss (Adam)
    "Beast Whisperer",
    "Staff of Domination",
    "Fires of Yavimaya",
    "Wirewood Lodge",
    "Boreal Druid",
    "Cragcrown Pathway // Timbercrown Pathway",
    "Marwyn, the Nurturer",
    "Nature's Claim",
    "Viridian Joiner",
    "Vitalize",
    // Atla Palani, Nest Tender (RuricMo)
    "Aura Shards",
    "Impact Tremors",
    "Goblin Bombardment",
    "High Market",
    "Jetmir's Garden",
    "Jungle Shrine",
    "Fanatical Devotion",
    "Samut, Voice of Dissent",
    "Sheltering Landscape",
    // Karador, Ghost Chieftain (Grande)
    "Wood Elves",
    "Acidic Slime",
    "Eladamri's Call",
    "Avacyn's Pilgrim",
    "Utter End",
    "Wight of the Reliquary",
    // Ral, Monsoon Mage // Ral, Leyline Prodigy (Time)
    "Gilded Lotus",
    "Ash Barrens",
    "Dismiss",
    "Exclude",
    "Gitaxian Probe",
    "Jwari Disruption // Jwari Ruins",
    "Lightning Bolt",
    "Neutralize",
    "Opportunity",
    "Prophetic Bolt",
    "Rewind",
    // Zacama, Primal Calamity (DonSpider)
    "Karametra, God of Harvests",
    "Stony Silence",
    "Sunhome, Fortress of the Legion",
    "Wilderness Reclamation",
    "Zacama, Primal Calamity",
    // core theme d1 (mana, costs and keywords)
    "Ignoble Hierarch",
    "Glen Elendra Archmage",
    "Gray Merchant of Asphodel",
    "Nykthos, Shrine to Nyx",
    "Cabal Coffers",
    "Cabal Stronghold",
    "Priest of Titania",
    "Heronblade Elite",
    "Into the Story",
    "Phyrexian Tower",
    "Sunbaked Canyon",
    "Wild Cantor",
    "Kozilek, Butcher of Truth",
    "Noise Marine",
    "Baleful Mastery",
    "Nature's Will",
    "Jeska's Will",
    "Karmic Guide",
    "Jukai Naturalist",
    "Bontu's Monument",
    "Animar, Soul of Elements",
    "Rise of the Eldrazi",
    "Shizo, Death's Storehouse",
    "Haunted Ridge",
    "Overgrown Farmland",
    "Toxic Deluge",
    "Fertile Ground",
    "Trace of Abundance",
    "Buried in the Garden",
    "Crypt Ghast",
    "Chromatic Lantern",
    "Grove of the Burnwillows",
    "Mulldrifter",
    "Reveillark",
    "Chord of Calling",
    "Force of Will",
    "Unfathomable Truths",
    "Magnus the Red",
    "Freyalise, Llanowar's Fury",
    "Ruby Medallion",
    "Jet Medallion",
    "Stormscape Familiar",
    "Zendikar Resurgent",
    "Dictate of Karametra",
    "Leyline of Abundance",
    "Woe Strider",
    "Demon of Death's Gate",
    "Sephara, Sky's Blade",
    "Zirda, the Dawnwaker",
    "Umbral Mantle",
    "Survival of the Fittest",
    "Selhoff Entomber",
    "Tortured Existence",
    "Mind Over Matter",
    "Looter il-Kor",
    "Shadow in the Warp",
    "Gush",
    "Thwart",
    "Harrow",
    "Trade Routes",
    "Murmuring Bosk",
    "Natural Order",
    "Sylvan Safekeeper",
    "Once Upon a Time",
    "Mana Confluence",
    "Urza's Mine",
    "Urza's Power Plant",
    "Urza's Tower",
    "K'rrik, Son of Yawgmoth",
    "Meloku the Clouded Mirror",
    "The Shire",
    "Universal Surveillance",
    "Inspiring Statuary",
    "Kappa Cannoneer",
    "Drift of Phantasms",
    "Crystal Vein",
    "Eldrazi Temple",
    "Shrine of the Forsaken Gods",
    "Nimbus Maze",
    "Everflowing Chalice",
    "Hall of the Bandit Lord",
    "Feed the Cycle",
    "Blazemire Verge",
    "Bleachbone Verge",
    "Floodfarm Verge",
    "Gloomlake Verge",
    "Wastewood Verge",
    "Tainted Peak",
    "Minas Tirith",
    "Watcher of the Spheres",
    "Desecrate Reality",
    "Spire of Industry",
    "Chandra's Incinerator",
    "Behold the Multiverse",
    "Eye of Ugin",
    "War Room",
    "Pride of the Clouds",
    "Marionette Apprentice",
    "Marionette Master",
    "Food Chain",
    "Waves of Aggression",
    "Darksteel Monolith",
    "Witch's Cottage",
    "Jarad, Golgari Lich Lord",
    "Sunbird's Invocation",
    "The Gitrog, Ravenous Ride",
    "Karador, Ghost Chieftain",
    "Walking Ballista",
    "Somberwald Sage",
    "Vizier of the Menagerie",
    "Argent Sphinx",
    "Mystic Gate",
    "Karlov of the Ghost Council",
    "Miren, the Moaning Well",
    "Topiary Lecturer",
    "Champion of Lambholt",
    "Will, Scion of Peace",
    "High Tide",
    "Pyromatics",
    "Rith's Grove",
    "Momo, Friendly Flier",
    "Path of Ancestry",
    "Rain of Riches",
    "Make Disappear",
    "Vernal Fen",
    "Tropical Island",
    "Underground Sea",
    "Volcanic Island",
    "Noble Hierarch",
    "Dark Ritual",
    "Culling the Weak",
    "Blood Pet",
    "Unexpected Assistance",
    "Emry, Lurker of the Loch",
    "Nissa, Ascended Animist",
    "Wash Away",
    "Brokers Hideout",
    "Riveteers Overlook",
    "Cabaretti Courtyard",
    "Sorcerer Class",
    "Bogslither's Embrace",
    "Wild Unraveling",
    "Firdoch Core",
    "Lavaleaper",
    "Iridescent Vinelasher",
    "Orcish Lumberjack",
    "Disruptor of Currents",
    "Roaring Earth",
    "Cabal Ritual",
    "Volrath's Stronghold",
    "Crop Rotation",
    "Snuff Out",
    "Spymaster's Vault",
    "The Black Gate",
    "Escape Tunnel",
    "Invigorate",
    "Pyrrhic Strike",
    "Tifa's Limit Break",
    "Chrome Mox",
    "Mox Diamond",
    "Elvish Spirit Guide",
    "Lion's Eye Diamond",
    "Instill Energy",
    "Westvale Abbey // Ormendahl, Profane Prince",
    "Tekuthal, Inquiry Dominus",
    "Deathrite Shaman",
    "Braid of Fire",
    "Flare of Malice",
    "Scuzzback Scrounger",
    "Mina and Denn, Wildborn",
    "Wild Growth",
    "Utopia Sprawl",
    "Shimmerwilds Growth",
    "Concordant Crossroads",
    "Quirion Ranger",
    "Scryb Ranger",
    "Wirewood Symbiote",
    "Wolfwillow Haven",
    "Earthcraft",
    "Castle Garenbrig",
    "Glen Elendra Guardian",
    "Comet Storm",
    "Changeling Wayfinder",
    "Reaping Willow",
    "Flitterwing Nuisance",
    "Forbidden Orchard",
    "Three Tree City",
    "Gravecrawler",
    "Timeline Culler",
    "Herald of Leshrac",
    "Gemstone Caverns",
    "Ral, Monsoon Mage // Ral, Leyline Prodigy",
    "Urza's Incubator",
    "Haven of the Spirit Dragon",
    "Crypt of Agadeem",
    "Nesting Grounds",
    "Inkmoth Nexus",
    "Hushwood Verge",
    "Tainted Field",
    "Gaea's Cradle",
    "Thalia, Guardian of Thraben",
    "Oakhame Adversary",
    "Nogi, Draco-Zealot",
    "Klauth, Unrivaled Ancient",
    "Dragon Broodmother",
    "Cradle Clearcutter",
    "Valeria Richards, Precocious",
    "Ayara, First of Locthwain",
    "Weftstalker Ardent",
    "Liege of the Hollows",
    "Nahiri's Lithoforming",
    "Heritage Druid",
    "Lyse Hext",
    "Endurance",
    "Manglehorn",
    "Carpet of Flowers",
    "Underworld Breach",
    "Joraga Treespeaker",
    "Light Up the Stage",
    "Ashling, Rekindled // Ashling, Rimebound",
    "Bitter Triumph",
    "Cathartic Reunion",
    "Demand Answers",
    "Neheb, the Eternal",
    "Ozai, the Phoenix King",
    "Sazacap's Brew",
    // Wave A lands and rocks
    "Boros Garrison",
    "Dimir Aqueduct",
    "Izzet Boilerworks",
    "Orzhov Basilica",
    "Fortified Village",
    "Shineshadow Snarl",
    "Talisman of Conviction",
    "Talisman of Unity",
    "Temple of Silence",
    // Ral
    "Jin-Gitaxias // The Great Synthesis",
    "Pink Horror",
    "Rings of Brighthearth",
    // Wave A lands, batch 57
    "Dreamroot Cascade",
    "Stormcarved Coast",
    "Deathcap Glade",
    "Shipwreck Marsh",
    "Rockfall Vale",
    "Spirebluff Canal",
    "Grand Coliseum",
    "Scattered Groves",
    "Raugrin Triome",
    "Indatha Triome",
    // Wave A, batch 58
    "Spara's Headquarters",
    "Xander's Lounge",
    "Leaden Myr",
    "Copper Myr",
    "Great Forest Druid",
    "Magus of the Coffers",
    "Magus of the Library",
    "Bedevil",
    "Vindicate",
    // Wave A, batch 59
    "Fabricate",
    "Beseech the Queen",
    "Sylvan Scrying",
    "Circuitous Route",
    "Open the Gates",
    // Wave A, batch 60
    "Gyre Sage",
    "Tender Wildguide",
    "Eldrazi Monument",
    "Forsaken Monument",
    "Glistening Sphere",
    "Argoth, Sanctum of Nature",
    "Thran Portal",
    // New pool
    "Ragavan, Nimble Pilferer",
    // Selvala, Heart of the Wilds (RuricMo)
    "Blighted Woodland",
    "Ghost Quarter",
    "Voyaging Satyr",
    "Krosan Restorer",
    // Saskia the Unyielding (RuricMo)
    "Windbrisk Heights",
    "Blade of Selves",
    // Kokusho, the Evening Star (Grande)
    "Vampiric Rites",
    "Strands of Night",
    "Soldevi Adnate",
    "Illuminor Szeras",
    "Nirkana Revenant",
    "Caged Sun",
    "Gauntlet of Power",
    "Extraplanar Lens",
    "Yawgmoth's Will",
    // Chulane, Teller of Tales (Adam)
    "Farhaven Elf",
    "Sylvan Ranger",
    "Uro, Titan of Nature's Wrath",
    "Illusionist's Bracers",
    // Zhulodok, Void Gorger (Adam)
    "Emrakul, the World Anew",
    // Kynaios and Tiro of Meletis (Adam)
    "Electrodominance",
    "Vedalken Orrery",
    "Whispersilk Cloak",
    // Muldrotha, the Gravetide (Adam)
    "Springleaf Drum",
    "Lofty Dreams",
    "Prismatic Undercurrents",
    "Lys Alana Dignitary",
    "Wistfulness",
    "Dawnhand Dissident",
];
