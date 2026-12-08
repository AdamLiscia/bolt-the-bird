//! pool-grow round 10, lane PA: the cards grown into the CMD pool in round 10
//! (assets/CMD_oracle_ext.json; grow_rounds.json[9]). Tests: tests/pg_grow_r10_pa.rs. Engine
//! pieces: bolt-core/src/game/lp_pa.rs (`LpPaEffect`, `LpPaState`).
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPaEffect;

fn lane(e: LpPaEffect) -> Effect {
    Effect::LaneLpPa(e)
}

const NOTHING: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    ..Filter::ANY
};
const PERMANENT: Filter = Filter {
    any_permanent: true,
    ..NOTHING
};
const NONLAND_PERMANENT: Filter = Filter {
    controller: Controller::Any,
    ..OPP_NONLAND
};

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

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Bond Beetle" => s(&["When this creature enters, put a +1/+1 counter on target creature."], |d, _| {
            on(d, When::Enters, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
        }),
        "Coruscation Mage" => s(
            &["Offspring {2}", "Whenever you cast a noncreature spell, this creature deals 1 damage to each opponent."],
            |d, _| {
                d.offspring = ManaCost::parse("{2}");
                on(d, When::YouCastNoncreature, vec![], vec![damage(1, Recipient::EachOpponent)]);
            },
        ),
        "Goblin Electromancer" => s(&["Instant and sorcery spells you cast cost {1} less to cast."], |d, _| {
            d.mana_ext.instant_sorcery_discount = 1;
        }),
        "Stormcatch Mentor" => s(
            &["Prowess", "Instant and sorcery spells you cast cost {1} less to cast."],
            |d, _| {
                prowess(d);
                d.mana_ext.instant_sorcery_discount = 1;
            },
        ),
        "Guttersnipe" => s(
            &["Whenever you cast an instant or sorcery spell, this creature deals 2 damage to each opponent."],
            |d, _| on(d, When::YouCastInstantOrSorcery, vec![], vec![damage(2, Recipient::EachOpponent)]),
        ),
        "Talrand, Sky Summoner" => s(
            &["Whenever you cast an instant or sorcery spell, create a 2/2 blue Drake creature token with flying."],
            |d, t| {
                let drake = Effect::CreateToken { who: Who::You, def: t.drake, n: 1 };
                on(d, When::YouCastInstantOrSorcery, vec![], vec![drake]);
            },
        ),
        "Monastery Mentor" => s(
            &["Prowess", "Whenever you cast a noncreature spell, create a 1/1 white Monk creature token with prowess."],
            |d, t| {
                prowess(d);
                on(d, When::YouCastNoncreature, vec![], vec![Effect::CreateToken { who: Who::You, def: t.monk, n: 1 }]);
            },
        ),
        "Thought Scour" => s(&["Target player mills two cards.", "Draw a card."], |d, _| {
            spell(d, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 2 }, draw(1)]);
        }),
        "Treasure Cruise" => s(&["Delve", "Draw three cards."], |d, _| {
            d.mana_ext.delve = true;
            spell(d, vec![], vec![draw(3)]);
        }),
        "Brainstone" => s(
            &["{2}, {T}, Sacrifice this artifact: Draw three cards, then put two cards from your hand on top of your library in any order."],
            |d, _| {
                let n = activated(d, "{2}", true, vec![], vec![Effect::DrawThenPutBack { draw: 3, back: 2 }]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Universal Solvent" => s(&["{7}, {T}, Sacrifice this artifact: Destroy target permanent."], |d, _| {
            let n = activated(d, "{7}", true, vec![PERMANENT], vec![Effect::Destroy(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Impulse" => s(
            &["Look at the top four cards of your library. Put one of them into your hand and the rest on the bottom of your library in any order."],
            |d, _| {
                let look = Effect::LookAtTop { n: 4, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: LookRest::BottomAnyOrderTakeOne };
                spell(d, vec![], vec![look]);
            },
        ),
        "Repeal" => s(&["Return target nonland permanent with mana value X to its owner's hand.", "Draw a card."], |d, _| {
            let f = Filter { mana_value_is_x: true, ..NONLAND_PERMANENT };
            spell(d, vec![f], vec![Effect::Bounce(0), draw(1)]);
        }),
        "Blue Sun's Zenith" => s(
            &["Target player draws X cards. Shuffle Blue Sun's Zenith into its owner's library."],
            |d, _| {
                spell(d, vec![Filter::PLAYER], vec![Effect::DrawXTarget(0)]);
                d.shuffle_on_resolve = true;
            },
        ),
        "Fiery Islet" => s(&["{T}, Pay 1 life: Add {U} or {R}.", "{1}, {T}, Sacrifice this land: Draw a card."], |d, _| {
            let n = activated(d, "", true, vec![], vec![Effect::AddManaEither(Color::Blue, Color::Red)]);
            d.activated[n].life = 1;
            let n = activated(d, "{1}", true, vec![], vec![draw(1)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Riverglide Pathway // Lavaglide Pathway" => s(&["{T}: Add {U}.", "Back: {T}: Add {R}."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Blue]));
            d.modal_back = true;
            d.back.as_mut().expect("Lavaglide Pathway").mana = Some(ManaSource::of(&[Color::Red]));
        }),
        "Mystical Dispute" => s(
            &["This spell costs {2} less to cast if it targets a blue spell.", "Counter target spell unless its controller pays {3}."],
            |d, _| {
                spell(d, vec![SPELL], vec![Effect::CounterUnlessPays(0, 3, 3)]);
                d.reduction = Some(Reduction::LpPaIfTargetsBlueSpell(2));
            },
        ),
        "Magic Damper" => s(
            &["Target creature you control gets +1/+1 and gains hexproof until end of turn. Untap it."],
            |d, _| {
                let e = vec![
                    Effect::Pump { slot: 0, power: 1, toughness: 1 },
                    Effect::Grant { slot: 0, keywords: Keywords::HEXPROOF },
                    Effect::UntapTarget(0),
                ];
                spell(d, vec![YOUR_CREATURE], e);
            },
        ),
        "Temur Battle Rage" => s(
            &[
                "Target creature gains double strike until end of turn.",
                "Ferocious — That creature also gains trample until end of turn if you control a creature with power 4 or greater.",
            ],
            |d, _| {
                let e = vec![
                    Effect::Grant { slot: 0, keywords: Keywords::DOUBLE_STRIKE },
                    lane(LpPaEffect::GrantIfControlPowerAtLeast { slot: 0, power: 4, keywords: Keywords::TRAMPLE }),
                ];
                spell(d, vec![CREATURE], e);
            },
        ),
        "Enigma Drake" => s(
            &["Enigma Drake's power is equal to the number of instant and sorcery cards in your graveyard."],
            |d, _| instants_and_sorceries_power(d),
        ),
        "Haughty Djinn" => s(
            &[
                "Haughty Djinn's power is equal to the number of instant and sorcery cards in your graveyard.",
                "Instant and sorcery spells you cast cost {1} less to cast.",
            ],
            |d, _| {
                instants_and_sorceries_power(d);
                d.mana_ext.instant_sorcery_discount = 1;
            },
        ),
        "Thran Quarry" => s(
            &["At the beginning of the end step, if you control no creatures, sacrifice this land.", "{T}: Add one mana of any color."],
            |d, _| {
                let none = Condition::LpPaControlNoCreatures;
                conditional(d, When::EndStep { your_turn_only: false }, none, vec![], vec![Effect::SacrificeSource]);
                d.mana = Some(ManaSource::of(&Color::ALL));
            },
        ),
        "Sokenzan, Crucible of Defiance" => s(
            &[
                "{T}: Add {R}.",
                "Channel — {3}{R}, Discard this card: Create two 1/1 colorless Spirit creature tokens. They gain haste until end of turn. This ability costs {1} less to activate for each legendary creature you control.",
            ],
            |d, t| {
                d.mana = Some(ManaSource::of(&[Color::Red]));
                let e = lane(LpPaEffect::TokensWithHasteEot { def: t.spirit_colorless, n: 2 });
                let n = activated(d, "{3}{R}", false, vec![], vec![e]);
                d.activated[n].from_hand_discard = true;
                d.activated[n].less_per_legendary_creature = true;
            },
        ),
        "Tolarian Winds" => s(&["Discard all the cards in your hand, then draw that many cards."], |d, _| {
            spell(d, vec![], vec![lane(LpPaEffect::HandAwayDrawThatMany { shuffle: false, each: false })]);
        }),
        "Whirlpool Rider" => s(
            &["When this creature enters, shuffle the cards from your hand into your library, then draw that many cards."],
            |d, _| on(d, When::Enters, vec![], vec![lane(LpPaEffect::HandAwayDrawThatMany { shuffle: true, each: false })]),
        ),
        "Whirlpool Warrior" => s(
            &[
                "When this creature enters, shuffle the cards from your hand into your library, then draw that many cards.",
                "{R}, Sacrifice this creature: Each player shuffles the cards from their hand into their library, then draws that many cards.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![lane(LpPaEffect::HandAwayDrawThatMany { shuffle: true, each: false })]);
                let n = activated(d, "{R}", false, vec![], vec![lane(LpPaEffect::HandAwayDrawThatMany { shuffle: true, each: true })]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Stock Up" => s(
            &["Look at the top five cards of your library. Put two of them into your hand and the rest on the bottom of your library in any order."],
            |d, _| {
                let look = Effect::LookAtTop { n: 5, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: LookRest::LpPaBottomTakeTwo };
                spell(d, vec![], vec![look]);
            },
        ),
        "Pieces of the Puzzle" => s(
            &["Reveal the top five cards of your library. Put up to two instant and/or sorcery cards from among them into your hand and the rest into your graveyard."],
            |d, _| {
                let look = Effect::LookAtTop { n: 5, pick: Pick::InstantOrSorcery, chosen_to: LookTo::Hand, rest_to: LookRest::LpPaGraveyardUpToTwo };
                spell(d, vec![], vec![look]);
            },
        ),
        "Kiri-Onna" => s(
            &[
                "When this creature enters, return target creature to its owner's hand.",
                "Whenever you cast a Spirit or Arcane spell, you may return this creature to its owner's hand.",
            ],
            |d, _| {
                on(d, When::Enters, vec![CREATURE], vec![Effect::Bounce(0)]);
                may(d, When::YouCastSubtype("Spirit"), vec![], vec![Effect::BounceSelf]);
                may(d, When::YouCastSubtype("Arcane"), vec![], vec![Effect::BounceSelf]);
            },
        ),
        _ => None,
    }
}

/// "~'s power is equal to the number of instant and sorcery cards in your graveyard." (CR 604.3)
fn instants_and_sorceries_power(d: &mut CardDef) {
    static_on(d, Scope::This, false, Keywords::NONE);
    let s = d.statics.last_mut().expect("just added");
    (s.power, s.scale) = (1, Some(Scale::LpPaInstantSorceryInYourGraveyard));
}

/// The round-10 cards lane PA scripts (`every_round_ten_card_of_lane_pa_is_supported`).
pub const PG_GROW_R10_PA_SCRIPTED: &[&str] = &[
    "Bond Beetle",
    "Coruscation Mage",
    "Goblin Electromancer",
    "Stormcatch Mentor",
    "Guttersnipe",
    "Talrand, Sky Summoner",
    "Monastery Mentor",
    "Thought Scour",
    "Treasure Cruise",
    "Brainstone",
    "Universal Solvent",
    "Impulse",
    "Repeal",
    "Blue Sun's Zenith",
    "Fiery Islet",
    "Riverglide Pathway // Lavaglide Pathway",
    "Mystical Dispute",
    "Magic Damper",
    "Temur Battle Rage",
    "Enigma Drake",
    "Haughty Djinn",
    "Thran Quarry",
    "Sokenzan, Crucible of Defiance",
    "Tolarian Winds",
    "Whirlpool Rider",
    "Whirlpool Warrior",
    "Stock Up",
    "Pieces of the Puzzle",
    "Kiri-Onna",
];
