//! Playgroup decks (Nerd Leagues), lane D3 (the desktop): the cards for the deck in handoff/lanes/d3.json. Conventions:
//! docs/lane-brief.md. Card text: assets/PG_oracle.json (in the CMD pool). Tests: tests/pg_d3.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::MpPbEffect;
use bolt_core::SubsystemEffect;

/// "target permanent": any permanent, lands included.
const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

/// "target nonland permanent": anyone's.
const NONLAND_PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    nonland_permanents: true,
    ..Filter::ANY
};

/// "{T}: Add {A} or {B}." (or more colors).
fn lands_mana(d: &mut CardDef, colors: &[Color]) {
    d.mana = Some(ManaSource::of(colors));
}

/// A static that changes nothing by itself (a base for `..`, or to make its card a static source).
fn neutral_static() -> Static {
    Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope: Scope::This,
        your_turn_only: false,
        condition: None,
        power: 0,
        toughness: 0,
        keywords: Keywords::NONE,
        set_colors: None,
        becomes_land: false,
    }
}

/// A manland's "{cost}: This land becomes a P/T [colors] [types] [artifact] creature [with
/// keywords] until end of turn. It's still a land."
fn manland(
    power: i32,
    toughness: i32,
    subtypes: &'static [&'static str],
    keywords: Keywords,
    colors: Option<[bool; 5]>,
    artifact: bool,
) -> Effect {
    Effect::BecomeCreatureUntilEotWith {
        power,
        toughness,
        subtypes,
        keywords,
        colors,
        artifact,
        all_creature_types: false,
    }
}

/// "{T}: Add {C}."
fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

/// "Cycling {cost}": "{cost}, Discard this card: Draw a card." from your hand.
fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
}

/// "{cost}, {T}: Add" two mana: the first `a`, the second `b` (Signets, Darkwater Catacombs).
fn two_mana(d: &mut CardDef, cost: &str, a: Color, b: Color) {
    d.paid_mana = Some((
        ManaCost::parse(cost).expect("a mana cost"),
        [ManaSource::of(&[a]), ManaSource::of(&[b])],
    ));
}

/// "{T}: Draw a card, then discard a card." (the loot creatures)
fn looter(d: &mut CardDef) {
    activated(d, "", true, vec![], vec![draw(1), discard(1)]);
}

/// A Triome: "This land enters tapped." / "Cycling {3}", tapping for its three basic land types' colors.
fn triome(d: &mut CardDef, colors: &[Color]) {
    d.enters_tapped = true;
    lands_mana(d, colors);
    cycling(d, "{3}");
}

/// A Talisman: "{T}: Add {C}." and "{T}: Add {A} or {B}. This artifact deals 1 damage to you."
fn talisman(d: &mut CardDef, a: Color, b: Color) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::of(&[a, b])
    });
    d.pain_colored = true;
}

/// "Each player draws a card." (the active player first: CR 101.4)
fn each_player_draws() -> Vec<Effect> {
    vec![
        Effect::Draw {
            who: Who::ActivePlayer,
            n: 1,
        },
        Effect::Draw {
            who: Who::NonActivePlayers,
            n: 1,
        },
    ]
}

const LOOT: &str = "{T}: Draw a card, then discard a card.";

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Sefris of the Hidden Ways (Spr3adsh33t) ----
        "Isolated Chapel" => s(
            &["This land enters tapped unless you control a Plains or a Swamp.", "{T}: Add {W} or {B}."],
            |d, _| {
                d.enters_tapped_unless = Some(["Plains", "Swamp"]);
                lands_mana(d, &[Color::White, Color::Black]);
            },
        ),
        "Dimir Signet" => s(&["{1}, {T}: Add {U}{B}."], |d, _| two_mana(d, "{1}", Color::Blue, Color::Black)),
        "Orzhov Signet" => s(&["{1}, {T}: Add {W}{B}."], |d, _| two_mana(d, "{1}", Color::White, Color::Black)),
        "Raffine's Tower" => s(&["This land enters tapped.", "Cycling {3}"], |d, _| {
            d.enters_tapped = true;
            lands_mana(d, &[Color::White, Color::Blue, Color::Black]);
            cycling(d, "{3}");
        }),
        "Counterspell" => s(&["Counter target spell."], |d, _| spell(d, vec![SPELL], vec![Effect::Counter(0)])),
        "Entomb" => s(
            &["Search your library for a card, put that card into your graveyard, then shuffle."],
            |d, _| spell(d, vec![], vec![search(SearchFor::Any, SearchTo::Graveyard)]),
        ),
        "Buried Alive" => s(
            &["Search your library for up to three creature cards, put them into your graveyard, then shuffle."],
            |d, _| {
                // Any creature card: mana value 0 or more. The search may stop early ("up to").
                let what = SearchFor::CreatureMvAtLeast(0);
                spell(d, vec![], vec![Effect::Search { what, to: SearchTo::Graveyard, n: 3, kicked_n: None }]);
            },
        ),
        "Darkwater Catacombs" => s(&["{1}, {T}: Add {U}{B}."], |d, _| two_mana(d, "{1}", Color::Blue, Color::Black)),
        "Geier Reach Sanitarium" => s(
            &["{T}: Add {C}.", "{2}, {T}: Each player draws a card, then discards a card."],
            |d, _| {
                colorless(d);
                activated(
                    d,
                    "{2}",
                    true,
                    vec![],
                    // "Each player ... discards": choices in APNAP order, the active player first
                    // (CR 101.4), which isn't its controller when it's activated on an opponent's turn.
                    vec![
                        Effect::Draw { who: Who::ActivePlayer, n: 1 },
                        Effect::Draw { who: Who::NonActivePlayers, n: 1 },
                        Effect::Discard { who: Who::ActivePlayer, n: 1 },
                        Effect::Discard { who: Who::NonActivePlayers, n: 1 },
                    ],
                );
            },
        ),
        "Razaketh, the Foulblooded" => s(
            &["Pay 2 life, Sacrifice another creature: Search your library for a card, put that card into your hand, then shuffle."],
            |d, _| {
                let n = activated(d, "", false, vec![], vec![search(SearchFor::Any, SearchTo::Hand)]);
                d.activated[n].life = 2;
                d.activated[n].sacrifice_other_creature = true;
            },
        ),
        "Ashen Rider" => s(&["When this creature enters or dies, exile target permanent."], |d, _| {
            let any = Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, ..Filter::ANY };
            on(d, When::Enters, vec![any], vec![Effect::Exile(0)]);
            on(d, When::Dies, vec![any], vec![Effect::Exile(0)]);
        }),
        "Arcane Sanctum" => s(&["This land enters tapped.", "{T}: Add {W}, {U}, or {B}."], |d, _| {
            d.enters_tapped = true;
            lands_mana(d, &[Color::White, Color::Blue, Color::Black]);
        }),
        "Cavalier of Night" => s(
            &[
                "When this creature enters, you may sacrifice another creature. When you do, destroy target creature an opponent controls.",
                "When this creature dies, return target creature card with mana value 3 or less from your graveyard to the battlefield.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::MaySacrificeAnother, Effect::Reflexive(1)]);
                on(d, When::Never, vec![OPP_CREATURE], vec![Effect::Destroy(0)]); // trigger 1: "when you do"
                let card = Filter { max_mana_value: Some(3), ..graveyard_cards(true, Controller::You) };
                on(d, When::Dies, vec![card], vec![Effect::Reanimate(0)]);
            },
        ),
        "Choked Estuary" => s(
            &[
                "As this land enters, you may reveal an Island or Swamp card from your hand. If you don't, this land enters tapped.",
                "{T}: Add {U} or {B}.",
            ],
            |d, _| {
                d.enters_tapped_unless_reveal = Some(["Island", "Swamp"]);
                lands_mana(d, &[Color::Blue, Color::Black]);
            },
        ),
        "Darkslick Shores" => s(
            &["This land enters tapped unless you control two or fewer other lands.", "{T}: Add {U} or {B}."],
            |d, _| {
                d.enters_tapped_unless_at_most_lands = Some(2);
                lands_mana(d, &[Color::Blue, Color::Black]);
            },
        ),
        "Merfolk Looter" => s(&[LOOT], |d, _| looter(d)),
        "Thought Courier" => s(&[LOOT], |d, _| looter(d)),
        "Port Town" => s(
            &[
                "As this land enters, you may reveal a Plains or Island card from your hand. If you don't, this land enters tapped.",
                "{T}: Add {W} or {U}.",
            ],
            |d, _| {
                d.enters_tapped_unless_reveal = Some(["Plains", "Island"]);
                lands_mana(d, &[Color::White, Color::Blue]);
            },
        ),
        "Vile Entomber" => s(
            &["When this creature enters, search your library for a card, put that card into your graveyard, then shuffle."],
            |d, _| on(d, When::Enters, vec![], vec![search(SearchFor::Any, SearchTo::Graveyard)]),
        ),
        // ---- Najeela, the Blade-Blossom (Time) ----
        "Flooded Strand" => s(
            &["{T}, Pay 1 life, Sacrifice this land: Search your library for a Plains or Island card, put it onto the battlefield, then shuffle."],
            |d, _| fetch_land(d, &["Plains", "Island"]),
        ),
        "Hallowed Fountain" => s(
            &["As this land enters, you may pay 2 life. If you don't, it enters tapped."],
            |d, _| {
                d.shock_land = true;
                lands_mana(d, &[Color::White, Color::Blue]);
            },
        ),
        "Ziatora's Proving Ground" => s(&["This land enters tapped.", "Cycling {3}"], |d, _| {
            triome(d, &[Color::Black, Color::Red, Color::Green])
        }),
        "Ketria Triome" => s(&["This land enters tapped.", "Cycling {3}"], |d, _| {
            triome(d, &[Color::Blue, Color::Red, Color::Green])
        }),
        "Savai Triome" => s(&["This land enters tapped.", "Cycling {3}"], |d, _| {
            triome(d, &[Color::White, Color::Black, Color::Red])
        }),
        "Selesnya Signet" => s(&["{1}, {T}: Add {G}{W}."], |d, _| two_mana(d, "{1}", Color::Green, Color::White)),
        "Boros Charm" => s(
            &[
                "Choose one —",
                "• Boros Charm deals 4 damage to target player or planeswalker.",
                "• Permanents you control gain indestructible until end of turn.",
                "• Target creature gains double strike until end of turn.",
            ],
            |d, _| {
                let player_or_pw = Filter { creatures: false, ..Filter::ANY };
                modes(
                    d,
                    vec![
                        Ability::new(vec![player_or_pw], vec![damage(4, Recipient::Target(0))]),
                        Ability::new(vec![], vec![Effect::GrantAllPermanentsYouControl(Keywords::INDESTRUCTIBLE)]),
                        Ability::new(vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::DOUBLE_STRIKE }]),
                    ],
                )
            },
        ),
        "Brainstorm" => s(
            &["Draw three cards, then put two cards from your hand on top of your library in any order."],
            |d, _| spell(d, vec![], vec![Effect::DrawThenPutBack { draw: 3, back: 2 }]),
        ),
        "Edric, Spymaster of Trest" => s(
            &["Whenever a creature deals combat damage to one of your opponents, its controller may draw a card."],
            |d, _| {
                // 1v1: only your creatures deal combat damage to your opponent, so "its controller" is you.
                may(d, When::YourCreatureDealsCombatDamageToPlayer, vec![], vec![draw(1)]);
                // More than two players: another player's creature hitting one of your opponents;
                // its controller may draw (game/mp_pb.rs).
                let theirs = Effect::MpPb(MpPbEffect::ExtraControllerMayDraw);
                on(d, When::MpPbOtherCreatureHitsYourOpponent, vec![], vec![theirs]);
            },
        ),
        "Opt" => s(&["Scry 1.", "Draw a card."], |d, _| spell(d, vec![], vec![Effect::Scry { n: 1 }, draw(1)])),
        "Talisman of Dominance" => s(
            &["{T}: Add {C}.", "{T}: Add {U} or {B}. This artifact deals 1 damage to you."],
            |d, _| talisman(d, Color::Blue, Color::Black),
        ),
        "Talisman of Curiosity" => s(
            &["{T}: Add {C}.", "{T}: Add {G} or {U}. This artifact deals 1 damage to you."],
            |d, _| talisman(d, Color::Green, Color::Blue),
        ),
        "Fleshbag Marauder" => s(
            &["When this creature enters, each player sacrifices a creature of their choice."],
            |d, _| {
                on(
                    d,
                    When::Enters,
                    vec![],
                    // APNAP (CR 101.4): the active player chooses first (flashed in or blinked
                    // on an opponent's turn, that isn't its controller).
                    vec![
                        Effect::SacrificeCreatures { who: Who::ActivePlayer, n: 1 },
                        Effect::SacrificeCreatures { who: Who::NonActivePlayers, n: 1 },
                    ],
                )
            },
        ),
        "Growth Spiral" => s(
            &["Draw a card. You may put a land card from your hand onto the battlefield."],
            |d, _| spell(d, vec![], vec![draw(1), Effect::MayLandFromHand]),
        ),
        "Preordain" => s(&["Scry 2, then draw a card."], |d, _| spell(d, vec![], vec![Effect::Scry { n: 2 }, draw(1)])),
        "City of Death" => s(
            &[
                "I — Create a Treasure token.",
                "II, III, IV, V, VI — Create a token that's a copy of target non-Saga token you control.",
            ],
            |d, t| {
                chapter(d, 1, Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]));
                let token = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    any_permanent: true,
                    tokens_only: true,
                    not_subtype: Some("Saga"),
                    controller: Controller::You,
                    ..Filter::ANY
                };
                let copy = Effect::CopyToken { slot: Some(0), haste_and_sacrifice: false, extra_subtype: None };
                for n in 2..=6 {
                    chapter(d, n, Ability::new(vec![token], vec![copy]));
                }
            },
        ),
        "Sylvan Caryatid" => s(&["{T}: Add one mana of any color."], |d, _| lands_mana(d, &Color::ALL)),
        // ---- Sheoldred, the Apocalypse (Spr3adsh33t) ----
        "Decanter of Endless Water" => s(
            &["You have no maximum hand size.", "{T}: Add one mana of any color."],
            |d, _| {
                d.no_max_hand_size = true;
                lands_mana(d, &Color::ALL);
            },
        ),
        "Temple Bell" => s(&["{T}: Each player draws a card."], |d, _| {
            activated(d, "", true, vec![], each_player_draws());
        }),
        "Charcoal Diamond" => s(&["This artifact enters tapped.", "{T}: Add {B}."], |d, _| {
            d.enters_tapped = true;
            lands_mana(d, &[Color::Black]);
        }),
        "Fate Unraveler" => s(
            &["Whenever an opponent draws a card, this creature deals 1 damage to that player."],
            |d, _| {
                on(d, When::OpponentDraws, vec![], vec![damage(1, Recipient::EachOpponent)]);
                d.mp_pb.that_player = true; // "that player": the opponent who drew
            },
        ),
        "Underworld Dreams" => s(
            &["Whenever an opponent draws a card, this enchantment deals 1 damage to that player."],
            |d, _| {
                on(d, When::OpponentDraws, vec![], vec![damage(1, Recipient::EachOpponent)]);
                d.mp_pb.that_player = true; // "that player": the opponent who drew
            },
        ),
        "Font of Mythos" => s(
            &["At the beginning of each player's draw step, that player draws two additional cards."],
            |d, _| on(d, When::EachDrawStep, vec![], vec![Effect::ActivePlayerDraws(2)]),
        ),
        "Greed" => s(&["{B}, Pay 2 life: Draw a card."], |d, _| {
            let n = activated(d, "{B}", false, vec![], vec![draw(1)]);
            d.activated[n].life = 2;
        }),
        "Infernal Grasp" => s(&["Destroy target creature. You lose 2 life."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Destroy(0), Effect::LoseLife { who: Who::You, n: 2 }])
        }),
        "Liliana's Caress" => s(&["Whenever an opponent discards a card, that player loses 2 life."], |d, _| {
            // Slot 0 is the discarded card (not a target); "that player" is the one opponent.
            let that = Filter { triggering: true, ..graveyard_cards(false, Controller::Any) };
            on(d, When::OpponentDiscards, vec![that], vec![Effect::LoseLife { who: Who::EachOpponent, n: 2 }]);
            d.mp_pb.that_player = true; // more than two players: the opponent who discarded
        }),
        "Master of the Feast" => s(&["At the beginning of your upkeep, each opponent draws a card."], |d, _| {
            on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Draw { who: Who::EachOpponent, n: 1 }])
        }),
        "Mikokoro, Center of the Sea" => s(&["{T}: Add {C}.", "{2}, {T}: Each player draws a card."], |d, _| {
            colorless(d);
            activated(d, "{2}", true, vec![], each_player_draws());
        }),
        "Bloodthirsty Aerialist" => s(&["Whenever you gain life, put a +1/+1 counter on this creature."], |d, _| {
            on(d, When::YouGainLife, vec![], vec![Effect::CountersSelf { n: 1 }])
        }),
        "Epicure of Blood" => s(&["Whenever you gain life, each opponent loses 1 life."], |d, _| {
            on(d, When::YouGainLife, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }])
        }),
        "Gixian Puppeteer" => s(
            &[
                "Whenever you draw your second card each turn, each opponent loses 2 life and you gain 2 life.",
                "When this creature dies, return another target creature card with mana value 3 or less from your graveyard to the battlefield.",
            ],
            |d, _| {
                on(
                    d,
                    When::YouDrawSecond,
                    vec![],
                    vec![Effect::LoseLife { who: Who::EachOpponent, n: 2 }, Effect::GainLife { who: Who::You, n: 2 }],
                );
                let card = Filter { other: true, max_mana_value: Some(3), ..graveyard_cards(true, Controller::You) };
                on(d, When::Dies, vec![card], vec![Effect::Reanimate(0)]);
            },
        ),
        "Ob Nixilis, the Hate-Twisted" => s(
            &[
                "Whenever an opponent draws a card, Ob Nixilis deals 1 damage to that player.",
                "−2: Destroy target creature. Its controller draws two cards.",
            ],
            |d, _| {
                on(d, When::OpponentDraws, vec![], vec![damage(1, Recipient::EachOpponent)]);
                d.mp_pb.that_player = true; // "that player": the opponent who drew
                loyalty(
                    d,
                    -2,
                    Ability::new(vec![CREATURE], vec![Effect::Destroy(0), Effect::Draw { who: Who::ControllerOf(0), n: 2 }]),
                );
            },
        ),
        // ---- Animar, Soul of Elements (Adam) ----
        "Consecrated Sphinx" => s(&["Whenever an opponent draws a card, you may draw two cards."], |d, _| {
            may(d, When::OpponentDraws, vec![], vec![draw(2)])
        }),
        "Fierce Guardianship" => s(
            &[
                "If you control a commander, you may cast this spell without paying its mana cost.",
                "Counter target noncreature spell.",
            ],
            |d, _| {
                d.alt_cost = Some((ManaCost::default(), 0));
                d.alt_cost_needs_commander = true;
                spell(d, vec![Filter { spell_creature: Some(false), ..SPELL }], vec![Effect::Counter(0)]);
            },
        ),
        "Steam Vents" => s(
            &["As this land enters, you may pay 2 life. If you don't, it enters tapped."],
            |d, _| {
                d.shock_land = true;
                lands_mana(d, &[Color::Blue, Color::Red]);
            },
        ),
        "Arbor Elf" => s(&["{T}: Untap target Forest."], |d, _| {
            let forest = Filter {
                players: false,
                creatures: false,
                planeswalkers: false,
                any_permanent: true,
                subtype: Some("Forest"),
                ..Filter::ANY
            };
            activated(d, "", true, vec![forest], vec![Effect::UntapTarget(0)]);
        }),
        "Peregrine Drake" => s(&["When this creature enters, untap up to five lands."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::UntapLands(5)])
        }),
        "Cloud of Faeries" => s(&["When this creature enters, untap up to two lands.", "Cycling {2}"], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::UntapLands(2)]);
            cycling(d, "{2}");
        }),
        "Ancient Ziggurat" => s(
            &["{T}: Add one mana of any color. Spend this mana only to cast a creature spell."],
            |d, _| {
                lands_mana(d, &Color::ALL);
                d.mana_only_for_creatures = true;
            },
        ),
        "Beastcaller Savant" => s(
            &["{T}: Add one mana of any color. Spend this mana only to cast a creature spell."],
            |d, _| {
                lands_mana(d, &Color::ALL);
                d.mana_only_for_creatures = true;
            },
        ),
        "Elvish Visionary" => s(&["When this creature enters, draw a card."], |d, _| {
            on(d, When::Enters, vec![], vec![draw(1)])
        }),
        "Pestermite" => s(&["When this creature enters, you may tap or untap target permanent."], |d, _| {
            let any = Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, ..Filter::ANY };
            may(d, When::Enters, vec![any], vec![Effect::TapOrUntap(0)]);
        }),
        "Shared Summons" => s(
            &["Search your library for up to two creature cards with different names, reveal them, put them into your hand, then shuffle."],
            |d, _| {
                // A singleton deck: every creature card in it has a different name already.
                let what = SearchFor::CreatureMvAtLeast(0);
                spell(d, vec![], vec![Effect::Search { what, to: SearchTo::Hand, n: 2, kicked_n: None }]);
            },
        ),
        "Soul of the Harvest" => s(
            &["Whenever another nontoken creature you control enters, you may draw a card."],
            |d, _| {
                let that = Filter { triggering: true, ..CREATURE };
                may(d, When::AnotherNontokenCreatureYouControlEnters, vec![that], vec![draw(1)]);
            },
        ),
        // ---- Atraxa, Praetors' Voice (Adam) ----
        "Gavony Township" => s(
            &["{T}: Add {C}.", "{2}{G}{W}, {T}: Put a +1/+1 counter on each creature you control."],
            |d, _| {
                colorless(d);
                activated(d, "{2}{G}{W}", true, vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }]);
            },
        ),
        // ---- Lonis, Cryptozoologist (Spr3adsh33t) ----
        "Adrix and Nev, Twincasters" => s(
            &[
                "Ward {2}",
                "If one or more tokens would be created under your control, twice that many of those tokens are created instead.",
            ],
            |d, _| {
                d.ward = ManaCost::parse("{2}");
                d.doubles_tokens = true;
            },
        ),
        "Displace" => s(
            &["Exile up to two target creatures you control, then return those cards to the battlefield under their owner's control."],
            |d, _| d.spell = Some(up_to(vec![YOUR_CREATURE, YOUR_CREATURE], vec![Effect::BlinkSlotToOwner(0), Effect::BlinkSlotToOwner(1)])),
        ),
        "Ghostly Flicker" => s(
            &["Exile two target artifacts, creatures, and/or lands you control, then return those cards to the battlefield under your control."],
            |d, _| {
                let yours = Filter {
                    players: false,
                    planeswalkers: false,
                    artifacts: true,
                    lands: true,
                    controller: Controller::You,
                    ..Filter::ANY
                };
                spell(d, vec![yours, yours], vec![Effect::BlinkSlot(0), Effect::BlinkSlot(1)]);
            },
        ),
        "Blur" => s(
            &[
                "Exile target creature you control, then return that card to the battlefield under its owner's control.",
                "Draw a card.",
            ],
            |d, _| spell(d, vec![YOUR_CREATURE], vec![Effect::BlinkSlotToOwner(0), draw(1)]),
        ),
        "Botanical Sanctum" => s(
            &["This land enters tapped unless you control two or fewer other lands.", "{T}: Add {G} or {U}."],
            |d, _| {
                d.enters_tapped_unless_at_most_lands = Some(2);
                lands_mana(d, &[Color::Green, Color::Blue]);
            },
        ),
        "Vineglimmer Snarl" => s(
            &[
                "As this land enters, you may reveal a Forest or Island card from your hand. If you don't, this land enters tapped.",
                "{T}: Add {G} or {U}.",
            ],
            |d, _| {
                d.enters_tapped_unless_reveal = Some(["Forest", "Island"]);
                lands_mana(d, &[Color::Green, Color::Blue]);
            },
        ),
        "Simic Cluestone" => s(&["{T}: Add {G} or {U}.", "{G}{U}, {T}, Sacrifice this artifact: Draw a card."], |d, _| {
            lands_mana(d, &[Color::Green, Color::Blue]);
            let n = activated(d, "{G}{U}", true, vec![], vec![draw(1)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Shrieking Drake" => s(&["When this creature enters, return a creature you control to its owner's hand."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::ReturnCreatureYouControl])
        }),
        "Kiora's Follower" => s(&["{T}: Untap another target permanent."], |d, _| {
            let another = Filter {
                players: false,
                creatures: false,
                planeswalkers: false,
                any_permanent: true,
                other: true,
                ..Filter::ANY
            };
            activated(d, "", true, vec![another], vec![Effect::UntapTarget(0)]);
        }),
        "Thassa, Deep-Dwelling" => s(
            &[
                "As long as your devotion to blue is less than five, Thassa isn't a creature.",
                "At the beginning of your end step, exile up to one other target creature you control, then return that card to the battlefield under your control.",
                "{3}{U}: Tap another target creature.",
            ],
            |d, _| {
                d.creature_unless_devotion = Some(([false, true, false, false, false], 5));
                let other = Filter { other: true, ..YOUR_CREATURE };
                d.triggers.push(Trigger {
                    when: When::EndStep { your_turn_only: true },
                    ability: up_to(vec![other], vec![Effect::BlinkSlot(0)]),
                });
                activated(d, "{3}{U}", false, vec![Filter { other: true, ..CREATURE }], vec![Effect::Tap(0)]);
            },
        ),
        "Displacer Kitten" => s(
            &["Avoidance — Whenever you cast a noncreature spell, exile up to one target nonland permanent you control, then return that card to the battlefield under its owner's control."],
            |d, _| {
                let yours = Filter { controller: Controller::Any, ..OPP_NONLAND }.controlled_by(Controller::You);
                d.triggers.push(Trigger {
                    when: When::YouCastNoncreature,
                    ability: up_to(vec![yours], vec![Effect::BlinkSlotToOwner(0)]),
                });
            },
        ),
        // ---- Unblocked by lane d3's core theme (effects and statics), batch 1 ----
        "Altar of Dementia" => s(
            &["Sacrifice a creature: Target player mills cards equal to the sacrificed creature's power."],
            |d, _| {
                let n = activated(d, "", false, vec![Filter::PLAYER], vec![Effect::MillAmount(0)]);
                d.activated[n].sacrifice_creature = true;
                d.activated[n].amount_from_victim_power = true;
            },
        ),
        "Creeping Corrosion" => s(&["Destroy all artifacts."], |d, _| spell(d, vec![], vec![Effect::DestroyAllArtifacts])),
        "Armageddon" => s(&["Destroy all lands."], |d, _| spell(d, vec![], vec![Effect::DestroyAllLands])),
        "Damnable Pact" => s(&["Target player draws X cards and loses X life."], |d, _| {
            spell(d, vec![Filter::PLAYER], vec![Effect::TargetDrawsXLosesX(0)])
        }),
        "Merciless Eviction" => s(
            &[
                "Choose one —",
                "• Exile all artifacts.",
                "• Exile all creatures.",
                "• Exile all enchantments.",
                "• Exile all planeswalkers.",
            ],
            |d, _| modes(d, (0..4).map(|t| Ability::new(vec![], vec![Effect::ExileAllOfType(t)])).collect()),
        ),
        "Dramatic Reversal" => s(&["Untap all nonland permanents you control."], |d, _| {
            spell(d, vec![], vec![Effect::UntapNonlandYouControl])
        }),
        "Venser's Journal" => s(
            &["You have no maximum hand size.", "At the beginning of your upkeep, you gain 1 life for each card in your hand."],
            |d, _| {
                d.no_max_hand_size = true;
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::GainLifePerCardInHand]);
            },
        ),
        "Nissa, Voice of Zendikar" => s(
            &[
                "+1: Create a 0/1 green Plant creature token.",
                "−2: Put a +1/+1 counter on each creature you control.",
                "−7: You gain X life and draw X cards, where X is the number of lands you control.",
            ],
            |d, t| {
                loyalty(d, 1, Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: t.plant, n: 1 }]));
                loyalty(d, -2, Ability::new(vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }]));
                loyalty(d, -7, Ability::new(vec![], vec![Effect::GainAndDrawPerLandYouControl]));
            },
        ),
        "Academy Rector" => s(
            &["When this creature dies, you may exile it. If you do, search your library for an enchantment card, put that card onto the battlefield, then shuffle."],
            |d, _| {
                let find = search(SearchFor::Enchantment, SearchTo::Battlefield { tapped: false });
                may(d, When::Dies, vec![], vec![Effect::ExileSourceFromGraveyardOrStop, find]);
            },
        ),
        "Seizan, Perverter of Truth" => s(
            &["At the beginning of each player's upkeep, that player loses 2 life and draws two cards."],
            |d, _| {
                let that = Who::ActivePlayer;
                on(
                    d,
                    When::Upkeep { your_turn_only: false },
                    vec![],
                    vec![Effect::LoseLife { who: that, n: 2 }, Effect::Draw { who: that, n: 2 }],
                );
            },
        ),
        "Mystical Tutor" => s(
            &["Search your library for an instant or sorcery card, reveal it, then shuffle and put that card on top."],
            |d, _| spell(d, vec![], vec![search(SearchFor::InstantOrSorcery, SearchTo::Top)]),
        ),
        "Enlightened Tutor" => s(
            &["Search your library for an artifact or enchantment card, reveal it, then shuffle and put that card on top."],
            |d, _| spell(d, vec![], vec![search(SearchFor::ArtifactOrEnchantment, SearchTo::Top)]),
        ),
        "Unmarked Grave" => s(
            &["Search your library for a nonlegendary card, put that card into your graveyard, then shuffle."],
            |d, _| spell(d, vec![], vec![search(SearchFor::Nonlegendary, SearchTo::Graveyard)]),
        ),
        "Imperial Recruiter" => s(
            &["When this creature enters, search your library for a creature card with power 2 or less, reveal it, put it into your hand, then shuffle."],
            |d, _| on(d, When::Enters, vec![], vec![search(SearchFor::CreaturePowerAtMost(2), SearchTo::Hand)]),
        ),
        "Avacyn, Angel of Hope" => s(&["Other permanents you control have indestructible."], |d, _| {
            static_on(d, Scope::OtherYourPermanents, false, Keywords::INDESTRUCTIBLE)
        }),
        "Elesh Norn, Grand Cenobite" => s(
            &["Other creatures you control get +2/+2.", "Creatures your opponents control get -2/-2."],
            |d, _| {
                static_on(d, Scope::OtherYourCreatures, false, Keywords::NONE);
                let s = d.statics.last_mut().expect("just added");
                (s.power, s.toughness) = (2, 2);
                static_on(d, Scope::OpponentsCreatures, false, Keywords::NONE);
                let s = d.statics.last_mut().expect("just added");
                (s.power, s.toughness) = (-2, -2);
            },
        ),
        "Atraxa, Praetors' Voice" => s(&["At the beginning of your end step, proliferate."], |d, _| {
            on(d, When::EndStep { your_turn_only: true }, vec![], vec![Effect::Proliferate])
        }),
        "Karn's Bastion" => s(&["{T}: Add {C}.", "{4}, {T}: Proliferate."], |d, _| {
            colorless(d);
            activated(d, "{4}", true, vec![], vec![Effect::Proliferate]);
        }),
        // ---- Unblocked by lane d3's core theme (effects and statics), batch 2 ----
        "Wrath of God" => s(&["Destroy all creatures. They can't be regenerated."], |d, _| {
            spell(d, vec![], vec![Effect::DestroyAllCreaturesNoRegen])
        }),
        "Sword of Feast and Famine" => s(
            &[
                "Equipped creature gets +2/+2 and has protection from black and from green.",
                "Whenever equipped creature deals combat damage to a player, that player discards a card and you untap all lands you control.",
                "Equip {2}",
            ],
            |d, _| {
                attached(d, false, 2, 2, Keywords::NONE);
                d.statics.last_mut().expect("just added").protection = [false, false, true, false, true];
                let discard = Effect::Discard { who: Who::EachOpponent, n: 1 };
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![discard, Effect::UntapLandsYouControl]);
                d.mp_pb.that_player = true; // more than two players: the player it hit
                equip(d, "{2}");
            },
        ),
        "Regal Force" => s(&["When this creature enters, draw a card for each green creature you control."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::DrawPerCreatureYouControlOfColor(Color::Green)])
        }),
        "Loxodon Hierarch" => s(
            &["When this creature enters, you gain 4 life.", "{G}{W}, Sacrifice this creature: Regenerate each creature you control."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::GainLife { who: Who::You, n: 4 }]);
                let n = activated(d, "{G}{W}", false, vec![], vec![Effect::RegenerateEachCreatureYouControl]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Blessing of Leeches" => s(
            &["Enchant creature", "At the beginning of your upkeep, you lose 1 life.", "{0}: Regenerate enchanted creature."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::LoseLife { who: Who::You, n: 1 }]);
                activated(d, "{0}", false, vec![], vec![Effect::RegenerateAttached]);
            },
        ),
        "Emissary of Despair" => s(
            &["Whenever this creature deals combat damage to a player, that player loses 1 life for each artifact they control."],
            |d, _| {
                let lose = Effect::LoseLifePerArtifactTheyControl(Who::EachOpponent);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![lose]);
                d.mp_pb.that_player = true; // more than two players: the player it hit
            },
        ),
        "Return of the Wildspeaker" => s(
            &[
                "Choose one —",
                "• Draw cards equal to the greatest power among non-Human creatures you control.",
                "• Non-Human creatures you control get +3/+3 until end of turn.",
            ],
            |d, _| {
                let pump = Effect::PumpNonHumanYouControl { power: 3, toughness: 3 };
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![Effect::DrawGreatestPowerNonHuman]),
                        Ability::new(vec![], vec![pump]),
                    ],
                );
            },
        ),
        "Last March of the Ents" => s(
            &[
                "This spell can't be countered.",
                "Draw cards equal to the greatest toughness among creatures you control, then put any number of creature cards from your hand onto the battlefield.",
            ],
            |d, _| {
                d.uncounterable = true;
                let put = Effect::CreaturesFromHand;
                spell(d, vec![], vec![Effect::DrawGreatestToughnessYouControl, put]);
            },
        ),
        "Tooth and Nail" => s(
            &[
                "Choose one —",
                "• Search your library for up to two creature cards, reveal them, put them into your hand, then shuffle.",
                "• Put up to two creature cards from your hand onto the battlefield.",
                "Entwine {2}",
            ],
            |d, _| {
                let find = Effect::Search { what: SearchFor::CreatureMvAtLeast(0), to: SearchTo::Hand, n: 2, kicked_n: None };
                let put = Effect::CreaturesFromHandUpTo(2);
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![find]),
                        Ability::new(vec![], vec![put]),
                        Ability::new(vec![], vec![find, put]), // entwined
                    ],
                );
                d.entwine = ManaCost::parse("{2}");
            },
        ),
        "Ponder" => s(
            &["Look at the top three cards of your library, then put them back in any order. You may shuffle.", "Draw a card."],
            |d, _| spell(d, vec![], vec![Effect::LookTopReorder(3), Effect::MayShuffle, draw(1)]),
        ),
        "Dream Stalker" => s(&["When this creature enters, return a permanent you control to its owner's hand."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::ReturnPermanentYouControl { nonland: false }])
        }),
        "Ancestral Statue" => s(&["When this creature enters, return a nonland permanent you control to its owner's hand."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::ReturnPermanentYouControl { nonland: true }])
        }),
        "Weird Harvest" => s(
            &["Each player may search their library for up to X creature cards, reveal those cards, put them into their hand, then shuffle."],
            |d, _| {
                let each = [Effect::SearchCreaturesUpToX(Who::ActivePlayer), Effect::SearchCreaturesUpToX(Who::NonActivePlayers)];
                spell(d, vec![], each.to_vec());
            },
        ),
        "Relentless Assault" => s(
            &["Untap all creatures that attacked this turn. After this main phase, there is an additional combat phase followed by an additional main phase."],
            |d, _| spell(d, vec![], vec![Effect::UntapCreaturesAttackedThisTurn, Effect::AdditionalCombatAndMain]),
        ),
        "Cyberdrive Awakener" => s(
            &[
                "Other artifact creatures you control have flying.",
                "When this creature enters, each noncreature artifact you control becomes a 4/4 artifact creature until end of turn.",
            ],
            |d, _| {
                static_on(d, Scope::OtherYourArtifactCreatures, false, Keywords::FLYING);
                let animate = Effect::NoncreatureArtifactsBecomeCreatures { power: 4, toughness: 4 };
                on(d, When::Enters, vec![], vec![animate]);
            },
        ),
        "Oriq Loremage" => s(
            &["{T}: Search your library for a card, put it into your graveyard, then shuffle. If it's an instant or sorcery card, put a +1/+1 counter on this creature."],
            |d, _| {
                activated(d, "", true, vec![], vec![Effect::SearchToGraveyardCounterIfInstantOrSorcery]);
            },
        ),
        // ---- Unblocked by lane d3's core theme, batch 3 (target filters, scaled statics) ----
        "Go for the Throat" => s(&["Destroy target nonartifact creature."], |d, _| {
            spell(d, vec![Filter { nonartifact: true, ..CREATURE }], vec![Effect::Destroy(0)])
        }),
        "Doom Blade" => s(&["Destroy target nonblack creature."], |d, _| {
            spell(d, vec![Filter { not_color: Some(2), ..CREATURE }], vec![Effect::Destroy(0)])
        }),
        "Red Elemental Blast" => s(
            &["Choose one —", "• Counter target blue spell.", "• Destroy target blue permanent."],
            |d, _| {
                let blue_spell = Filter { color: Some(1), ..SPELL };
                let blue_permanent = Filter { color: Some(1), ..PERMANENT };
                modes(
                    d,
                    vec![
                        Ability::new(vec![blue_spell], vec![Effect::Counter(0)]),
                        Ability::new(vec![blue_permanent], vec![Effect::Destroy(0)]),
                    ],
                );
            },
        ),
        "Pyroblast" => s(
            &["Choose one —", "• Counter target spell if it's blue.", "• Destroy target permanent if it's blue."],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![SPELL], vec![Effect::CounterIfColor { slot: 0, color: 1 }]),
                        Ability::new(vec![PERMANENT], vec![Effect::DestroyIfColor { slot: 0, color: 1 }]),
                    ],
                );
            },
        ),
        "Sultai Charm" => s(
            &[
                "Choose one —",
                "• Destroy target monocolored creature.",
                "• Destroy target artifact or enchantment.",
                "• Draw two cards, then discard a card.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![Filter { monocolored: true, ..CREATURE }], vec![Effect::Destroy(0)]),
                        Ability::new(vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]),
                        Ability::new(vec![], vec![draw(2), discard(1)]),
                    ],
                );
            },
        ),
        "Disdainful Stroke" => s(&["Counter target spell with mana value 4 or greater."], |d, _| {
            spell(d, vec![Filter { spell_min_mana_value: Some(4), ..SPELL }], vec![Effect::Counter(0)])
        }),
        "Strix Serenade" => s(
            &["Counter target artifact, creature, or planeswalker spell. Its controller creates a 2/2 blue Bird creature token with flying."],
            |d, t| {
                let target = Filter { spell_artifact_creature_or_planeswalker: true, ..SPELL };
                let bird = Effect::CreateToken { who: Who::ControllerOf(0), def: t.bird_2, n: 1 };
                spell(d, vec![target], vec![bird, Effect::Counter(0)]);
            },
        ),
        "Siren Stormtamer" => s(
            &["{U}, Sacrifice this creature: Counter target spell or ability that targets you or a creature you control."],
            |d, _| {
                let target = Filter { abilities: true, targets_you_or_your_creature: true, ..SPELL };
                let n = activated(d, "{U}", false, vec![target], vec![Effect::CounterSpellOrAbility(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Cranial Plating" => s(
            &[
                "Equipped creature gets +1/+0 for each artifact you control.",
                "{B}{B}: Attach this Equipment to target creature you control.",
                "Equip {1}",
            ],
            |d, _| {
                attached(d, false, 1, 0, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::PerArtifactYouControl);
                activated(d, "{B}{B}", false, vec![YOUR_CREATURE], vec![Effect::Attach { slot: 0 }]);
                equip(d, "{1}");
            },
        ),
        "Ancestral Mask" => s(
            &["Enchant creature", "Enchanted creature gets +2/+2 for each other enchantment on the battlefield."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 2, 2, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::PerOtherEnchantmentOnBattlefield);
            },
        ),
        "Knowledge Is Power" => s(
            &["Creatures you control get +X/+X, where X is the number of cards you've drawn this turn."],
            |d, _| {
                static_on(d, Scope::YourCreatures, false, Keywords::NONE);
                let s = d.statics.last_mut().expect("just added");
                (s.power, s.toughness, s.scale) = (1, 1, Some(Scale::PerCardDrawnThisTurn));
            },
        ),
        "Multani, Maro-Sorcerer" => s(
            &["Multani's power and toughness are each equal to the total number of cards in all players' hands."],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let s = d.statics.last_mut().expect("just added");
                (s.power, s.toughness, s.scale) = (1, 1, Some(Scale::PerCardInAllHands));
            },
        ),
        "Pathbreaker Ibex" => s(
            &["Whenever this creature attacks, creatures you control gain trample and get +X/+X until end of turn, where X is the greatest power among creatures you control."],
            |d, _| on(d, When::Attacks, vec![], vec![Effect::PumpAllGreatestPowerGrant(Keywords::TRAMPLE)]),
        ),
        // ---- Unblocked by lane d3's core theme, batch 4 ----
        "Mutilate" => s(&["All creatures get -1/-1 until end of turn for each Swamp you control."], |d, _| {
            spell(d, vec![], vec![Effect::AllCreaturesMinusPerSwampYouControl])
        }),
        "Defile" => s(&["Target creature gets -1/-1 until end of turn for each Swamp you control."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::MinusPerSwampYouControl(0)])
        }),
        "Seeds of Innocence" => s(
            &["Destroy all artifacts. They can't be regenerated. The controller of each of those artifacts gains life equal to its mana value."],
            |d, _| spell(d, vec![], vec![Effect::DestroyAllArtifactsNoRegenGainManaValue]),
        ),
        "Trophy Mage" => s(
            &["When this creature enters, you may search your library for an artifact card with mana value 3, reveal it, put it into your hand, then shuffle."],
            |d, _| may(d, When::Enters, vec![], vec![search(SearchFor::ArtifactManaValue(3), SearchTo::Hand)]),
        ),
        "Jirina, Dauntless General" => s(
            &["When Jirina enters, exile target player's graveyard.", "Sacrifice Jirina: Humans you control gain hexproof and indestructible until end of turn."],
            |d, _| {
                on(d, When::Enters, vec![Filter::PLAYER], vec![Effect::ExileGraveyard { who: Who::TargetPlayer(0) }]);
                let grant = Effect::GrantSubtypeYouControlEot { sub: "Human", keywords: Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE) };
                let n = activated(d, "", false, vec![], vec![grant]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Privileged Position" => s(&["Other permanents you control have hexproof."], |d, _| {
            static_on(d, Scope::OtherYourPermanents, false, Keywords::HEXPROOF)
        }),
        "Sterling Grove" => s(
            &[
                "Other enchantments you control have shroud.",
                "{1}, Sacrifice this enchantment: Search your library for an enchantment card, reveal it, then shuffle and put that card on top.",
            ],
            |d, _| {
                static_on(d, Scope::OtherYourEnchantments, false, Keywords::SHROUD);
                let n = activated(d, "{1}", false, vec![], vec![search(SearchFor::Enchantment, SearchTo::Top)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Farewell" => s(
            &[
                "Choose one or more —",
                "• Exile all artifacts.",
                "• Exile all creatures.",
                "• Exile all enchantments.",
                "• Exile all graveyards.",
            ],
            |d, _| {
                // Every nonempty set of the four modes, as one mode each (bit i: mode i).
                let one = |i: u32| match i {
                    0 => vec![Effect::ExileAllOfType(0)],
                    1 => vec![Effect::ExileAllOfType(1)],
                    2 => vec![Effect::ExileAllOfType(2)],
                    _ => vec![Effect::ExileGraveyard { who: Who::You }, Effect::ExileGraveyard { who: Who::EachOpponent }],
                };
                let sets = (1u32..16).map(|m| Ability::new(vec![], (0..4).filter(|i| m & (1 << i) != 0).flat_map(one).collect()));
                modes(d, sets.collect());
            },
        ),
        "Gravitational Shift" => s(&["Creatures with flying get +2/+0.", "Creatures without flying get -2/-0."], |d, _| {
            static_on(d, Scope::CreaturesWithFlying, false, Keywords::NONE);
            d.statics.last_mut().expect("just added").power = 2;
            static_on(d, Scope::CreaturesWithoutFlying, false, Keywords::NONE);
            d.statics.last_mut().expect("just added").power = -2;
        }),
        "Shield of the Oversoul" => s(
            &[
                "Enchant creature",
                "As long as enchanted creature is green, it gets +1/+1 and has indestructible.",
                "As long as enchanted creature is white, it gets +1/+1 and has flying.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 1, 1, Keywords::INDESTRUCTIBLE);
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::AttachedIsColor(4));
                attached(d, false, 1, 1, Keywords::FLYING);
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::AttachedIsColor(0));
            },
        ),
        "Sword of the Paruns" => s(
            &[
                "As long as equipped creature is tapped, tapped creatures you control get +2/+0.",
                "As long as equipped creature is untapped, untapped creatures you control get +0/+2.",
                "{3}: You may tap or untap equipped creature.",
                "Equip {3}",
            ],
            |d, _| {
                static_on(d, Scope::YourTappedCreatures, false, Keywords::NONE);
                let s = d.statics.last_mut().expect("just added");
                (s.power, s.condition) = (2, Some(StaticCondition::AttachedTapped(true)));
                static_on(d, Scope::YourUntappedCreatures, false, Keywords::NONE);
                let s = d.statics.last_mut().expect("just added");
                (s.toughness, s.condition) = (2, Some(StaticCondition::AttachedTapped(false)));
                activated(d, "{3}", false, vec![], vec![Effect::TapOrUntapAttached]);
                equip(d, "{3}");
            },
        ),
        "Inexorable Tide" => s(&["Whenever you cast a spell, proliferate."], |d, _| {
            on(d, When::YouCast, vec![], vec![Effect::Proliferate])
        }),
        "Volt Charge" => s(&["Volt Charge deals 3 damage to any target. Proliferate."], |d, _| {
            spell(d, vec![Filter::ANY], vec![damage(3, Recipient::Target(0)), Effect::Proliferate])
        }),
        // ---- Unblocked by lane d3's core theme, batch 5 ----
        "Cataclysmic Gearhulk" => s(
            &["When this creature enters, each player chooses an artifact, a creature, an enchantment, and a planeswalker from among the nonland permanents they control, then sacrifices the rest."],
            |d, _| on(d, When::Enters, vec![], vec![Effect::EachKeepsOneNonlandOfEachType]),
        ),
        "Teferi's Puzzle Box" => s(
            &["At the beginning of each player's draw step, that player puts the cards in their hand on the bottom of their library in any order, then draws that many cards."],
            |d, _| on(d, When::EachDrawStep, vec![], vec![Effect::HandToBottomDrawThatMany(Who::ActivePlayer)]),
        ),
        "Deadly Brew" => s(
            &["Each player sacrifices a creature or planeswalker of their choice. If you sacrificed a permanent this way, you may return another permanent card from your graveyard to your hand."],
            |d, _| spell(d, vec![], vec![Effect::EachSacrificeCreatureOrPlaneswalkerMayReturnOther]),
        ),
        "Wave of Vitriol" => s(
            &["Each player sacrifices all artifacts, enchantments, and nonbasic lands they control. For each land sacrificed this way, its controller may search their library for a basic land card and put it onto the battlefield tapped. Then each player who searched their library this way shuffles."],
            |d, _| spell(d, vec![], vec![Effect::WaveOfVitriol]),
        ),
        "Signal the Clans" => s(
            &["Search your library for three creature cards and reveal them. If you reveal three cards with different names, choose one of them at random and put that card into your hand. Shuffle the rest into your library."],
            |d, _| spell(d, vec![], vec![Effect::SignalTheClans]),
        ),
        "Moonsilver Key" => s(
            &["{1}, {T}, Sacrifice this artifact: Search your library for an artifact card with a mana ability or a basic land card, reveal it, put it into your hand, then shuffle."],
            |d, _| {
                let n = activated(d, "{1}", true, vec![], vec![search(SearchFor::ArtifactWithManaAbilityOrBasicLand, SearchTo::Hand)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "God-Eternal Bontu" => s(
            &[
                "When God-Eternal Bontu enters, sacrifice any number of other permanents, then draw that many cards.",
                "When God-Eternal Bontu dies or is put into exile from the battlefield, you may put her into her owner's library third from the top.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::SacrificeOthersDrawThatMany]);
                let mut a = Ability::new(vec![], vec![Effect::SourceThirdFromTop]).optional();
                a.condition = Some(Condition::SourceInGraveyardOrExile);
                d.triggers.push(Trigger { when: When::LeavesBattlefield, ability: a });
            },
        ),
        "Imp's Mischief" => s(
            &["Change the target of target spell with a single target. You lose life equal to that spell's mana value."],
            |d, _| {
                let one = Filter { single_target: true, ..SPELL };
                spell(d, vec![one], vec![Effect::ChangeTheTarget(0), Effect::LoseLifeSlotSpellManaValue(0)]);
            },
        ),
        "Boseiju, Who Endures" => s(
            &[
                "{T}: Add {G}.",
                "Channel — {1}{G}, Discard this card: Destroy target artifact, enchantment, or nonbasic land an opponent controls. That player may search their library for a land card with a basic land type, put it onto the battlefield, then shuffle. This ability costs {1} less to activate for each legendary creature you control.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Green]));
                let f = Filter { lands: true, nonbasic: true, controller: Controller::Opponent, ..ARTIFACT_OR_ENCHANTMENT };
                let n = activated(d, "{1}{G}", false, vec![f], vec![Effect::DestroyControllerMayFetchLandWithBasicType(0)]);
                d.activated[n].from_hand_discard = true;
                d.activated[n].less_per_legendary_creature = true;
            },
        ),
        "Cindervines" => s(
            &[
                "Whenever an opponent casts a noncreature spell, this enchantment deals 1 damage to that player.",
                "{1}, Sacrifice this enchantment: Destroy target artifact or enchantment. This enchantment deals 2 damage to that permanent's controller.",
            ],
            |d, _| {
                on(d, When::OpponentCastsNoncreature, vec![], vec![damage(1, Recipient::EachOpponent)]);
                d.mp_pb.that_player = true; // "that player": the opponent who cast it
                let n = activated(d, "{1}", false, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::DestroyDamageController { slot: 0, n: 2 }]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Braids, Arisen Nightmare" => s(
            &["At the beginning of your end step, you may sacrifice an artifact, creature, enchantment, land, or planeswalker. If you do, each opponent may sacrifice a permanent of their choice that shares a card type with it. For each opponent who doesn't, that player loses 2 life and you draw a card."],
            |d, _| on(d, When::EndStep { your_turn_only: true }, vec![], vec![Effect::BraidsEndStep]),
        ),
        "Spellskite" => s(&["{U/P}: Change a target of target spell or ability to this creature."], |d, _| {
            let target = Filter { abilities: true, ..SPELL };
            let n = activated(d, "{U}", false, vec![target], vec![Effect::ChangeATargetToSource(0)]);
            d.activated[n].phyrexian = [0, 1, 0, 0, 0];
        }),
        "Defense of the Heart" => s(
            &["At the beginning of your upkeep, if an opponent controls three or more creatures, sacrifice this enchantment, search your library for up to two creature cards, put those cards onto the battlefield, then shuffle."],
            |d, _| {
                let fetch = Effect::Search { what: SearchFor::CreatureMvAtLeast(0), to: SearchTo::Battlefield { tapped: false }, n: 2, kicked_n: None };
                let mut a = Ability::new(vec![], vec![Effect::SacrificeSource, fetch]);
                a.condition = Some(Condition::OpponentControlsCreaturesAtLeast(3));
                d.triggers.push(Trigger { when: When::Upkeep { your_turn_only: true }, ability: a });
            },
        ),
        "Gift of Estates" => s(
            &["If an opponent controls more lands than you, search your library for up to three Plains cards, reveal them, put them into your hand, then shuffle."],
            |d, _| {
                let plains = SearchFor::LandTypes { types: [true, false, false, false, false], basic: false };
                let fetch = Effect::Search { what: plains, to: SearchTo::Hand, n: 3, kicked_n: None };
                let mut a = Ability::new(vec![], vec![Effect::StopUnlessCondition, fetch]);
                a.condition = Some(Condition::OpponentControlsMoreLands);
                d.spell = Some(a);
            },
        ),
        "Masked Vandal" => s(
            &[
                "Changeling",
                "When this creature enters, you may exile a creature card from your graveyard. If you do, exile target artifact or enchantment an opponent controls.",
            ],
            |d, _| {
                d.changeling = true;
                let theirs = Filter { controller: Controller::Opponent, ..ARTIFACT_OR_ENCHANTMENT };
                on(d, When::Enters, vec![theirs], vec![Effect::MayExileFromGraveyard { n: 1, creature_only: true }, Effect::Exile(0)]);
            },
        ),
        // ---- Unblocked by lane d3's core theme, batch 6 ----
        "Genji Glove" => s(
            &[
                "Equipped creature has double strike.",
                "Whenever equipped creature attacks, if it's the first combat phase of the turn, untap it. After this phase, there is an additional combat phase.",
                "Equip {3}",
            ],
            |d, _| {
                attached(d, false, 0, 0, Keywords::DOUBLE_STRIKE);
                let mut a = Ability::new(vec![], vec![Effect::UntapAttached, Effect::AdditionalCombatAfterThisPhase]);
                a.condition = Some(Condition::FirstCombatOfTurn);
                d.triggers.push(Trigger { when: When::EquippedAttacks, ability: a });
                equip(d, "{3}");
            },
        ),
        "Rise and Shine" => s(
            &[
                "Target noncreature artifact you control becomes a 0/0 artifact creature. Put four +1/+1 counters on each artifact that became a creature this way.",
                "Overload {4}{U}{U}",
            ],
            |d, _| {
                let mine = Filter { noncreature: true, controller: Controller::You, ..ARTIFACT };
                let animate = Effect::SlotBecomesCreatureForGood { slot: 0, power: 0, toughness: 0, subtype: "" };
                spell(d, vec![mine], vec![animate, Effect::Counters { slot: 0, n: 4 }]);
                // Overload {4}{U}{U} is cast as a {3}{U} kicker on {1}{U}: the same total, and "kicked"
                // swaps in the overloaded text ("each" instead of "target").
                d.kicker = ManaCost::parse("{3}{U}");
                d.kicked_spell = Some(Ability::new(vec![], vec![Effect::NoncreatureArtifactsBecomeZeroZeroWithCounters(4)]));
            },
        ),
        // ---- Unblocked by lane d3's core theme, batch 7 ----
        "Winds of Abandon" => s(
            &[
                "Exile target creature you don't control. For each creature exiled this way, its controller searches their library for a basic land card. Those players put those cards onto the battlefield tapped, then shuffle.",
                "Overload {4}{W}{W}",
            ],
            |d, _| {
                spell(d, vec![OPP_CREATURE], vec![Effect::ExileControllerMayFetchBasic(0)]);
                // Overload {4}{W}{W} is cast as a {4}{W} kicker on {1}{W}: the same total, and
                // "kicked" swaps in the overloaded text ("each" instead of "target").
                d.kicker = ManaCost::parse("{4}{W}");
                d.kicked_spell = Some(Ability::new(vec![], vec![Effect::ExileOpponentsCreaturesTheyFetchBasicsTapped]));
            },
        ),
        "Tainted Pact" => s(
            &["Exile the top card of your library. You may put that card into your hand unless it has the same name as another card exiled this way. Repeat this process until you put a card into your hand or you exile two cards with the same name, whichever comes first."],
            |d, _| spell(d, vec![], vec![Effect::TaintedPact]),
        ),
        "Demonlord Belzenlok" => s(
            &["When Demonlord Belzenlok enters, exile cards from the top of your library until you exile a nonland card, then put that card into your hand. If the card's mana value is 4 or greater, repeat this process. Demonlord Belzenlok deals 1 damage to you for each card put into your hand this way."],
            |d, _| on(d, When::Enters, vec![], vec![Effect::BelzenlokDig]),
        ),
        // ---- Unblocked by lane d3's core theme, batch 8 (protection from a chosen quality) ----
        "Benevolent Bodyguard" => s(
            &["Sacrifice this creature: Target creature you control gains protection from the color of your choice until end of turn."],
            |d, _| {
                let n = activated(d, "", false, vec![YOUR_CREATURE], vec![Effect::ProtectionChosenColorEot(Some(0))]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Cartel Aristocrat" => s(
            &["Sacrifice another creature: This creature gains protection from the color of your choice until end of turn."],
            |d, _| {
                let n = activated(d, "", false, vec![], vec![Effect::ProtectionChosenColorEot(None)]);
                d.activated[n].sacrifice_other_creature = true;
            },
        ),
        "Akroma's Will" => s(
            &[
                "Choose one. If you control a commander as you cast this spell, you may choose both instead.",
                "• Creatures you control gain flying, vigilance, and double strike until end of turn.",
                "• Creatures you control gain lifelink, indestructible, and protection from each color until end of turn.",
            ],
            |d, _| {
                let air = Effect::GrantAll { who: Who::You, keywords: Keywords::FLYING.with(Keywords::VIGILANCE).with(Keywords::DOUBLE_STRIKE) };
                let guard = Effect::GrantAll { who: Who::You, keywords: Keywords::LIFELINK.with(Keywords::INDESTRUCTIBLE) };
                let pro = Effect::YourCreaturesProtectionEachColorEot;
                d.modes = vec![
                    Ability::new(vec![], vec![air]),
                    Ability::new(vec![], vec![guard, pro]),
                    Ability::new(vec![], vec![air, guard, pro]),
                ];
                d.last_mode_needs_commander = true;
            },
        ),
        "Serra's Emissary" => s(
            &["As this creature enters, choose a card type.", "You and creatures you control have protection from the chosen card type."],
            |d, _| d.protection_chosen_card_type = true,
        ),
        // ---- Unblocked by lane d3's core theme, batch 9 ----
        "Return to Dust" => s(
            &["Exile target artifact or enchantment. If you cast this spell during your main phase, you may exile up to one other target artifact or enchantment."],
            |d, _| {
                let second = Filter { only_in_your_main_phase: true, ..ARTIFACT_OR_ENCHANTMENT };
                let mut a = Ability::new(vec![ARTIFACT_OR_ENCHANTMENT, second], vec![Effect::Exile(0), Effect::Exile(1)]);
                a.min_targets = Some(1);
                d.spell = Some(a);
            },
        ),
        "Reconnaissance" => s(&["{0}: Remove target attacking creature you control from combat and untap it."], |d, _| {
            let mine = Filter { attacking: true, ..YOUR_CREATURE };
            activated(d, "{0}", false, vec![mine], vec![Effect::RemoveFromCombatAndUntap(0)]);
        }),
        "Raffine, Scheming Seer" => s(
            &[
                "Flying, ward {1}",
                "Whenever you attack, target attacking creature connives X, where X is the number of attacking creatures.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::FLYING);
                d.ward = ManaCost::parse("{1}");
                let attacker = Filter { attacking: true, ..YOUR_CREATURE };
                on(d, When::YouAttack, vec![attacker], vec![Effect::ConniveAttackers(0)]);
            },
        ),
        // ---- Unblocked by lane d3's core theme, batch 10 (types and abilities) ----
        "Mirror Entity" => s(
            &[
                "Changeling",
                "{X}: Until end of turn, creatures you control have base power and toughness X/X and gain all creature types.",
            ],
            |d, _| {
                d.changeling = true;
                activated(d, "{X}", false, vec![], vec![Effect::YourCreaturesBaseXAllTypesEot]);
            },
        ),
        "Kormus Bell" => s(&["All Swamps are 1/1 black creatures that are still lands."], |d, _| {
            d.swamps_are_creatures = true;
            d.statics.push(neutral_static()); // so it's among the static sources
        }),
        "Song of the Dryads" => s(&["Enchant permanent", "Enchanted permanent is a colorless Forest land."], |d, _| {
            d.aura = true;
            // `lands` too: what it enchants is always a land, which the Aura check (CR 303.4d) sees.
            d.spell = Some(Ability::new(vec![Filter { lands: true, ..PERMANENT }], vec![]));
            d.statics.push(Static {
                scope: Scope::Attached,
                subtype: Some("Forest"),
                lose_abilities: true,
                set_colors: Some([false; 5]),
                becomes_land: true,
                ..neutral_static()
            });
        }),
        "Faerie Conclave" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {U}.",
                "{1}{U}: This land becomes a 2/1 blue Faerie creature with flying until end of turn. It's still a land.",
            ],
            |d, _| {
                d.enters_tapped = true;
                lands_mana(d, &[Color::Blue]);
                let blue = Some([false, true, false, false, false]);
                activated(d, "{1}{U}", false, vec![], vec![manland(2, 1, &["Faerie"], Keywords::FLYING, blue, false)]);
            },
        ),
        "Raging Ravine" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {R} or {G}.",
                "{2}{R}{G}: Until end of turn, this land becomes a 3/3 red and green Elemental creature with \"Whenever this creature attacks, put a +1/+1 counter on it.\" It's still a land.",
            ],
            |d, _| {
                d.enters_tapped = true;
                lands_mana(d, &[Color::Red, Color::Green]);
                let red_green = Some([false, false, false, true, true]);
                let animate = manland(3, 3, &["Elemental"], Keywords::NONE, red_green, false);
                activated(d, "{2}{R}{G}", false, vec![], vec![animate]);
                // The gained trigger: only while it's a creature from this ability.
                conditional(d, When::Attacks, Condition::AnimatedByOwnAbility, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Blinkmoth Nexus" => s(
            &[
                "{T}: Add {C}.",
                "{1}: This land becomes a 1/1 Blinkmoth artifact creature with flying until end of turn. It's still a land.",
                "{1}, {T}: Target Blinkmoth creature gets +1/+1 until end of turn.",
            ],
            |d, _| {
                colorless(d);
                activated(d, "{1}", false, vec![], vec![manland(1, 1, &["Blinkmoth"], Keywords::FLYING, None, true)]);
                let blinkmoth = Filter { subtype: Some("Blinkmoth"), ..CREATURE };
                activated(d, "{1}", true, vec![blinkmoth], vec![Effect::Pump { slot: 0, power: 1, toughness: 1 }]);
            },
        ),
        "Mishra's Factory" => s(
            &[
                "{T}: Add {C}.",
                "{1}: This land becomes a 2/2 Assembly-Worker artifact creature until end of turn. It's still a land.",
                "{T}: Target Assembly-Worker creature gets +1/+1 until end of turn.",
            ],
            |d, _| {
                colorless(d);
                activated(d, "{1}", false, vec![], vec![manland(2, 2, &["Assembly-Worker"], Keywords::NONE, None, true)]);
                let worker = Filter { subtype: Some("Assembly-Worker"), ..CREATURE };
                activated(d, "", true, vec![worker], vec![Effect::Pump { slot: 0, power: 1, toughness: 1 }]);
            },
        ),
        "Mutavault" => s(
            &["{T}: Add {C}.", "{1}: This land becomes a 2/2 creature with all creature types until end of turn. It's still a land."],
            |d, _| {
                colorless(d);
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 2,
                    toughness: 2,
                    subtypes: &[],
                    keywords: Keywords::NONE,
                    colors: None,
                    artifact: false,
                    all_creature_types: true,
                };
                activated(d, "{1}", false, vec![], vec![animate]);
            },
        ),
        "Abigale, Eloquent First-Year" => s(
            &["When Abigale enters, up to one other target creature loses all abilities. Put a flying counter, a first strike counter, and a lifelink counter on that creature."],
            |d, _| {
                let other = Filter { other: true, ..CREATURE };
                let counters = Keywords::FLYING.with(Keywords::FIRST_STRIKE).with(Keywords::LIFELINK);
                d.triggers.push(Trigger {
                    when: When::Enters,
                    ability: up_to(vec![other], vec![Effect::LoseAllAbilities(0), Effect::KeywordCounter { slot: 0, keywords: counters }]),
                });
            },
        ),
        // ---- Unblocked by lane d3's core theme, batch 11 ----
        "Storm of Souls" => s(
            &["Return all creature cards from your graveyard to the battlefield. Each of them is a 1/1 Spirit with flying in addition to its other types. Exile Storm of Souls."],
            |d, _| {
                let spirits = Effect::ReturnAllCreatureCardsAs { power: 1, toughness: 1, subtype: "Spirit", keywords: Keywords::FLYING };
                spell(d, vec![], vec![spirits, Effect::ExileSourceSpell]);
            },
        ),
        // ---- Unblocked by lane d3's core theme, batch 13 ----
        "Massacre Girl" => s(
            &["When Massacre Girl enters, each other creature gets -1/-1 until end of turn. Whenever a creature dies this turn, each creature other than Massacre Girl gets -1/-1 until end of turn."],
            |d, _| {
                let shrink = Effect::PumpEachOtherCreature { power: -1, toughness: -1 };
                on(d, When::Enters, vec![], vec![shrink, Effect::DelayedThisTurn { when: When::CreatureDiesThisTurn, trigger: 1 }]);
                on(d, When::Never, vec![], vec![shrink]);
            },
        ),
        "Archfiend of Ifnir" => s(
            &["Whenever you cycle or discard another card, put a -1/-1 counter on each creature your opponents control.", "Cycling {2}"],
            |d, _| {
                // Cycling discards the card, so YouDiscard covers both; Archfiend itself is in your hand then.
                on(d, When::YouDiscard, vec![], vec![Effect::MinusCounterEach(Who::EachOpponent)]);
                let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "The Meathook Massacre" => s(
            &[
                "When The Meathook Massacre enters, each creature gets -X/-X until end of turn.",
                "Whenever a creature you control dies, each opponent loses 1 life.",
                "Whenever a creature an opponent controls dies, you gain 1 life.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::AllCreaturesGetMinusSourceX]);
                on(d, When::CreatureYouControlDies, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }]);
                on(d, When::OpponentCreatureDies, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
            },
        ),
        "Wan Shi Tong, Librarian" => s(
            &[
                "When Wan Shi Tong enters, put X +1/+1 counters on him. Then draw half X cards, rounded down.",
                "Whenever an opponent searches their library, put a +1/+1 counter on Wan Shi Tong and draw a card.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::CountersSelfXDrawHalfX]);
                on(d, When::OpponentSearchesLibrary, vec![], vec![Effect::CountersSelf { n: 1 }, draw(1)]);
            },
        ),
        "Korvold, Fae-Cursed King" => s(
            &[
                "Whenever Korvold enters or attacks, sacrifice another permanent.",
                "Whenever you sacrifice a permanent, put a +1/+1 counter on Korvold and draw a card.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::SacrificeAnotherPermanent]);
                on(d, When::Attacks, vec![], vec![Effect::SacrificeAnotherPermanent]);
                on(d, When::YouSacrifice, vec![], vec![Effect::CountersSelf { n: 1 }, draw(1)]);
            },
        ),
        "Savra, Queen of the Golgari" => s(
            &[
                "Whenever you sacrifice a black creature, you may pay 2 life. If you do, each other player sacrifices a creature of their choice.",
                "Whenever you sacrifice a green creature, you may gain 2 life.",
            ],
            |d, _| {
                // 1v1: "each other player" is the opponent.
                let edict = Effect::SacrificeCreatures { who: Who::EachOpponent, n: 1 };
                on(d, When::YouSacrificeCreatureOfColor(Color::Black as usize), vec![], vec![Effect::MayPayLife(2), edict]);
                may(d, When::YouSacrificeCreatureOfColor(Color::Green as usize), vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
            },
        ),
        "Benefactor's Draught" => s(
            &["Untap all creatures. Until end of turn, whenever a creature an opponent controls blocks, draw a card.", "Draw a card."],
            |d, _| {
                let delayed = Effect::DelayedThisTurn { when: When::OpponentCreatureBlocks, trigger: 0 };
                spell(d, vec![], vec![Effect::UntapAllCreatures, delayed, draw(1)]);
                on(d, When::Never, vec![], vec![draw(1)]);
            },
        ),
        "Well Rested" => s(
            &[
                "Enchant creature",
                "Enchanted creature has \"Whenever this creature becomes untapped, put two +1/+1 counters on it, then you gain 2 life and draw a card. This ability triggers only once each turn.\"",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                let rested = Effect::CountersAttachedGainDraw { counters: 2, life: 2, cards: 1 };
                on(d, When::EnchantedBecomesUntappedOnceEachTurn, vec![], vec![rested]);
            },
        ),
        "Sphere Grid" => s(
            &[
                "Whenever a creature you control deals combat damage to a player, put a +1/+1 counter on that creature.",
                "Unlock Ability — Creatures you control with +1/+1 counters on them have reach and trample.",
            ],
            |d, _| {
                let it = Filter { triggering: true, ..YOUR_CREATURE };
                on(d, When::YourCreatureDealsCombatDamageToPlayerIt, vec![it], vec![Effect::Counters { slot: 0, n: 1 }]);
                static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::REACH.with(Keywords::TRAMPLE));
            },
        ),
        "Rapacious Guest" => s(
            &[
                "Whenever one or more creatures you control deal combat damage to a player, create a Food token.",
                "Whenever you sacrifice a Food, put a +1/+1 counter on this creature.",
                "When this creature leaves the battlefield, target opponent loses life equal to its power.",
            ],
            |d, t| {
                on(d, When::YourCreaturesDealCombatDamageToPlayer, vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]);
                on(d, When::YouSacrificeSubtype("Food"), vec![], vec![Effect::CountersSelf { n: 1 }]);
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                on(d, When::LeavesBattlefield, vec![opp], vec![Effect::LoseLifeSourcePower(Who::TargetPlayer(0))]);
            },
        ),
        "Klothys, God of Destiny" => s(
            &[
                "As long as your devotion to red and green is less than seven, Klothys isn't a creature.",
                "At the beginning of your first main phase, exile target card from a graveyard. If it was a land card, add {R} or {G}. Otherwise, you gain 2 life and Klothys deals 2 damage to each opponent.",
            ],
            |d, _| {
                d.creature_unless_devotion = Some(([false, false, false, true, true], 7));
                let exile = Effect::ExileGraveyardCardManaIfLandElseDrain { slot: 0, life: 2, damage: 2 };
                on(d, When::FirstMainPhaseYourTurn, vec![graveyard_cards(false, Controller::Any)], vec![exile]);
            },
        ),
        "Ripples of Undeath" => s(
            &["At the beginning of your first main phase, mill three cards. Then you may pay {1} and 3 life. If you do, put a card from among those cards into your hand."],
            |d, _| {
                on(d, When::FirstMainPhaseYourTurn, vec![], vec![Effect::MillThenMayPayTakeOne { n: 3, mana: 1, life: 3 }]);
            },
        ),
        // ---- Core theme d3, batch 14 ----
        "Professor Onyx" => s(
            &[
                "Magecraft — Whenever you cast or copy an instant or sorcery spell, each opponent loses 2 life and you gain 2 life.",
                "+1: You lose 1 life. Look at the top three cards of your library. Put one of them into your hand and the rest into your graveyard.",
                "−3: Each opponent sacrifices a creature with the greatest power among creatures that player controls.",
                "−8: Each opponent may discard a card. If they don't, they lose 3 life. Repeat this process six more times.",
            ],
            |d, _| {
                let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 2 }, Effect::GainLife { who: Who::You, n: 2 }];
                on(d, When::YouCastOrCopyInstantOrSorcery, vec![], drain);
                let look = Effect::LookAtTop { n: 3, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: LookRest::GraveyardTakeOne };
                loyalty(d, 1, Ability::new(vec![], vec![Effect::LoseLife { who: Who::You, n: 1 }, look]));
                loyalty(d, -3, Ability::new(vec![], vec![Effect::SacrificeGreatestPower(Who::EachOpponent)]));
                loyalty(d, -8, Ability::new(vec![], vec![Effect::OpponentDiscardsOrLosesLife { n: 7, life: 3 }]));
            },
        ),
        "Flusterstorm" => s(
            &["Counter target instant or sorcery spell unless its controller pays {1}.", "Storm"],
            |d, _| {
                let instant_or_sorcery = Filter { spell_instant_or_sorcery: true, ..SPELL };
                spell(d, vec![instant_or_sorcery], vec![Effect::CounterUnlessPays(0, 1, 1)]);
                on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpell { storm: true }]);
            },
        ),
        "End the Festivities" => s(
            &["End the Festivities deals 1 damage to each opponent and each creature and planeswalker they control."],
            |d, _| {
                spell(d, vec![], vec![Effect::DamageEachOpponentAndTheirs { amount: 1, player: true, planeswalkers: true }]);
            },
        ),
        "Tectonic Hazard" => s(&["Tectonic Hazard deals 1 damage to each opponent and each creature they control."], |d, _| {
            spell(d, vec![], vec![Effect::DamageEachOpponentAndTheirs { amount: 1, player: true, planeswalkers: false }]);
        }),
        "Smash to Dust" => s(
            &[
                "Choose one —",
                "• Destroy target artifact.",
                "• Destroy target creature with defender.",
                "• Smash to Dust deals 1 damage to each creature your opponents control.",
            ],
            |d, _| {
                let artifact = Filter { players: false, creatures: false, planeswalkers: false, artifacts: true, ..Filter::ANY };
                let defender = Filter { creature_needs_defender: true, ..CREATURE };
                let sweep = Effect::DamageEachOpponentAndTheirs { amount: 1, player: false, planeswalkers: false };
                modes(
                    d,
                    vec![
                        Ability::new(vec![artifact], vec![Effect::Destroy(0)]),
                        Ability::new(vec![defender], vec![Effect::Destroy(0)]),
                        Ability::new(vec![], vec![sweep]),
                    ],
                )
            },
        ),
        "Debt to the Deathless" => s(
            &["Each opponent loses two times X life. You gain life equal to the life lost this way."],
            |d, _| spell(d, vec![], vec![Effect::DrainXTimes(2)]),
        ),
        "Wall of Reverence" => s(
            &["At the beginning of your end step, you may gain life equal to the power of target creature you control."],
            |d, _| may(d, When::EndStep { your_turn_only: true }, vec![YOUR_CREATURE], vec![Effect::GainLifeSlotPower(0)]),
        ),
        "Buried Ruin" => s(
            &["{T}: Add {C}.", "{2}, {T}, Sacrifice this land: Return target artifact card from your graveyard to your hand."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let artifact_card = Filter { artifact_cards: true, ..graveyard_cards(false, Controller::You) };
                let n = activated(d, "{2}", true, vec![artifact_card], vec![Effect::Bounce(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Tomb of the Spirit Dragon" => s(&["{T}: Add {C}.", "{2}, {T}: You gain 1 life for each colorless creature you control."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            activated(d, "{2}", true, vec![], vec![Effect::GainLifePerColorlessCreatureYouControl]);
        }),
        "Zhalfirin Void" => s(&["When this land enters, scry 1.", "{T}: Add {C}."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            on(d, When::Enters, vec![], vec![Effect::Scry { n: 1 }]);
        }),
        "All Is Dust" => s(&["Each player sacrifices all permanents they control that are one or more colors."], |d, _| {
            spell(d, vec![], vec![Effect::SacrificeAllColoredPermanents]);
        }),
        "Bane of Bala Ged" => s(&["Whenever this creature attacks, defending player exiles two permanents they control."], |d, _| {
            // 1v1: the defending player is the opponent.
            on(d, When::Attacks, vec![], vec![Effect::OpponentExilesPermanents(2)]);
        }),
        "Portal to Phyrexia" => s(
            &[
                "When this artifact enters, each opponent sacrifices three creatures of their choice.",
                "At the beginning of your upkeep, put target creature card from a graveyard onto the battlefield under your control. It's a Phyrexian in addition to its other types.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::SacrificeCreatures { who: Who::EachOpponent, n: 3 }]);
                let reanimate = Effect::ReanimateWithSubtype { slot: 0, subtype: "Phyrexian" };
                on(d, When::Upkeep { your_turn_only: true }, vec![graveyard_cards(true, Controller::Any)], vec![reanimate]);
            },
        ),
        // ---- Core theme d3, batch 15 ----
        "Fade from History" => s(
            &["Each player who controls an artifact or enchantment creates a 2/2 green Bear creature token. Then destroy all artifacts and enchantments."],
            |d, t| {
                let bears = Effect::EachPlayerWithArtifactOrEnchantmentCreatesToken { def: t.bear };
                let destroy = Effect::DestroyAllMatching { artifacts: true, enchantments: true, creature_mv: (0, 0) };
                spell(d, vec![], vec![bears, destroy]);
            },
        ),
        "Warping Wail" => s(
            &[
                "Choose one —",
                "• Exile target creature with power or toughness 1 or less.",
                "• Counter target sorcery spell.",
                "• Create a 1/1 colorless Eldrazi Scion creature token. It has \"Sacrifice this token: Add {C}.\"",
            ],
            |d, t| {
                let small = Filter { creature_power_or_toughness_at_most: Some(1), ..CREATURE };
                let sorcery = Filter { spell_sorcery: true, ..SPELL };
                modes(
                    d,
                    vec![
                        Ability::new(vec![small], vec![Effect::Exile(0)]),
                        Ability::new(vec![sorcery], vec![Effect::Counter(0)]),
                        Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: t.eldrazi_scion, n: 1 }]),
                    ],
                )
            },
        ),
        "Exalted Flamer of Tzeentch" => s(
            &[
                "Sorcerous Inspiration — At the beginning of your upkeep, return an instant or sorcery card at random from your graveyard to your hand.",
                "Fire of Tzeentch — Whenever you cast an instant or sorcery spell, this creature deals 1 damage to each opponent.",
            ],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::ReturnRandomInstantOrSorceryFromGraveyard]);
                on(d, When::YouCastInstantOrSorcery, vec![], vec![damage(1, Recipient::EachOpponent)]);
            },
        ),
        "Expressive Iteration" => s(
            &["Look at the top three cards of your library. Put one of them into your hand, put one of them on the bottom of your library, and exile one of them. You may play the exiled card this turn."],
            |d, _| spell(d, vec![], vec![Effect::LookHandBottomExilePlay(3)]),
        ),
        "Mission Briefing" => s(
            &["Surveil 2, then choose an instant or sorcery card in your graveyard. You may cast it this turn. If that spell would be put into your graveyard, exile it instead."],
            |d, _| spell(d, vec![], vec![Effect::Surveil { n: 2 }, Effect::ChooseGraveyardSpellToCastThisTurn]),
        ),
        "Mizzix's Mastery" => s(
            &[
                "Exile target card that's an instant or sorcery from your graveyard. For each card exiled this way, copy it, and you may cast the copy without paying its mana cost. Exile Mizzix's Mastery.",
                "Overload {5}{R}{R}{R}",
            ],
            |d, _| {
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                spell(d, vec![card], vec![Effect::ExileCastCopyFree(0), Effect::ExileSourceSpell]);
                // Overload {5}{R}{R}{R} is cast as a {2}{R}{R} kicker on {3}{R}: the same total, and
                // "kicked" swaps in the overloaded text ("each" instead of "target"), as Rise and Shine.
                d.kicker = ManaCost::parse("{2}{R}{R}");
                d.kicked_spell = Some(Ability::new(vec![], vec![Effect::ExileCastCopyFreeEachInstantSorcery, Effect::ExileSourceSpell]));
            },
        ),
        // ---- Core theme d3, batch 18 ----
        "Minamo, School at Water's Edge" => s(&["{T}: Add {U}.", "{U}, {T}: Untap target legendary permanent."], |d, _| {
            lands_mana(d, &[Color::Blue]);
            let legendary = Filter { legendary_only: true, ..PERMANENT };
            activated(d, "{U}", true, vec![legendary], vec![Effect::UntapTarget(0)]);
        }),
        "Torment of Hailfire" => s(
            &["Repeat the following process X times. Each opponent loses 3 life unless that player sacrifices a nonland permanent of their choice or discards a card."],
            |d, _| spell(d, vec![], vec![Effect::OpponentLosesUnlessSacrificesOrDiscardsX { life: 3 }]),
        ),
        "Ensnare" => s(
            &["You may return two Islands you control to their owner's hand rather than pay this spell's mana cost.", "Tap all creatures."],
            |d, _| {
                d.mana_ext.alt_cost_ext = Some(bolt_core::card::AltCostExt {
                    return_lands: 2,
                    return_subtype: Some("Island"),
                    ..Default::default()
                });
                spell(d, vec![], vec![Effect::TapAllCreatures]);
            },
        ),
        "Kinnan, Bonder Prodigy" => s(
            &[
                "Whenever you tap a nonland permanent for mana, add one mana of any type that permanent produced.",
                "{5}{G}{U}: Look at the top five cards of your library. You may put a non-Human creature card from among them onto the battlefield. Put the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                d.mana_ext.nonland_add_same = true;
                let look = Effect::LookAtTop { n: 5, pick: Pick::NonHumanCreature, chosen_to: LookTo::Battlefield, rest_to: LookRest::BottomRandom };
                activated(d, "{5}{G}{U}", false, vec![], vec![look]);
            },
        ),
        "Orcish Bowmasters" => s(
            &["When this creature enters and whenever an opponent draws a card except the first one they draw in each of their draw steps, this creature deals 1 damage to any target. Then amass Orcs 1."],
            |d, t| {
                let ping = || vec![damage(1, Recipient::Target(0)), Effect::Amass { subtype: "Orc", n: 1, def: t.orc_army }];
                on(d, When::Enters, vec![Filter::ANY], ping());
                on(d, When::OpponentDrawsExceptFirstInDrawStep, vec![Filter::ANY], ping());
            },
        ),
        "Cloudstone Curio" => s(
            &["Whenever a nonartifact permanent you control enters, you may return another permanent you control that shares a permanent type with it to its owner's hand."],
            |d, _| {
                let it = Filter { triggering: true, ..PERMANENT };
                on(d, When::NonartifactPermanentYouControlEnters, vec![it], vec![Effect::MayReturnAnotherSharingType(0)]);
            },
        ),
        "Teething Wurmlet" => s(
            &[
                "This creature has deathtouch as long as you control three or more artifacts.",
                "Whenever an artifact you control enters, you gain 1 life. If this is the first time this ability has resolved this turn, put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                d.statics.push(Static {
                    keywords: Keywords::DEATHTOUCH,
                    condition: Some(StaticCondition::ControlArtifactsAtLeast(3)),
                    ..neutral_static()
                });
                let gain = Effect::GainLifeCountersIfFirstResolutionThisTurn { life: 1, counters: 1 };
                on(d, When::ArtifactYouControlEnters, vec![], vec![gain]);
            },
        ),
        "Sanctum of Ugin" => s(
            &[
                "{T}: Add {C}.",
                "Whenever you cast a colorless spell with mana value 7 or greater, you may sacrifice this land. If you do, search your library for a colorless creature card, reveal it, put it into your hand, then shuffle.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let search = Effect::Search { what: SearchFor::ColorlessCreature, to: SearchTo::Hand, n: 1, kicked_n: None };
                may(d, When::YouCastColorlessMvAtLeast(7), vec![], vec![Effect::SacrificeSource, search]);
            },
        ),
        "Rishkar's Expertise" => s(
            &[
                "Draw cards equal to the greatest power among creatures you control.",
                "You may cast a spell with mana value 5 or less from your hand without paying its mana cost.",
            ],
            |d, _| spell(d, vec![], vec![Effect::DrawGreatestPowerYouControl, Effect::MayCastFromHandFree { max_mv: 5 }]),
        ),
        // ---- Core theme d3, batch 20 ----
        "Dragon Tempest" => s(
            &[
                "Whenever a creature you control with flying enters, it gains haste until end of turn.",
                "Whenever a Dragon you control enters, it deals X damage to any target, where X is the number of Dragons you control.",
            ],
            |d, _| {
                let it = Filter { triggering: true, ..CREATURE };
                on(d, When::CreatureWithFlyingYouControlEnters, vec![it], vec![Effect::Grant { slot: 0, keywords: Keywords::HASTE }]);
                let burn = Effect::SlotDealsDamagePerSubtypeYouControl { from: 0, to: 1, sub: "Dragon" };
                on(d, When::AnotherYouControlEntersWithAnySubtype(&["Dragon"]), vec![it, Filter::ANY], vec![burn]);
            },
        ),
        "Ledger Shredder" => s(
            &["Whenever a player casts their second spell each turn, this creature connives."],
            |d, _| on(d, When::PlayerCastsSecondSpell, vec![], vec![Effect::ConniveSelf]),
        ),
        "Ancient Brass Dragon" => s(
            &["Whenever this creature deals combat damage to a player, roll a d20. When you do, put any number of target creature cards with total mana value X or less from graveyards onto the battlefield under your control, where X is the result."],
            |d, _| on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::RollD20ReanimateTotalManaValue]),
        ),
        // ---- Core theme d3, batch 21 ----
        "Lord of Extinction" => s(
            &["Lord of Extinction's power and toughness are each equal to the number of cards in all graveyards."],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let s = d.statics.last_mut().expect("just added");
                (s.power, s.toughness, s.scale) = (1, 1, Some(Scale::PerCardInAllGraveyards));
            },
        ),
        "Accursed Marauder" => s(
            &["When this creature enters, each player sacrifices a nontoken creature of their choice."],
            |d, _| on(d, When::Enters, vec![], vec![Effect::EachPlayerSacrificesNontokenCreature]),
        ),
        "Drana, Liberator of Malakir" => s(
            &["Whenever Drana deals combat damage to a player, put a +1/+1 counter on each attacking creature you control."],
            |d, _| on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::CountersOnEachAttackingYouControl]),
        ),
        "Canopy Gargantuan" => s(
            &[
                "Flying, ward {2}",
                "At the beginning of your upkeep, put a number of +1/+1 counters on each other creature you control equal to that creature's toughness.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::FLYING);
                d.ward = ManaCost::parse("{2}");
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::CountersOnOthersEqualToughness]);
            },
        ),
        "Vampire Hexmage" => s(&["Sacrifice this creature: Remove all counters from target permanent."], |d, _| {
            let n = activated(d, "", false, vec![PERMANENT], vec![Effect::RemoveEveryKindOfCounter(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Takenuma, Abandoned Mire" => s(
            &[
                "{T}: Add {B}.",
                "Channel \u{2014} {3}{B}, Discard this card: Mill three cards, then return a creature or planeswalker card from your graveyard to your hand. This ability costs {1} less to activate for each legendary creature you control.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Black]));
                let back = Effect::ReturnPickFromGraveyardToHand(Pick::CreatureOrPlaneswalker);
                let n = activated(d, "{3}{B}", false, vec![], vec![Effect::Mill { who: Who::You, n: 3 }, back]);
                d.activated[n].from_hand_discard = true;
                d.activated[n].less_per_legendary_creature = true;
            },
        ),
        // ---- Core theme d3, batch 22 ----
        "Organic Extinction" => s(&["Improvise", "Destroy all nonartifact creatures."], |d, _| {
            d.mana_ext.improvise = true;
            spell(d, vec![], vec![Effect::DestroyAllNonartifactCreatures]);
        }),
        "Camellia, the Seedmiser" => s(
            &[
                "Other Squirrels you control have menace.",
                "Whenever you sacrifice one or more Foods, create a 1/1 green Squirrel creature token.",
                "{2}, Forage: Put a +1/+1 counter on each other Squirrel you control.",
            ],
            |d, t| {
                d.keywords = d.keywords.with(Keywords::MENACE);
                d.statics.push(Static {
                    scope: Scope::OtherYourSubtype("Squirrel"),
                    keywords: Keywords::MENACE,
                    ..neutral_static()
                });
                let squirrel = Effect::CreateToken { who: Who::You, def: t.squirrel, n: 1 };
                on(d, When::YouSacrificeOneOrMoreSubtype("Food"), vec![], vec![squirrel]);
                let n = activated(d, "{2}", false, vec![], vec![Effect::CountersOnOtherYourSubtype("Squirrel")]);
                d.activated[n].forage = true;
            },
        ),
        "Dig Through Time" => s(
            &[
                "Delve",
                "Look at the top seven cards of your library. Put two of them into your hand and the rest on the bottom of your library in any order.",
            ],
            |d, _| {
                d.mana_ext.delve = true;
                spell(d, vec![], vec![Effect::LookTakeTwoBottomAnyOrder(7)]);
            },
        ),
        "Mikaeus, the Unhallowed" => s(
            &[
                "Whenever a Human deals damage to you, destroy it.",
                "Other non-Human creatures you control get +1/+1 and have undying.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::INTIMIDATE);
                let it = Filter { triggering: true, ..CREATURE };
                on(d, When::SubtypeDealsDamageToYou("Human"), vec![it], vec![Effect::Destroy(0)]);
                d.statics.push(Static {
                    scope: Scope::OtherYourNonHumanCreatures,
                    power: 1,
                    toughness: 1,
                    keywords: Keywords::UNDYING,
                    ..neutral_static()
                });
            },
        ),
        "Fabled Passage" => s(
            &["{T}, Sacrifice this land: Search your library for a basic land card, put it onto the battlefield tapped, then shuffle. Then if you control four or more lands, untap that land."],
            |d, _| {
                let n = activated(d, "", true, vec![], vec![search(SearchFor::BasicLand, SearchTo::BattlefieldTappedUntapIfLands(4))]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Malcolm, Alluring Scoundrel" => s(
            &[
                "Whenever Malcolm deals combat damage to a player, put a chorus counter on it. Draw a card, then discard a card. If there are four or more chorus counters on Malcolm, you may cast the discarded card without paying its mana cost.",
            ],
            |d, _| {
                // Chorus counters are its own kind (`Object::kind_counters`).
                let loot = vec![Effect::KindCounterSelf(1), draw(1), Effect::DiscardThenMayCastFreeIfKindCounters(4)];
                on(d, When::DealsCombatDamageToPlayer, vec![], loot);
            },
        ),
        "Brightcap Badger // Fungus Frolic" => s(
            &[
                "Each Fungus and Saproling you control has \"{T}: Add {G}.\"",
                "At the beginning of your end step, create a 1/1 green Saproling creature token.",
                "Omen: Create two 1/1 green Saproling creature tokens.",
            ],
            |d, t| {
                d.your_subtypes_tap_for_green = &["Fungus", "Saproling"];
                let one = Effect::CreateToken { who: Who::You, def: t.saproling, n: 1 };
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![one]);
                let two = Effect::CreateToken { who: Who::You, def: t.saproling, n: 2 };
                omen(d, Ability::new(vec![], vec![two]));
                d.adventure = true;
            },
        ),
        "Shanna, Sisay's Legacy" => s(
            &[
                "Shanna can't be the target of abilities your opponents control.",
                "Shanna gets +1/+1 for each creature you control.",
            ],
            |d, _| {
                d.untargetable_by_opponents_abilities = true;
                d.statics.push(Static {
                    power: 1,
                    toughness: 1,
                    scale: Some(Scale::PerCreatureYouControl),
                    ..neutral_static()
                });
            },
        ),
        "Chandra, Dressed to Kill" => s(
            &[
                "+1: Add {R}. Chandra deals 1 damage to up to one target player or planeswalker.",
                "+1: Exile the top card of your library. If it's red, you may cast it this turn.",
                "−7: Exile the top five cards of your library. You may cast red spells from among them this turn. You get an emblem with \"Whenever you cast a red spell, this emblem deals X damage to any target, where X is the amount of mana spent to cast that spell.\"",
            ],
            |d, _| {
                // Trigger 0 belongs to the emblem (d4's EmblemKind::OnYourColorSpellCast).
                let n = d.triggers.len();
                let emblem_damage = Effect::Subsystem(SubsystemEffect::DamageManaSpentOnThatSpell(0));
                on(d, When::Never, vec![Filter::ANY], vec![emblem_damage]);
                let player_or_walker = Filter { creatures: false, ..Filter::ANY };
                let ping = vec![Effect::AddMana { color: Color::Red, n: 1 }, damage(1, Recipient::Target(0))];
                loyalty(d, 1, up_to(vec![player_or_walker], ping));
                let one = Effect::ExileTopCastColorThisTurn { n: 1, color: Color::Red };
                loyalty(d, 1, Ability::new(vec![], vec![one]));
                let five = Effect::ExileTopCastColorThisTurn { n: 5, color: Color::Red };
                let emblem = Effect::Emblem(EmblemKind::OnYourColorSpellCast { color: Color::Red as usize, trigger: n });
                loyalty(d, -7, Ability::new(vec![], vec![five, emblem]));
            },
        ),
        "Adept Watershaper" => s(&["Other tapped creatures you control have indestructible."], |d, _| {
            d.statics.push(Static {
                scope: Scope::OtherYourTappedCreatures,
                keywords: Keywords::INDESTRUCTIBLE,
                ..neutral_static()
            });
        }),
        "Riverguard's Reflexes" => s(
            &["Target creature gets +2/+2 and gains first strike until end of turn. Untap it."],
            |d, _| {
                let effects = vec![
                    Effect::Pump { slot: 0, power: 2, toughness: 2 },
                    Effect::Grant { slot: 0, keywords: Keywords::FIRST_STRIKE },
                    Effect::UntapTarget(0),
                ];
                spell(d, vec![CREATURE], effects);
            },
        ),
        "Keep Out" => s(
            &[
                "Choose one —",
                "• Keep Out deals 4 damage to target tapped creature.",
                "• Destroy target enchantment.",
            ],
            |d, _| {
                let tapped = Filter { tapped_only: true, ..CREATURE };
                let enchantment = Filter { artifacts: false, ..ARTIFACT_OR_ENCHANTMENT };
                modes(
                    d,
                    vec![
                        Ability::new(vec![tapped], vec![damage(4, Recipient::Target(0))]),
                        Ability::new(vec![enchantment], vec![Effect::Destroy(0)]),
                    ],
                );
            },
        ),
        "Terminate" => s(&["Destroy target creature. It can't be regenerated."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::DestroyNoRegen(0)])
        }),
        "Sear" => s(&["Sear deals 4 damage to target creature or planeswalker."], |d, _| {
            spell(d, vec![CREATURE_OR_PLANESWALKER], vec![damage(4, Recipient::Target(0))])
        }),
        "Boulder Dash" => s(
            &["Boulder Dash deals 2 damage to any target and 1 damage to any other target."],
            |d, _| {
                // Two slots of one filter take two different targets (CR 115.3).
                let effects = vec![damage(2, Recipient::Target(0)), damage(1, Recipient::Target(1))];
                spell(d, vec![Filter::ANY, Filter::ANY], effects);
            },
        ),
        "Goatnap" => s(
            &["Gain control of target creature until end of turn. Untap that creature. It gains haste until end of turn. If that creature is a Goat, it also gets +3/+0 until end of turn."],
            |d, _| {
                let effects = vec![
                    Effect::GainControlUntilEot(0),
                    Effect::UntapTarget(0),
                    Effect::Grant { slot: 0, keywords: Keywords::HASTE },
                    Effect::PumpIfSubtype { slot: 0, subtype: "Goat", power: 3, toughness: 0 },
                ];
                spell(d, vec![CREATURE], effects);
            },
        ),
        "Crib Swap" => s(
            &[
                "Changeling",
                "Exile target creature. Its controller creates a 1/1 colorless Shapeshifter creature token with changeling.",
            ],
            |d, t| {
                d.changeling = true;
                let token = Effect::CreateToken { who: Who::ControllerOf(0), def: t.shapeshifter_changeling_1, n: 1 };
                spell(d, vec![CREATURE], vec![Effect::Exile(0), token]);
            },
        ),
        "Kinscaer Sentry" => s(
            &["Whenever this creature attacks, you may put a creature card with mana value X or less from your hand onto the battlefield tapped and attacking, where X is the number of attacking creatures you control."],
            |d, _| on(d, When::Attacks, vec![], vec![Effect::CreatureFromHandAttackingMvAtMostAttackers]),
        ),
        "Alesha, Who Smiles at Death" => s(
            &["Whenever Alesha attacks, you may pay {W/B}{W/B}. If you do, return target creature card with power 2 or less from your graveyard to the battlefield tapped and attacking."],
            |d, _| {
                let card = Filter { creature_max_power: Some(2), ..graveyard_cards(true, Controller::You) };
                let pay = Effect::MayPay(ManaCost::parse("{W/B}{W/B}").expect("hybrid"));
                on(d, When::Attacks, vec![card], vec![pay, Effect::ReturnSlotToBattlefieldAttacking(0)]);
            },
        ),
        "Ride the Shoopuf" => s(
            &[
                "Landfall — Whenever a land you control enters, put a +1/+1 counter on target creature you control.",
                "{5}{G}{G}: This enchantment becomes a 7/7 Beast creature in addition to its other types.",
            ],
            |d, _| {
                on(d, When::LandYouControlEnters, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                let beast = Effect::SourceBecomesCreature { power: 7, toughness: 7, subtypes: &["Beast"] };
                activated(d, "{5}{G}{G}", false, vec![], vec![beast]);
            },
        ),
        "Kodama of the East Tree" => s(
            &[
                "Whenever another permanent you control enters, if it wasn't put onto the battlefield with this ability, you may put a permanent card with equal or lesser mana value from your hand onto the battlefield.",
                "Partner",
            ],
            // "Partner" is deck building only (CR 702.124).
            |d, _| on(d, When::AnotherPermanentYouControlEnters, vec![], vec![Effect::MayPutPermanentFromHandMvAtMostExtra]),
        ),
        "Noggle the Mind" => s(
            &[
                "Enchant creature",
                "Enchanted creature loses all abilities and is a colorless Noggle with base power and toughness 1/1.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.enchanted_creature_type_becomes = Some("Noggle");
                d.statics.push(Static {
                    scope: Scope::Attached,
                    lose_abilities: true,
                    base_pt: Some((1, 1)),
                    set_colors: Some([false; 5]),
                    ..neutral_static()
                });
            },
        ),
        "Maskwood Nexus" => s(
            &[
                "Creatures you control are every creature type. The same is true for creature spells you control and creature cards you own that aren't on the battlefield.",
                "{3}, {T}: Create a 2/2 blue Shapeshifter creature token with changeling.",
            ],
            |d, t| {
                d.your_creatures_every_creature_type = true;
                let token = Effect::CreateToken { who: Who::You, def: t.shapeshifter_changeling_blue, n: 1 };
                activated(d, "{3}", true, vec![], vec![token]);
            },
        ),
        "Jin-Gitaxias, Progress Tyrant" => s(
            &[
                "Whenever you cast an artifact, instant, or sorcery spell, copy that spell. You may choose new targets for the copy. This ability triggers only once each turn.",
                "Whenever an opponent casts an artifact, instant, or sorcery spell, counter that spell. This ability triggers only once each turn.",
            ],
            |d, _| {
                on(d, When::YouCastArtifactInstantOrSorceryOnceEachTurn, vec![], vec![Effect::CopyExtraSpell]);
                on(d, When::OpponentCastsArtifactInstantOrSorceryOnceEachTurn, vec![], vec![Effect::CounterExtra]);
            },
        ),
        "Silence" => s(&["Your opponents can't cast spells this turn."], |d, _| {
            spell(d, vec![], vec![Effect::OpponentsCantCastThisTurn])
        }),
        "Drannith Magistrate" => s(&["Your opponents can't cast spells from anywhere other than their hands."], |d, _| {
            d.opponents_cast_only_from_hand = true;
        }),
        "Vizier of Remedies" => s(
            &["If one or more -1/-1 counters would be put on a creature you control, that many -1/-1 counters minus one are put on it instead."],
            |d, _| d.your_minus_counters_minus_one = true,
        ),
        "Mental Misstep" => s(&["Counter target spell with mana value 1."], |d, _| {
            let one = Filter { spell_min_mana_value: Some(1), max_mana_value: Some(1), ..SPELL };
            spell(d, vec![one], vec![Effect::Counter(0)]);
        }),
        "Spell Pierce" => s(&["Counter target noncreature spell unless its controller pays {2}."], |d, _| {
            let noncreature = Filter { spell_creature: Some(false), ..SPELL };
            spell(d, vec![noncreature], vec![Effect::CounterUnlessPays(0, 2, 2)]);
        }),
        "Dismember" => s(&["Target creature gets -5/-5 until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: -5, toughness: -5 }])
        }),
        "Opposition Agent" => s(
            &[
                "You control your opponents while they're searching their libraries.",
                "While an opponent is searching their library, they exile each card they find. You may play those cards for as long as they remain exiled, and you may spend mana as though it were mana of any color to cast them.",
            ],
            // The Agent's controller answers an opponent's library searches (`Game::chooser`) and
            // what they find is exiled for it to play (game/oa.rs).
            |d, _| d.opponents_searches_exiled_for_you = true,
        ),
        "Ram Through" => s(
            &["Target creature you control deals damage equal to its power to target creature you don't control. If the creature you control has trample, excess damage is dealt to that creature's controller instead."],
            |d, _| {
                let theirs = Filter { controller: Controller::Opponent, ..CREATURE };
                spell(d, vec![YOUR_CREATURE, theirs], vec![Effect::BiteTrampleExcess { from: 0, to: 1 }]);
            },
        ),
        "Scale Up" => s(
            &[
                "Until end of turn, target creature you control becomes a green Wurm with base power and toughness 6/4.",
                "Overload {4}{G}{G}",
            ],
            |d, _| {
                let wurm = |slot| Effect::BecomeBaseEot {
                    slot,
                    power: 6,
                    toughness: 4,
                    colors: [false, false, false, false, true],
                    subtype: &["Wurm"],
                };
                spell(d, vec![YOUR_CREATURE], vec![wurm(Some(0))]);
                d.alt_cost = Some((ManaCost::parse("{4}{G}{G}").expect("cost"), 0));
                d.overload_spell = Some(Ability::new(vec![], vec![wurm(None)]));
            },
        ),
        "Roiling Regrowth" => s(
            &["Sacrifice a land. Search your library for up to two basic land cards, put them onto the battlefield tapped, then shuffle."],
            |d, _| {
                let find = Effect::Search { what: SearchFor::BasicLand, to: SearchTo::Battlefield { tapped: true }, n: 2, kicked_n: None };
                spell(d, vec![], vec![Effect::SacrificeLands(1), find]);
            },
        ),
        "Planar Engineering" => s(
            &["Sacrifice two lands. Search your library for four basic land cards, put them onto the battlefield tapped, then shuffle."],
            |d, _| {
                let find = Effect::Search { what: SearchFor::BasicLand, to: SearchTo::Battlefield { tapped: true }, n: 4, kicked_n: None };
                spell(d, vec![], vec![Effect::SacrificeLands(2), find]);
            },
        ),
        "Entish Restoration" => s(
            &["Sacrifice a land. Search your library for up to two basic land cards, put them onto the battlefield tapped, then shuffle. If you control a creature with power 4 or greater, instead search your library for up to three basic land cards, put them onto the battlefield tapped, then shuffle."],
            |d, _| {
                let find = Effect::SearchMoreIfControlPower {
                    what: SearchFor::BasicLand,
                    to: SearchTo::Battlefield { tapped: true },
                    n: 2,
                    more: 3,
                    power: 4,
                };
                spell(d, vec![], vec![Effect::SacrificeLands(1), find]);
            },
        ),
        "Archdruid's Charm" => s(
            &[
                "Choose one —",
                "• Search your library for a creature or land card and reveal it. Put it onto the battlefield tapped if it's a land card. Otherwise, put it into your hand. Then shuffle.",
                "• Put a +1/+1 counter on target creature you control. It deals damage equal to its power to target creature you don't control.",
                "• Exile target artifact or enchantment.",
            ],
            |d, _| {
                let theirs = Filter { controller: Controller::Opponent, ..CREATURE };
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![search(SearchFor::CreatureOrLand, SearchTo::TappedIfLandElseHand)]),
                        Ability::new(
                            vec![YOUR_CREATURE, theirs],
                            vec![Effect::Counters { slot: 0, n: 1 }, Effect::Bite { from: 0, to: 1 }],
                        ),
                        Ability::new(vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Exile(0)]),
                    ],
                );
            },
        ),
        "Ad Nauseam" => s(
            &["Reveal the top card of your library and put that card into your hand. You lose life equal to its mana value. You may repeat this process any number of times."],
            |d, _| spell(d, vec![], vec![Effect::AdNauseam]),
        ),
        "Vraska, Betrayal's Sting" => s(
            &[
                "Compleated",
                "0: You draw a card and lose 1 life. Proliferate.",
                "\u{2212}2: Target creature becomes a Treasure artifact with \"{T}, Sacrifice this artifact: Add one mana of any color\" and loses all other card types and abilities.",
                "\u{2212}9: If target player has fewer than nine poison counters, they get a number of poison counters equal to the difference.",
            ],
            |d, _| {
                d.mana_ext.compleated = true; // d1's
                let zero = vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }, Effect::Proliferate];
                loyalty(d, 0, Ability::new(vec![], zero));
                loyalty(d, -2, Ability::new(vec![CREATURE], vec![Effect::BecomeTreasure(0)]));
                let player = Filter { creatures: false, planeswalkers: false, ..Filter::ANY };
                loyalty(d, -9, Ability::new(vec![player], vec![Effect::TargetPlayerPoisonUpTo { slot: 0, n: 9 }]));
            },
        ),
        "Skyscribing" => s(
            &[
                "Each player draws X cards.",
                "Forecast — {2}{U}, Reveal this card from your hand: Each player draws a card.",
            ],
            |d, _| {
                spell(d, vec![], vec![Effect::EachPlayerDrawsX]);
                let each = vec![
                    Effect::Draw { who: Who::You, n: 1 },
                    Effect::Draw { who: Who::EachOpponent, n: 1 },
                ];
                let n = activated(d, "{2}{U}", false, vec![], each);
                d.activated[n].forecast = true;
                d.activated[n].once_each_turn = true;
            },
        ),
        // Core theme d3, batch 38 (Raffine)
        "Mausoleum Wanderer" => s(
            &[
                "Whenever another Spirit you control enters, this creature gets +1/+1 until end of turn.",
                "Sacrifice this creature: Counter target instant or sorcery spell unless its controller pays {X}, where X is this creature's power.",
            ],
            |d, _| {
                let pump = Effect::PumpSelf { power: 1, toughness: 1 };
                on(d, When::AnotherYouControlEntersWithSubtype("Spirit"), vec![], vec![pump]);
                let instant_or_sorcery = Filter { spell_instant_or_sorcery: true, ..SPELL };
                let counter = vec![Effect::CounterUnlessPaysSourcePower(0)];
                let n = activated(d, "{0}", false, vec![instant_or_sorcery], counter);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Skycat Sovereign" => s(
            &[
                "This creature gets +1/+1 for each other creature you control with flying.",
                "{2}{W}{U}: Create a 1/1 white Cat Bird creature token with flying.",
            ],
            |d, t| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness, st.scale) = (1, 1, Some(Scale::PerOtherYourCreatureWithFlying));
                let cat_bird = Effect::CreateToken { who: Who::You, def: t.cat_bird, n: 1 };
                activated(d, "{2}{W}{U}", false, vec![], vec![cat_bird]);
            },
        ),
        // Core theme d3, batch 38 (Henrika; d4's dice)
        "Underdark Rift" => s(
            &[
                "{T}: Add {C}.",
                "{5}, {T}, Exile this land: Roll a d10. Put target artifact, creature, or planeswalker into its owner's library just beneath the top X cards of that library, where X is the result. Activate only as a sorcery.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let what = Filter { players: false, artifacts: true, ..Filter::ANY };
                let roll = Effect::Subsystem(SubsystemEffect::RollDiePutTargetBeneathTop { sides: 10, slot: 0 });
                let n = activated(d, "{5}", true, vec![what], vec![roll]);
                d.activated[n].exile_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        // Core theme d3, batch 38 (Vaevictis Asmadi)
        "Crux of Fate" => s(
            &["Choose one —", "• Destroy all Dragon creatures.", "• Destroy all non-Dragon creatures."],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![Effect::DestroyAllCreaturesWithSubtype("Dragon")]),
                        Ability::new(vec![], vec![Effect::DestroyAllCreaturesExceptSubtype("Dragon")]),
                    ],
                );
            },
        ),
        "Apocalypse" => s(&["Exile all permanents. You discard your hand."], |d, _| {
            spell(d, vec![], vec![Effect::ExileAllPermanents, Effect::YouDiscardHand]);
        }),
        "Karrthus, Tyrant of Jund" => s(
            &[
                "When Karrthus enters, gain control of all Dragons, then untap all Dragons.",
                "Other Dragon creatures you control have haste.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::GainControlAllSubtypeThenUntap("Dragon")]);
                static_on(d, Scope::OtherYourSubtype("Dragon"), false, Keywords::HASTE);
            },
        ),
        "Vaevictis Asmadi, the Dire" => s(
            &["Whenever Vaevictis Asmadi attacks, for each player, choose target permanent that player controls. Those players sacrifice those permanents. Each player who sacrificed a permanent this way reveals the top card of their library, then puts it onto the battlefield if it's a permanent card."],
            |d, _| {
                // Yours, then one per opponent who has one (lane PD's per-player slots).
                let mut targets = vec![PERMANENT.controlled_by(Controller::You)];
                targets.extend(per_player(PERMANENT.controlled_by(Controller::Opponent), bolt_core::LpPdSlot::Each));
                let n = targets.len() as u8;
                on(d, When::Attacks, targets, vec![Effect::SacrificeTargetsRevealTopPermanent(n)]);
                d.triggers.last_mut().expect("just added").ability.min_targets = Some(2);
            },
        ),
        "Kindred Summons" => s(
            &["Choose a creature type. Reveal cards from the top of your library until you reveal X creature cards of the chosen type, where X is the number of creatures you control of that type. Put those cards onto the battlefield, then shuffle the rest of the revealed cards into your library."],
            |d, _| spell(d, vec![], vec![Effect::KindredSummons]),
        ),
        "Shadowspear" => s(
            &[
                "Equipped creature gets +1/+1 and has trample and lifelink.",
                "{1}: Permanents your opponents control lose hexproof and indestructible until end of turn.",
                "Equip {2}",
            ],
            |d, _| {
                attached(d, false, 1, 1, Keywords::TRAMPLE.with(Keywords::LIFELINK));
                activated(d, "{1}", false, vec![], vec![Effect::OpponentsPermanentsLoseHexproofIndestructibleEot]);
                equip(d, "{2}");
            },
        ),
        // Core theme d3, batch 39 (idea decks: Kenrith, Tifa)
        "Brain Freeze" => s(&["Target player mills three cards.", "Storm"], |d, _| {
            let player = Filter { creatures: false, planeswalkers: false, ..Filter::ANY };
            spell(d, vec![player], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 3 }]);
            on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpell { storm: true }]);
        }),
        "Blackblade Reforged" => s(
            &[
                "Equipped creature gets +1/+1 for each land you control.",
                "Equip legendary creature {3}",
                "Equip {7}",
            ],
            |d, _| {
                attached(d, false, 1, 1, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::PerLandYouControl);
                let legendary = Filter { legendary_only: true, ..YOUR_CREATURE };
                let n = activated(d, "{3}", false, vec![legendary], vec![Effect::Attach { slot: 0 }]);
                d.activated[n].sorcery = true;
                equip(d, "{7}");
            },
        ),
        // Core theme d3, batch 41 (idea decks: Sythis, Toski, Ratadrabik)
        "Darksteel Mutation" => s(
            &[
                "Enchant creature",
                "Enchanted creature is an Insect artifact creature with base power and toughness 0/1 and has indestructible, and it loses all other abilities, card types, and creature types.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.enchanted_creature_type_becomes = Some("Insect");
                d.enchanted_card_types_become = Some(Types {
                    artifact: true,
                    creature: true,
                    ..Types::default()
                });
                d.statics.push(Static {
                    scope: Scope::Attached,
                    lose_abilities: true,
                    base_pt: Some((0, 1)),
                    keywords: Keywords::INDESTRUCTIBLE,
                    ..neutral_static()
                });
            },
        ),
        "Ashaya, Soul of the Wild" => s(
            &[
                "Ashaya's power and toughness are each equal to the number of lands you control.",
                "Nontoken creatures you control are Forest lands in addition to their other types.",
            ],
            |d, _| {
                d.pt_lands = true;
                d.your_nontoken_creatures_are_forest_lands = true;
                // A Forest's "{T}: Add {G}" (CR 305.6), in the mana-source pass.
                d.your_subtypes_tap_for_green = &["Forest"];
                d.statics.push(neutral_static()); // so it's among the static sources
            },
        ),
        "Loran's Escape" => s(&["Target artifact or creature gains hexproof and indestructible until end of turn. Scry 1."], |d, _| {
            let f = Filter { artifacts: true, ..CREATURE };
            let keywords = Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE);
            spell(d, vec![f], vec![Effect::Grant { slot: 0, keywords }, Effect::Scry { n: 1 }]);
        }),
        "Kenrith's Transformation" => s(
            &[
                "Enchant creature",
                "When this Aura enters, draw a card.",
                "Enchanted creature loses all abilities and is a green Elk creature with base power and toughness 3/3.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.enchanted_creature_type_becomes = Some("Elk");
                d.enchanted_card_types_become = Some(Types { creature: true, ..Types::default() });
                d.statics.push(Static {
                    scope: Scope::Attached,
                    lose_abilities: true,
                    base_pt: Some((3, 3)),
                    set_colors: Some([false, false, false, false, true]),
                    ..neutral_static()
                });
                on(d, When::Enters, vec![], vec![draw(1)]);
            },
        ),
        "The Battle of Bywater" => s(
            &["Destroy all creatures with power 3 or greater. Then create a Food token for each creature you control."],
            |d, t| {
                spell(d, vec![], vec![Effect::DestroyAllCreaturesPowerAtLeast(3), Effect::CreateTokensPerCreatureYouControl { def: t.food }]);
            },
        ),
        "Dakkon Blackblade" => s(
            &["Dakkon Blackblade's power and toughness are each equal to the number of lands you control."],
            |d, _| d.pt_lands = true,
        ),
        "Scion of Oona" => s(
            &["Other Faerie creatures you control get +1/+1.", "Other Faeries you control have shroud."],
            |d, _| {
                lord(d, "Faerie");
                d.statics.push(Static {
                    scope: Scope::OtherYourSubtypePermanents("Faerie"),
                    keywords: Keywords::SHROUD,
                    ..neutral_static()
                });
            },
        ),
        "Sword of Light and Shadow" => s(
            &[
                "Equipped creature gets +2/+2 and has protection from white and from black.",
                "Whenever equipped creature deals combat damage to a player, you gain 3 life and you may return up to one target creature card from your graveyard to your hand.",
                "Equip {2}",
            ],
            |d, _| {
                attached(d, false, 2, 2, Keywords::NONE);
                d.statics.last_mut().expect("just added").protection = [true, false, true, false, false];
                let gain = Effect::GainLife { who: Who::You, n: 3 };
                let ability = up_to(vec![graveyard_cards(true, Controller::You)], vec![gain, Effect::Bounce(0)]);
                d.triggers.push(Trigger { when: When::EquippedDealsCombatDamageToPlayer, ability });
                equip(d, "{2}");
            },
        ),
        "Reckless Endeavor" => s(
            &["Roll two d12 and choose one result. Reckless Endeavor deals damage equal to that result to each creature. Then create a number of Treasure tokens equal to the other result."],
            |d, t| spell(d, vec![], vec![Effect::RollTwoDiceDamageEachCreatureAndTokens { sides: 12, def: t.treasure }]),
        ),
        "Garruk, Primal Hunter" => s(
            &[
                "+1: Create a 3/3 green Beast creature token.",
                "−3: Draw cards equal to the greatest power among creatures you control.",
                "−6: Create a 6/6 green Wurm creature token for each land you control.",
            ],
            |d, t| {
                loyalty(d, 1, Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: t.beast_3, n: 1 }]));
                loyalty(d, -3, Ability::new(vec![], vec![Effect::DrawGreatestPowerYouControl]));
                loyalty(d, -6, Ability::new(vec![], vec![Effect::CreateTokensPerLand { def: t.wurm_6 }]));
            },
        ),
        // Core theme d3, batch 43 (d2's idea-deck cards, on batch 42's pieces)
        "Zur the Enchanter" => s(
            &["Whenever Zur attacks, you may search your library for an enchantment card with mana value 3 or less, put it onto the battlefield, then shuffle."],
            |d, _| {
                let find = search(SearchFor::EnchantmentMvAtMost(3), SearchTo::Battlefield { tapped: false });
                may(d, When::Attacks, vec![], vec![find]);
            },
        ),
        "Nim Deathmantle" => s(
            &[
                "Equipped creature gets +2/+2, has intimidate, and is a black Zombie.",
                "Whenever a nontoken creature is put into your graveyard from the battlefield, you may pay {4}. If you do, return that card to the battlefield and attach this Equipment to it.",
                "Equip {4}",
            ],
            |d, _| {
                attached(d, false, 2, 2, Keywords::INTIMIDATE);
                d.attached_colors_become = Some([false, false, true, false, false]);
                d.enchanted_creature_type_becomes = Some("Zombie");
                // 1v1: "put into your graveyard" is a nontoken creature you control dying.
                let that = Filter { triggering: true, ..graveyard_cards(true, Controller::You) };
                let pay = Effect::MayPay(ManaCost::parse("{4}").expect("a mana cost"));
                on(d, When::AnotherNontokenCreatureYouControlDies, vec![that], vec![pay, Effect::ReanimateAttachSource(0)]);
                equip(d, "{4}");
            },
        ),
        // Core theme d3, batch 43 (Vaevictis Asmadi's Dragons)
        "Scourge of Valkas" => s(
            &[
                "Whenever this creature or another Dragon you control enters, it deals X damage to any target, where X is the number of Dragons you control.",
                "{R}: This creature gets +1/+0 until end of turn.",
            ],
            |d, _| {
                let me = Effect::DamagePerYouControlSubtype { subtype: "Dragon", slot: 0 };
                on(d, When::Enters, vec![Filter::ANY], vec![me]);
                let it = Filter { triggering: true, ..CREATURE };
                let burn = Effect::SlotDealsDamagePerSubtypeYouControl { from: 0, to: 1, sub: "Dragon" };
                on(d, When::AnotherYouControlEntersWithAnySubtype(&["Dragon"]), vec![it, Filter::ANY], vec![burn]);
                activated(d, "{R}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
            },
        ),
        "Atarka, World Render" => s(&["Whenever a Dragon you control attacks, it gains double strike until end of turn."], |d, _| {
            let it = Filter { triggering: true, ..CREATURE };
            on(d, When::SubtypeYouControlAttacks("Dragon"), vec![it], vec![Effect::Grant { slot: 0, keywords: Keywords::DOUBLE_STRIKE }]);
        }),
        // ---- d3 batch 45: Najeela, Raggadragga ----
        "Veil of Summer" => s(
            &["Draw a card if an opponent has cast a blue or black spell this turn. Spells you control can't be countered this turn. You and permanents you control gain hexproof from blue and from black until end of turn."],
            |d, _| {
                let ub = [false, true, true, false, false];
                let effects = vec![
                    Effect::DrawIfOpponentCastColorThisTurn { colors: ub, n: 1 },
                    Effect::YourSpellsUncounterableEot,
                    Effect::YouAndYourPermanentsHexproofFromColorsEot(ub),
                ];
                spell(d, vec![], effects);
            },
        ),
        "Allosaurus Shepherd" => s(
            &[
                "This spell can't be countered.",
                "Green spells you control can't be countered.",
                "{4}{G}{G}: Until end of turn, each Elf creature you control has base power and toughness 5/5 and becomes a Dinosaur in addition to its other creature types.",
            ],
            |d, _| {
                d.uncounterable = true;
                d.your_color_spells_uncounterable = Some(4);
                let dino = Effect::YourSubtypeBecomeBaseEot { sub: "Elf", power: 5, toughness: 5, subtypes: &["Dinosaur"] };
                activated(d, "{4}{G}{G}", false, vec![], vec![dino]);
            },
        ),
        "Finale of Devastation" => s(
            &["Search your library and/or graveyard for a creature card with mana value X or less and put it onto the battlefield. If you search your library this way, shuffle. If X is 10 or more, creatures you control get +X/+X and gain haste until end of turn."],
            |d, _| {
                let mut a = Ability::new(
                    vec![],
                    vec![
                        Effect::CreatureFromLibraryOrGraveyardMvAtMostX,
                        Effect::StopUnlessCondition,
                        Effect::PumpAllX { who: Who::You },
                        Effect::GrantAll { who: Who::You, keywords: Keywords::HASTE },
                    ],
                );
                a.condition = Some(Condition::XAtLeast(10));
                d.spell = Some(a);
            },
        ),
        "Song of Totentanz" => s(
            &["Create X 1/1 black Rat creature tokens with \"This token can't block.\" Creatures you control gain haste until end of turn."],
            |d, t| {
                let haste = Effect::GrantAll { who: Who::You, keywords: Keywords::HASTE };
                spell(d, vec![], vec![Effect::CreateTokensX { def: t.rat_cant_block }, haste]);
            },
        ),
        // ---- d3 batch 46: d2's handbacks ----
        "Archon of Cruelty" => s(
            &["Whenever this creature enters or attacks, target opponent sacrifices a creature or planeswalker of their choice, discards a card, and loses 3 life. You draw a card and gain 3 life."],
            |d, _| {
                for when in [When::Enters, When::Attacks] {
                    let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                    let effects = vec![
                        Effect::TargetPlayerSacrificesCreatureOrPlaneswalker(0),
                        Effect::Discard { who: Who::TargetPlayer(0), n: 1 },
                        Effect::LoseLife { who: Who::TargetPlayer(0), n: 3 },
                        Effect::Draw { who: Who::You, n: 1 },
                        Effect::GainLife { who: Who::You, n: 3 },
                    ];
                    on(d, when, vec![opp], effects);
                }
            },
        ),
        "Papalymo Totolymo" => s(
            &[
                "Whenever you cast a noncreature spell, Papalymo Totolymo deals 1 damage to each opponent and you gain 1 life.",
                "{4}, {T}, Sacrifice Papalymo Totolymo: Each opponent who lost life this turn sacrifices a creature with the greatest power among creatures they control.",
            ],
            |d, _| {
                let ping = Effect::Damage { amount: 1, kicked: None, to: Recipient::EachOpponent };
                on(d, When::YouCastNoncreature, vec![], vec![ping, Effect::GainLife { who: Who::You, n: 1 }]);
                let n = activated(d, "{4}", true, vec![], vec![Effect::OpponentsWhoLostLifeSacrificeGreatestPower]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // ---- d3 batch 47: Lonis ----
        "Urza, Lord High Artificer" => s(
            &[
                "When Urza enters, create a 0/0 colorless Construct artifact creature token with \"This token gets +1/+1 for each artifact you control.\"",
                "Tap an untapped artifact you control: Add {U}.",
                "{5}: Shuffle your library, then exile the top card. Until end of turn, you may play that card without paying its mana cost.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.saga_construct, n: 1 }]);
                let artifact = Filter { players: false, creatures: false, planeswalkers: false, artifacts: true, ..Filter::ANY };
                let n = activated(d, "", false, vec![], vec![Effect::AddMana { color: Color::Blue, n: 1 }]);
                d.activated[n].tap_named_permanent = Some(artifact.controlled_by(Controller::You));
                activated(d, "{5}", false, vec![], vec![Effect::ShuffleExileTopPlayFreeThisTurn]);
            },
        ),
        // ---- d3 batch 48: Toski ----
        "Autumn's Veil" => s(
            &["Spells you control can't be countered by blue or black spells this turn, and creatures you control can't be the targets of blue or black spells this turn."],
            |d, _| {
                let ub = [false, true, true, false, false];
                spell(d, vec![], vec![Effect::YourSpellsUncounterableByColorsEot(ub), Effect::YourCreaturesUntargetableByColorSpellsEot(ub)]);
            },
        ),
        "Regrowth" => s(&["Return target card from your graveyard to your hand."], |d, _| {
            spell(d, vec![graveyard_cards(false, Controller::You)], vec![Effect::Bounce(0)])
        }),
        "Bala Ged Recovery // Bala Ged Sanctuary" => s(
            &["Return target card from your graveyard to your hand.", "Back: This land enters tapped.", "Back: {T}: Add {G}."],
            |d, _| {
                spell(d, vec![graveyard_cards(false, Controller::You)], vec![Effect::Bounce(0)]);
                d.modal_back = true;
                let b = d.back.as_mut().expect("Bala Ged Sanctuary");
                b.enters_tapped = true;
                b.mana = Some(ManaSource::of(&[Color::Green]));
            },
        ),
        // ---- d3 batch 49: Vaevictis ----
        "Broodcaller Scourge" => s(
            &["Whenever one or more Dragons you control deal combat damage to a player, you may put a permanent card with mana value less than or equal to that damage from your hand onto the battlefield."],
            |d, _| {
                // "That damage" is the trigger's amount (d2: the Dragons' combat damage to players).
                on(d, When::YourSubtypeDealCombatDamageToPlayer("Dragon"), vec![], vec![Effect::MayPutPermanentFromHandMvAtMostAmount]);
            },
        ),
        "Hearthhull, the Worldseed" => s(
            &[
                "Station",
                "2+ | {1}, {T}, Sacrifice a land: Draw two cards. You may play an additional land this turn.",
                "8+ | Flying, vigilance, haste",
                "Whenever you sacrifice a land, each opponent loses 2 life.",
            ],
            |d, _| {
                // Station: the player names the other creature to tap (`ActivateWith`); its power in
                // charge counters (the source's kind counters).
                let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
                d.activated[n].sorcery = true;
                d.activated[n].amount_from_victim_power = true;
                let n = activated(d, "{1}", true, vec![], vec![draw(2), Effect::ExtraLandThisTurn]);
                d.activated[n].sacrifice_land = true;
                d.activated[n].min_kind_counters = 2;
                // 8+: an artifact creature (`Game::types_of`); the keywords are printed, and only
                // matter while it's a creature.
                d.station_creature_at = 8;
                d.keywords = d.keywords.with(Keywords::FLYING).with(Keywords::VIGILANCE).with(Keywords::HASTE);
                on(d, When::YouSacrificeLand, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 2 }]);
            },
        ),
        "Chain of Vapor" => s(
            &["Return target nonland permanent to its owner's hand. Then that permanent's controller may sacrifice a land of their choice. If the player does, they may copy this spell and may choose a new target for that copy."],
            |d, _| {
                spell(d, vec![NONLAND_PERMANENT], vec![Effect::BounceThenMaySacrificeLandToCopy(0)]);
            },
        ),
        "Whirlwind Denial" => s(
            &["For each spell and ability your opponents control, counter it unless its controller pays {4}."],
            |d, _| {
                spell(d, vec![], vec![Effect::CounterOpponentItemsUnlessPay { generic: 4, at: 0, len: 0 }]);
            },
        ),
        "Saw in Half" => s(
            &["Destroy target creature. If that creature dies this way, its controller creates two tokens that are copies of that creature, except their power is half that creature's power and their toughness is half that creature's toughness. Round up each time."],
            |d, _| {
                spell(d, vec![CREATURE], vec![Effect::DestroyThenTwoHalfCopies(0)]);
            },
        ),
        "Captivating Vampire" => s(
            &[
                "Other Vampire creatures you control get +1/+1.",
                "Tap five untapped Vampires you control: Gain control of target creature. It becomes a Vampire in addition to its other types.",
            ],
            |d, _| {
                lord(d, "Vampire");
                let n = activated(d, "", false, vec![CREATURE], vec![Effect::GainControlBecomesSubtypes(0, &["Vampire"])]);
                // The player names each Vampire (`ActivateWith`, then `Decision::TapNamedForCost`).
                d.activated[n].tap_named_permanent = Some(Filter {
                    subtype: Some("Vampire"),
                    ..YOUR_CREATURE
                });
                d.activated[n].tap_named_count = 5;
            },
        ),
        "Open the Armory" => s(
            &["Search your library for an Aura or Equipment card, reveal it, put it into your hand, then shuffle."],
            |d, _| spell(d, vec![], vec![search(SearchFor::AuraOrEquipment, SearchTo::Hand)]),
        ),
        "Burning Inquiry" => s(&["Each player draws three cards, then discards three cards at random."], |d, _| {
            spell(
                d,
                vec![],
                vec![
                    Effect::Draw { who: Who::ActivePlayer, n: 3 },
                    Effect::Draw { who: Who::NonActivePlayers, n: 3 },
                    Effect::DiscardAtRandom { who: Who::ActivePlayer, n: 3 },
                    Effect::DiscardAtRandom { who: Who::NonActivePlayers, n: 3 },
                ],
            );
        }),
        "Rakdos Charm" => s(
            &[
                "Choose one —",
                "• Exile target player's graveyard.",
                "• Destroy target artifact.",
                "• Each creature deals 1 damage to its controller.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![Filter::PLAYER], vec![Effect::ExileGraveyard { who: Who::TargetPlayer(0) }]),
                        Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0)]),
                        Ability::new(vec![], vec![Effect::EachCreatureDealsDamageToItsController(1)]),
                    ],
                );
            },
        ),
        "Exhume" => s(
            &["Each player puts a creature card from their graveyard onto the battlefield."],
            |d, _| spell(d, vec![], vec![Effect::EachPlayerReturnsCreatureCard]),
        ),
        "Living Death" => s(
            &["Each player exiles all creature cards from their graveyard, then sacrifices all creatures they control, then puts all cards they exiled this way onto the battlefield."],
            |d, _| spell(d, vec![], vec![Effect::LivingDeath]),
        ),
        "Ethereal Armor" => s(
            &["Enchant creature", "Enchanted creature gets +1/+1 for each enchantment you control and has first strike."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 1, 1, Keywords::FIRST_STRIKE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::PerEnchantmentYouControl);
            },
        ),
        "All That Glitters" => s(
            &["Enchant creature", "Enchanted creature gets +1/+1 for each artifact and/or enchantment you control."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 1, 1, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::PerArtifactOrEnchantmentYouControl);
            },
        ),
        "Auramancer's Guise" => s(
            &["Enchant creature", "Enchanted creature gets +2/+2 for each Aura attached to it and has vigilance."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 2, 2, Keywords::VIGILANCE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::PerAuraAttachedToIt);
            },
        ),
        "Sage's Reverie" => s(
            &[
                "Enchant creature",
                "When this Aura enters, draw a card for each Aura you control that's attached to a creature.",
                "Enchanted creature gets +1/+1 for each Aura you control that's attached to a creature.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 1, 1, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::PerYourAuraAttachedToCreature);
                on(d, When::Enters, vec![], vec![Effect::DrawPerYourAuraAttachedToCreature]);
            },
        ),
        "Hoarding Broodlord" => s(
            &[
                "Convoke",
                "When this creature enters, search your library for a card, exile it face down, then shuffle. For as long as that card remains exiled, you may play it.",
                "Spells you cast from exile have convoke.",
            ],
            |d, _| {
                d.mana_ext.convoke = true;
                d.mana_ext.exile_spells_convoke = true;
                on(d, When::Enters, vec![], vec![search(SearchFor::Any, SearchTo::ExileFaceDownPlayable)]);
            },
        ),
        "Unquestioned Authority" => s(
            &["Enchant creature", "When this Aura enters, draw a card.", "Enchanted creature has protection from creatures."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.attached_type_protection = 1 << 1;
                on(d, When::Enters, vec![], vec![draw(1)]);
            },
        ),
        "Daybreak Coronet" => s(
            &[
                "Enchant creature with another Aura attached to it",
                "Enchanted creature gets +3/+3 and has first strike, vigilance, and lifelink.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![Filter { with_another_aura: true, ..CREATURE }], vec![]));
                let k = Keywords::FIRST_STRIKE.with(Keywords::VIGILANCE).with(Keywords::LIFELINK);
                attached(d, false, 3, 3, k);
            },
        ),
        "Super State" => s(
            &[
                "Enchant creature you control",
                "Enchanted creature has base power and toughness 9/9 and has flying, first strike, trample, and haste.",
                "Whenever enchanted creature deals combat damage to an opponent, it deals that much damage to each other opponent.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![YOUR_CREATURE], vec![]));
                let k = Keywords::FLYING.with(Keywords::FIRST_STRIKE).with(Keywords::TRAMPLE).with(Keywords::HASTE);
                d.statics.push(Static { scope: Scope::Attached, base_pt: Some((9, 9)), keywords: k, ..neutral_static() });
                // "Each other opponent": a two-player game has none, so it triggers only with more
                // than two players (game/mp_pb.rs).
                let rest = Effect::MpPb(MpPbEffect::ExtraDamagesEachOtherOpponent);
                on(d, When::MpPbEnchantedHitsOpponent, vec![], vec![rest]);
            },
        ),
        "Vile Mutilator" => s(
            &[
                "As an additional cost to cast this spell, sacrifice a creature or enchantment.",
                "When this creature enters, each opponent sacrifices a nontoken enchantment of their choice, then sacrifices a nontoken creature of their choice.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeCreatureOrEnchantment);
                let effects = vec![
                    Effect::SacrificeNontokenEnchantment(Who::EachOpponent),
                    Effect::SacrificeNontokenCreature(Who::EachOpponent),
                ];
                on(d, When::Enters, vec![], effects);
            },
        ),
        "Single Combat" => s(
            &["Each player chooses a creature or planeswalker they control, then sacrifices the rest. Players can't cast creature or planeswalker spells until the end of your next turn."],
            |d, _| {
                let effects = vec![
                    Effect::EachKeepsCreatureOrPlaneswalkerSacrificesRest,
                    Effect::NoCreatureOrPlaneswalkerSpellsThroughYourNextTurn,
                ];
                spell(d, vec![], effects);
            },
        ),
        "Consuming Tide" => s(
            &["Each player chooses a nonland permanent they control. Return all nonland permanents not chosen this way to their owners' hands. Then you draw a card for each opponent who has more cards in their hand than you."],
            |d, _| spell(d, vec![], vec![Effect::EachKeepsNonlandBouncesRest, Effect::DrawPerOpponentWithMoreCardsInHand]),
        ),
        "Gifts Ungiven" => s(
            &["Search your library for up to four cards with different names and reveal them. Target opponent chooses two of those cards. Put the chosen cards into your graveyard and the rest into your hand. Then shuffle."],
            |d, _| {
                // 1v1: "target opponent" is the opponent.
                let e = Effect::SearchDifferentNamesOpponentSplits { max: 4, exactly: false, picks: 2, picked_to_hand: false };
                spell(d, vec![], vec![e]);
            },
        ),
        "Burning-Rune Demon" => s(
            &["When this creature enters, you may search your library for exactly two cards not named Burning-Rune Demon that have different names. If you do, reveal those cards. An opponent chooses one of them. Put the chosen card into your hand and the other into your graveyard, then shuffle."],
            |d, _| {
                let e = Effect::SearchDifferentNamesOpponentSplits { max: 2, exactly: true, picks: 1, picked_to_hand: true };
                on(d, When::Enters, vec![], vec![e]);
            },
        ),
        "Heliod, the Radiant Dawn // Heliod, the Warped Eclipse" => s(
            &[
                "When Heliod enters, return target enchantment card that isn't a God from your graveyard to your hand.",
                "{3}{U/P}: Transform Heliod. Activate only as a sorcery.",
                "Back: You may cast spells as though they had flash.",
                "Back: Spells you cast cost {1} less to cast for each card your opponents have drawn this turn.",
            ],
            |d, _| {
                let card = Filter {
                    enchantment_cards: true,
                    not_subtype: Some("God"),
                    ..graveyard_cards(false, Controller::You)
                };
                on(d, When::Enters, vec![card], vec![Effect::Bounce(0)]);
                let n = activated(d, "{3}{U}", false, vec![], vec![Effect::TransformSelf]);
                d.activated[n].phyrexian = [0, 1, 0, 0, 0];
                d.activated[n].sorcery = true;
                let b = d.back.as_mut().expect("Heliod, the Warped Eclipse");
                b.grants_flash = true;
                b.mana_ext.discount_per_card_opponents_drew = true;
            },
        ),
        "The Scarab God" => s(
            &[
                "At the beginning of your upkeep, each opponent loses X life and you scry X, where X is the number of Zombies you control.",
                "{2}{U}{B}: Exile target creature card from a graveyard. Create a token that's a copy of it, except it's a 4/4 black Zombie.",
                "When The Scarab God dies, return it to its owner's hand at the beginning of the next end step.",
            ],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::OpponentsLoseAndScryPerYourSubtype("Zombie")]);
                activated(d, "{2}{U}{B}", false, vec![graveyard_cards(true, Controller::Any)], vec![Effect::ExileSlotTokenCopyBlackZombie4(0)]);
                on(d, When::Dies, vec![], vec![Effect::ReturnSelfFromGraveyardToHandAtNextEnd]);
            },
        ),
        "Emiel the Blessed" => s(
            &[
                "{3}: Exile another target creature you control, then return it to the battlefield under its owner's control.",
                "Whenever another creature you control enters, you may pay {G/W}. If you do, put a +1/+1 counter on it. If it's a Unicorn, put two +1/+1 counters on it instead.",
            ],
            |d, _| {
                let other = Filter { other: true, ..YOUR_CREATURE };
                activated(d, "{3}", false, vec![other], vec![Effect::BlinkSlotToOwner(0)]);
                let that = Filter { triggering: true, ..CREATURE };
                let pay = Effect::MayPay(ManaCost::parse("{G/W}").expect("cost"));
                let counters = Effect::CountersSlotMoreIfSubtype { slot: 0, n: 1, subtype: "Unicorn", subtype_n: 2 };
                on(d, When::AnotherCreatureYouControlEnters, vec![that], vec![pay, counters]);
            },
        ),
        "Feldon of the Third Path" => s(
            &["{2}{R}, {T}: Create a token that's a copy of target creature card in your graveyard, except it's an artifact in addition to its other types. It gains haste. Sacrifice it at the beginning of the next end step."],
            |d, _| {
                let effects = vec![
                    Effect::TokenCopyOfGraveyardCardArtifact(0),
                    Effect::GrantCreated(Keywords::HASTE),
                    Effect::SacrificeCreatedAtEnd,
                ];
                activated(d, "{2}{R}", true, vec![graveyard_cards(true, Controller::You)], effects);
            },
        ),
        "Ondu Spiritdancer" => s(
            &["Whenever an enchantment you control enters, you may create a token that's a copy of it. Do this only once each turn."],
            |d, _| {
                let that = Filter { triggering: true, ..PERMANENT };
                may(d, When::EnchantmentYouControlEnters, vec![that], vec![Effect::TokenCopyOfSlotOnceEachTurn(0)]);
            },
        ),
        "City on Fire" => s(
            &["Convoke", "If a source you control would deal damage to a permanent or player, it deals triple that damage instead."],
            |d, _| {
                d.mana_ext.convoke = true;
                d.triples_your_damage = true;
            },
        ),
        "Fracturing Gust" => s(
            &["Destroy all artifacts and enchantments. You gain 2 life for each permanent destroyed this way."],
            |d, _| spell(d, vec![], vec![Effect::DestroyAllArtifactsAndEnchantmentsGainPer(2)]),
        ),
        "Iroas, God of Victory" => s(
            &[
                "As long as your devotion to red and white is less than seven, Iroas isn't a creature.",
                "Creatures you control have menace.",
                "Prevent all damage that would be dealt to attacking creatures you control.",
            ],
            |d, _| {
                d.creature_unless_devotion = Some(([true, false, false, true, false], 7));
                d.statics.push(Static { scope: Scope::YourCreatures, keywords: Keywords::MENACE, ..neutral_static() });
                d.prevents_damage_to_your_attackers = true;
            },
        ),
        "Citadel Siege" => s(
            &[
                "As this enchantment enters, choose Khans or Dragons.",
                "• Khans — At the beginning of combat on your turn, put two +1/+1 counters on target creature you control.",
                "• Dragons — At the beginning of combat on each opponent's turn, tap target creature that player controls.",
            ],
            |d, _| {
                d.enter_modes = true;
                conditional(d, When::BeginCombatYourTurn, Condition::ChosenMode(0), vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 2 }]);
                let theirs_turn = Condition::Both(Box::new(Condition::ChosenMode(1)), Box::new(Condition::NotYourTurn));
                // "That player": more than two players, the active player's creatures only.
                let theirs = Filter { mppb_active_player: true, ..Filter::CREATURE.controlled_by(Controller::Opponent) };
                conditional(d, When::BeginCombatEachTurn, theirs_turn, vec![theirs], vec![Effect::Tap(0)]);
            },
        ),
        "Death Cloud" => s(
            &["Each player loses X life, discards X cards, sacrifices X creatures of their choice, then sacrifices X lands of their choice."],
            |d, _| spell(d, vec![], vec![Effect::DeathCloud]),
        ),
        "Liliana of the Dark Realms" => s(
            &[
                "+1: Search your library for a Swamp card, reveal it, put it into your hand, then shuffle.",
                "−3: Target creature gets +X/+X or -X/-X until end of turn, where X is the number of Swamps you control.",
                "−6: You get an emblem with \"Swamps you control have '{T}: Add {B}{B}{B}{B}.'\"",
            ],
            |d, _| {
                loyalty(d, 1, Ability::new(vec![], vec![search(SearchFor::Subtype("Swamp"), SearchTo::Hand)]));
                // +X/+X or -X/-X is chosen on resolution (Decision::PumpOrShrink).
                loyalty(d, -3, Ability::new(vec![CREATURE], vec![Effect::PumpOrShrinkPerYourSubtype { slot: 0, sub: "Swamp" }]));
                loyalty(d, -6, Ability::new(vec![], vec![Effect::Emblem(EmblemKind::SwampsAddFourBlack)]));
            },
        ),
        "Sudden Spoiling" => s(
            &[
                "Split second",
                "Until end of turn, creatures target player controls lose all abilities and have base power and toughness 0/2.",
            ],
            |d, _| {
                d.split_second = true;
                spell(d, vec![Filter::PLAYER], vec![Effect::PlayersCreaturesLoseAbilitiesBaseEot { slot: 0, power: 0, toughness: 2 }]);
            },
        ),
        "Lathliss, Dragon Queen" => s(
            &[
                "Whenever another nontoken Dragon you control enters, create a 5/5 red Dragon creature token with flying.",
                "{1}{R}: Dragons you control get +1/+0 until end of turn.",
            ],
            |d, t| {
                // Any nontoken Dragon permanent, creature or not.
                let when = When::AnotherNontokenPermanentYouControlEntersWithSubtype("Dragon");
                on(d, when, vec![], vec![Effect::CreateToken { who: Who::You, def: t.red_dragon_5, n: 1 }]);
                activated(d, "{1}{R}", false, vec![], vec![Effect::PumpYourSubtypeEot { sub: "Dragon", power: 1, toughness: 0 }]);
            },
        ),
        "Scourge of the Throne" => s(
            &[
                "Dethrone",
                "Whenever this creature attacks for the first time each turn, if it's attacking the player with the most life or tied for most life, untap all attacking creatures. After this phase, there is an additional combat phase.",
            ],
            |d, _| {
                // Dethrone (CR 702.105): "Whenever this creature attacks the player with the most life or
                // tied for most life, put a +1/+1 counter on it."
                on(d, When::Attacks, vec![], vec![Effect::StopUnlessOpponentHasMostLife, Effect::CountersSelf { n: 1 }]);
                let extra = vec![
                    Effect::StopUnlessOpponentHasMostLife,
                    Effect::UntapAttackersAndGrant(Keywords::NONE),
                    Effect::AdditionalCombatAfterThisPhase,
                ];
                on(d, When::AttacksFirstTimeEachTurn, vec![], extra);
            },
        ),
        // Night round 2: Chulane, Kynaios and Tiro, Muldrotha.
        "Time Warp" => s(&["Target player takes an extra turn after this one."], |d, _| {
            spell(d, vec![Filter::PLAYER], vec![Effect::ExtraTurnFor(0)]);
        }),
        "Blossoming Defense" => s(
            &["Target creature you control gets +2/+2 and gains hexproof until end of turn."],
            |d, _| {
                let fx = vec![
                    Effect::Pump { slot: 0, power: 2, toughness: 2 },
                    Effect::Grant { slot: 0, keywords: Keywords::HEXPROOF },
                ];
                spell(d, vec![YOUR_CREATURE], fx);
            },
        ),
        "Wargate" => s(
            &["Search your library for a permanent card with mana value X or less, put it onto the battlefield, then shuffle."],
            |d, _| {
                let to = SearchTo::Battlefield { tapped: false };
                spell(d, vec![], vec![search(SearchFor::PermanentMvAtMostX, to)]);
            },
        ),
        "Woodland Bellower" => s(
            &["When this creature enters, you may search your library for a nonlegendary green creature card with mana value 3 or less, put it onto the battlefield, then shuffle."],
            |d, _| {
                // "You may": the search can find nothing.
                let to = SearchTo::Battlefield { tapped: false };
                let what = SearchFor::NonlegendaryColoredCreatureMvAtMost(Color::Green as u8, 3);
                on(d, When::Enters, vec![], vec![search(what, to)]);
            },
        ),
        "Planar Bridge" => s(
            &["{8}, {T}: Search your library for a permanent card, put it onto the battlefield, then shuffle."],
            |d, _| {
                let to = SearchTo::Battlefield { tapped: false };
                activated(d, "{8}", true, vec![], vec![search(SearchFor::Permanent, to)]);
            },
        ),
        "Asceticism" => s(
            &["Creatures you control have hexproof.", "{1}{G}: Regenerate target creature."],
            |d, _| {
                static_on(d, Scope::YourCreatures, false, Keywords::HEXPROOF);
                activated(d, "{1}{G}", false, vec![CREATURE], vec![Effect::Regenerate(0)]);
            },
        ),
        "Moon-Vigil Adherents" => s(
            &["This creature gets +1/+1 for each creature you control and each creature card in your graveyard."],
            |d, _| {
                d.pt_per_graveyard_creature = true;
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = 1;
                st.toughness = 1;
                st.scale = Some(Scale::PerCreatureYouControl);
            },
        ),
        "Terastodon" => s(
            &["When this creature enters, you may destroy up to three target noncreature permanents. For each permanent put into a graveyard this way, its controller creates a 3/3 green Elephant creature token."],
            |d, t| {
                let f = Filter { noncreature: true, ..PERMANENT };
                let fx = (0..3).map(|slot| Effect::DestroyControllerCreatesToken { slot, def: t.elephant_3 }).collect();
                // "You may ... up to three": zero targets is the decline.
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![f, f, f], fx) });
            },
        ),
        "Intruder Alarm" => s(
            &["Creatures don't untap during their controllers' untap steps.", "Whenever a creature enters, untap all creatures."],
            |d, _| {
                d.creatures_dont_untap = true;
                // "A creature" (either player's; Intruder Alarm isn't one, so "another" leaves none out).
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::UntapAllCreatures]);
                on(d, When::CreatureOpponentControlsEnters, vec![], vec![Effect::UntapAllCreatures]);
            },
        ),
        "Blatant Thievery" => s(
            &["For each opponent, gain control of target permanent that player controls."],
            |d, _| {
                // One per opponent who has one (lane PD's per-player slots). Control for as long as it
                // stays (no subtypes added).
                let f = Filter { controller: Controller::Opponent, ..PERMANENT };
                spell(d, per_player(f, bolt_core::LpPdSlot::Each), per_slot(f, |k| Effect::GainControlBecomesSubtypes(k, &[])));
                d.spell.as_mut().expect("just added").min_targets = Some(1);
            },
        ),
        "Treachery" => s(
            &["Enchant creature", "When this Aura enters, untap up to five lands.", "You control enchanted creature."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.controls_enchanted = true;
                on(d, When::Enters, vec![], vec![Effect::UntapLandsUpToChosen(5)]);
            },
        ),
        "Brought Back" => s(
            &["Choose up to two target permanent cards in your graveyard that were put there from the battlefield this turn. Return them to the battlefield tapped."],
            |d, _| {
                let f = Filter { permanent_cards: true, from_battlefield_this_turn: true, ..graveyard_cards(false, Controller::You) };
                d.spell = Some(up_to(vec![f, f], vec![Effect::ReanimateTapped(0), Effect::ReanimateTapped(1)]));
            },
        ),
        "Eclipsed Elf" => s(
            &["When this creature enters, look at the top four cards of your library. You may reveal an Elf, Swamp, or Forest card from among them and put it into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 4,
                    pick: Pick::SubtypesAny(&["Elf", "Swamp", "Forest"]),
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomRandom,
                };
                on(d, When::Enters, vec![], vec![look]);
            },
        ),
        "Stalactite Dagger" => s(
            &[
                "When this Equipment enters, create a 1/1 colorless Shapeshifter creature token with changeling.",
                "Equipped creature gets +1/+1 and is all creature types.",
                "Equip {2}",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.shapeshifter_changeling_1, n: 1 }]);
                attached(d, false, 1, 1, Keywords::NONE);
                d.attached_all_creature_types = true;
                equip(d, "{2}");
            },
        ),
        "Tam, Mindful First-Year" => s(
            &["Each other creature you control has hexproof from each of its colors.", "{T}: Target creature you control becomes all colors until end of turn."],
            |d, _| {
                d.others_hexproof_from_own_colors = true;
                activated(d, "", true, vec![YOUR_CREATURE], vec![Effect::BecomeAllColorsEot(0)]);
            },
        ),
        "Enter the Infinite" => s(
            &["Draw cards equal to the number of cards in your library, then put a card from your hand on top of your library. You have no maximum hand size until your next turn."],
            |d, _| spell(d, vec![], vec![Effect::EnterTheInfinite]),
        ),
        "Bloodline Bidding" => s(
            &["Convoke", "Choose a creature type. Return all creature cards of the chosen type from your graveyard to the battlefield."],
            |d, _| {
                d.mana_ext.convoke = true;
                spell(d, vec![], vec![Effect::ReanimateAllOfChosenType]);
            },
        ),
        "Spry and Mighty" => s(
            &["Choose exactly two creatures you control. You draw X cards and the chosen creatures get +X/+X and gain trample until end of turn, where X is the difference between the chosen creatures' powers."],
            |d, _| spell(d, vec![], vec![Effect::SpryAndMighty]),
        ),
        "Trystan's Command" => s(
            &[
                "Choose two —",
                "• Create a token that's a copy of target Elf you control.",
                "• Return one or two target permanent cards from your graveyard to your hand.",
                "• Destroy target creature or enchantment.",
                "• Creatures target player controls get +3/+3 until end of turn. Untap them.",
            ],
            |d, _| {
                // The two modes chosen, as one mode for each pair (CR 700.2). The "one or two" cards
                // come last, so the second one is optional. "Target Elf": any Elf permanent.
                let elf = Filter { subtypes_any: &["Elf"], controller: Controller::You, ..PERMANENT };
                let card = Filter { permanent_cards: true, ..graveyard_cards(false, Controller::You) };
                let ench = Filter { enchantments: true, ..Filter::CREATURE };
                let part = |m: usize, at: u8| -> (Vec<Filter>, Vec<Effect>) {
                    match m {
                        0 => (vec![elf], vec![Effect::TokenCopyOfSlot { slot: at, subtype: Some("Elf"), nonlegendary: false }]),
                        1 => (vec![card, card], vec![Effect::Bounce(at), Effect::Bounce(at + 1)]),
                        2 => (vec![ench], vec![Effect::Destroy(at)]),
                        _ => (vec![Filter::PLAYER], vec![Effect::PumpUntapPlayersCreatures { slot: at, n: 3 }]),
                    }
                };
                let mut pairs = Vec::new();
                for (a, b) in [(0, 1), (0, 2), (0, 3), (2, 1), (3, 1), (2, 3)] {
                    let (mut targets, mut effects) = part(a, 0);
                    let (t2, e2) = part(b, targets.len() as u8);
                    targets.extend(t2);
                    effects.extend(e2);
                    let n = targets.len();
                    let mut ability = Ability::new(targets, effects);
                    if b == 1 {
                        ability.min_targets = Some(n - 1);
                    }
                    pairs.push(ability);
                }
                modes(d, pairs);
            },
        ),
        "Semester's End" => s(
            &["Exile any number of target creatures and/or planeswalkers you control. At the beginning of the next end step, return each of them to the battlefield under its owner's control. Each of them enters with an additional +1/+1 counter on it if it's a creature and an additional loyalty counter on it if it's a planeswalker."],
            |d, _| {
                // "Any number": up to eight targets (see docs/engine/QUESTIONS.md).
                let yours = Filter { controller: Controller::You, ..CREATURE_OR_PLANESWALKER };
                d.spell = Some(up_to(vec![yours; 8], (0..8).map(Effect::ExileReturnNextEndStepWithCounter).collect()));
            },
        ),
        "Venser, the Sojourner" => s(
            &[
                "+2: Exile target permanent you own. Return it to the battlefield under your control at the beginning of the next end step.",
                "−1: Creatures can't be blocked this turn.",
                "−8: You get an emblem with \"Whenever you cast a spell, exile target permanent.\"",
            ],
            |d, _| {
                // Trigger 0 belongs to the emblem. "A permanent you own": one you control (a
                // simplification: your permanents an opponent controls aren't offered).
                let n = d.triggers.len();
                on(d, When::Never, vec![PERMANENT], vec![Effect::Exile(0)]);
                let yours = Filter { controller: Controller::You, ..PERMANENT };
                loyalty(d, 2, Ability::new(vec![yours], vec![Effect::Exile(0), Effect::ReturnSlotAtNextEndStep(0)]));
                loyalty(d, -1, Ability::new(vec![], vec![Effect::CreaturesUnblockableThisTurn]));
                let emblem = Effect::Emblem(EmblemKind::Triggered { when: When::YouCast, trigger: n });
                loyalty(d, -8, Ability::new(vec![], vec![emblem]));
            },
        ),
        "Abdel Adrian, Gorion's Ward" => s(
            &[
                "When Abdel Adrian enters, exile any number of other nonland permanents you control until Abdel Adrian leaves the battlefield. Create a 1/1 white Soldier creature token for each permanent exiled this way.",
                "Choose a Background",
            ],
            |d, t| {
                // Choose a Background is a deck-building rule (`commander_deck_problems_for`).
                on(d, When::Enters, vec![], vec![Effect::ExileYoursUntilLeavesTokenEach(t.soldier)]);
            },
        ),
        "Omni-Changeling" => s(
            &[
                "Changeling",
                "Convoke",
                "You may have this creature enter as a copy of any creature on the battlefield, except it has changeling.",
            ],
            |d, _| {
                d.changeling = true;
                d.mana_ext.convoke = true;
                d.enter_as_copy = true;
                d.copy_adds_changeling = true;
            },
        ),
        "Dawn-Blessed Pennant" => s(
            &[
                "As this artifact enters, choose Elemental, Elf, Faerie, Giant, Goblin, Kithkin, Merfolk, or Treefolk.",
                "Whenever a permanent you control of the chosen type enters, you gain 1 life.",
                "{2}, {T}, Sacrifice this artifact: Return target card of the chosen type from your graveyard to your hand.",
            ],
            |d, _| {
                d.choose_creature_type = true;
                d.creature_type_choices = &["Elemental", "Elf", "Faerie", "Giant", "Goblin", "Kithkin", "Merfolk", "Treefolk"];
                on(d, When::PermanentYouControlOfChosenTypeEnters, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
                let card = Filter { of_source_chosen_type: true, ..graveyard_cards(false, Controller::You) };
                let n = activated(d, "{2}", true, vec![card], vec![Effect::Bounce(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        _ => None,
    }
}

/// This lane's scripted playgroup cards (checked against their text in `lib.rs`).
pub const PG_D3_SCRIPTED: &[&str] = &[
    // Sefris of the Hidden Ways
    "Isolated Chapel",
    "Dimir Signet",
    "Orzhov Signet",
    "Raffine's Tower",
    "Counterspell",
    "Entomb",
    "Buried Alive",
    "Darkwater Catacombs",
    "Geier Reach Sanitarium",
    "Razaketh, the Foulblooded",
    "Ashen Rider",
    "Arcane Sanctum",
    "Cavalier of Night",
    "Choked Estuary",
    "Darkslick Shores",
    "Merfolk Looter",
    "Thought Courier",
    "Port Town",
    "Vile Entomber",
    // Najeela, the Blade-Blossom
    "Flooded Strand",
    "Hallowed Fountain",
    "Ziatora's Proving Ground",
    "Ketria Triome",
    "Savai Triome",
    "Selesnya Signet",
    "Boros Charm",
    "Brainstorm",
    "Edric, Spymaster of Trest",
    "Opt",
    "Talisman of Dominance",
    "Talisman of Curiosity",
    "Fleshbag Marauder",
    "Growth Spiral",
    "Preordain",
    "City of Death",
    "Sylvan Caryatid",
    // Sheoldred, the Apocalypse
    "Decanter of Endless Water",
    "Temple Bell",
    "Charcoal Diamond",
    "Fate Unraveler",
    "Underworld Dreams",
    "Font of Mythos",
    "Greed",
    "Infernal Grasp",
    "Liliana's Caress",
    "Master of the Feast",
    "Mikokoro, Center of the Sea",
    "Bloodthirsty Aerialist",
    "Epicure of Blood",
    "Gixian Puppeteer",
    "Ob Nixilis, the Hate-Twisted",
    // Animar, Soul of Elements
    "Consecrated Sphinx",
    "Fierce Guardianship",
    "Steam Vents",
    "Arbor Elf",
    "Peregrine Drake",
    "Cloud of Faeries",
    "Ancient Ziggurat",
    "Beastcaller Savant",
    "Elvish Visionary",
    "Pestermite",
    "Shared Summons",
    "Soul of the Harvest",
    // Atraxa, Praetors' Voice (Gavony Township); Lonis, Cryptozoologist (the rest)
    "Gavony Township",
    "Adrix and Nev, Twincasters",
    "Displace",
    "Ghostly Flicker",
    "Blur",
    "Botanical Sanctum",
    "Vineglimmer Snarl",
    "Simic Cluestone",
    "Shrieking Drake",
    "Kiora's Follower",
    "Thassa, Deep-Dwelling",
    "Displacer Kitten",
    // Core theme d3 (effects and statics), batch 1
    "Altar of Dementia",
    "Creeping Corrosion",
    "Armageddon",
    "Damnable Pact",
    "Merciless Eviction",
    "Dramatic Reversal",
    "Venser's Journal",
    "Nissa, Voice of Zendikar",
    "Academy Rector",
    "Seizan, Perverter of Truth",
    "Mystical Tutor",
    "Enlightened Tutor",
    "Unmarked Grave",
    "Imperial Recruiter",
    "Avacyn, Angel of Hope",
    "Elesh Norn, Grand Cenobite",
    "Atraxa, Praetors' Voice",
    "Karn's Bastion",
    // Core theme d3 (effects and statics), batch 2
    "Wrath of God",
    "Sword of Feast and Famine",
    "Regal Force",
    "Loxodon Hierarch",
    "Blessing of Leeches",
    "Emissary of Despair",
    "Return of the Wildspeaker",
    "Last March of the Ents",
    "Tooth and Nail",
    "Ponder",
    "Dream Stalker",
    "Ancestral Statue",
    "Weird Harvest",
    "Relentless Assault",
    "Cyberdrive Awakener",
    "Oriq Loremage",
    // Core theme d3, batch 3 (target filters, scaled statics)
    "Go for the Throat",
    "Doom Blade",
    "Red Elemental Blast",
    "Pyroblast",
    "Sultai Charm",
    "Disdainful Stroke",
    "Strix Serenade",
    "Siren Stormtamer",
    "Cranial Plating",
    "Ancestral Mask",
    "Knowledge Is Power",
    "Multani, Maro-Sorcerer",
    "Pathbreaker Ibex",
    // Core theme d3, batch 4
    "Mutilate",
    "Defile",
    "Seeds of Innocence",
    "Trophy Mage",
    "Jirina, Dauntless General",
    "Privileged Position",
    "Sterling Grove",
    "Farewell",
    "Gravitational Shift",
    "Shield of the Oversoul",
    "Sword of the Paruns",
    "Inexorable Tide",
    "Volt Charge",
    // Core theme d3, batch 5
    "Cataclysmic Gearhulk",
    "Teferi's Puzzle Box",
    "Deadly Brew",
    "Wave of Vitriol",
    "Signal the Clans",
    "Moonsilver Key",
    "God-Eternal Bontu",
    "Imp's Mischief",
    "Boseiju, Who Endures",
    "Cindervines",
    "Braids, Arisen Nightmare",
    "Spellskite",
    "Defense of the Heart",
    "Gift of Estates",
    "Masked Vandal",
    // Core theme d3, batch 6
    "Genji Glove",
    "Rise and Shine",
    // Core theme d3, batch 7
    "Winds of Abandon",
    "Tainted Pact",
    "Demonlord Belzenlok",
    // Core theme d3, batch 8
    "Benevolent Bodyguard",
    "Cartel Aristocrat",
    "Akroma's Will",
    "Serra's Emissary",
    // Core theme d3, batch 9
    "Return to Dust",
    "Reconnaissance",
    "Raffine, Scheming Seer",
    // Core theme d3, batch 10
    "Mirror Entity",
    "Kormus Bell",
    "Song of the Dryads",
    "Faerie Conclave",
    "Raging Ravine",
    "Blinkmoth Nexus",
    "Mishra's Factory",
    "Mutavault",
    "Abigale, Eloquent First-Year",
    // Core theme d3, batch 11
    "Storm of Souls",
    // Core theme d3, batch 13
    "Massacre Girl",
    "Archfiend of Ifnir",
    "The Meathook Massacre",
    "Wan Shi Tong, Librarian",
    "Korvold, Fae-Cursed King",
    "Savra, Queen of the Golgari",
    "Benefactor's Draught",
    "Well Rested",
    "Sphere Grid",
    "Rapacious Guest",
    "Klothys, God of Destiny",
    "Ripples of Undeath",
    // Core theme d3, batch 14
    "Professor Onyx",
    "Flusterstorm",
    "End the Festivities",
    "Tectonic Hazard",
    "Smash to Dust",
    "Debt to the Deathless",
    "Wall of Reverence",
    "Buried Ruin",
    "Tomb of the Spirit Dragon",
    "Zhalfirin Void",
    "All Is Dust",
    "Bane of Bala Ged",
    "Portal to Phyrexia",
    // Core theme d3, batch 15
    "Fade from History",
    "Warping Wail",
    "Exalted Flamer of Tzeentch",
    "Expressive Iteration",
    "Mission Briefing",
    "Mizzix's Mastery",
    // Core theme d3, batch 18
    "Minamo, School at Water's Edge",
    "Torment of Hailfire",
    "Ensnare",
    "Kinnan, Bonder Prodigy",
    "Orcish Bowmasters",
    "Cloudstone Curio",
    "Teething Wurmlet",
    "Sanctum of Ugin",
    "Rishkar's Expertise",
    // Core theme d3, batch 20
    "Dragon Tempest",
    "Ledger Shredder",
    "Ancient Brass Dragon",
    // Core theme d3, batch 21
    "Lord of Extinction",
    "Accursed Marauder",
    "Drana, Liberator of Malakir",
    "Canopy Gargantuan",
    "Vampire Hexmage",
    "Takenuma, Abandoned Mire",
    // Core theme d3, batch 22
    "Organic Extinction",
    "Camellia, the Seedmiser",
    "Dig Through Time",
    // Core theme d3, batch 27
    "Mikaeus, the Unhallowed",
    "Skyscribing",
    // Core theme d3, batch 29
    "Fabled Passage",
    // Core theme d3, batch 31
    "Malcolm, Alluring Scoundrel",
    "Brightcap Badger // Fungus Frolic",
    // Core theme d3, batch 32
    "Shanna, Sisay's Legacy",
    // Core theme d3, batch 33
    "Chandra, Dressed to Kill",
    "Adept Watershaper",
    "Riverguard's Reflexes",
    "Keep Out",
    "Terminate",
    "Sear",
    "Boulder Dash",
    "Goatnap",
    "Crib Swap",
    // Core theme d3, batch 34
    "Kinscaer Sentry",
    "Alesha, Who Smiles at Death",
    "Ride the Shoopuf",
    "Kodama of the East Tree",
    // Core theme d3, batch 35
    "Noggle the Mind",
    "Maskwood Nexus",
    // Core theme d3, batch 36
    "Jin-Gitaxias, Progress Tyrant",
    "Silence",
    "Drannith Magistrate",
    "Vizier of Remedies",
    "Mental Misstep",
    "Spell Pierce",
    "Dismember",
    "Opposition Agent",
    // Core theme d3, batch 37
    "Ram Through",
    "Scale Up",
    "Roiling Regrowth",
    "Planar Engineering",
    "Entish Restoration",
    "Archdruid's Charm",
    "Ad Nauseam",
    "Vraska, Betrayal's Sting",
    // Core theme d3, batch 38
    "Mausoleum Wanderer",
    "Skycat Sovereign",
    "Underdark Rift",
    "Crux of Fate",
    "Apocalypse",
    "Karrthus, Tyrant of Jund",
    "Vaevictis Asmadi, the Dire",
    "Kindred Summons",
    "Shadowspear",
    "Brain Freeze",
    "Blackblade Reforged",
    // Core theme d3, batch 41
    "Darksteel Mutation",
    "Ashaya, Soul of the Wild",
    "Loran's Escape",
    "Kenrith's Transformation",
    "The Battle of Bywater",
    "Dakkon Blackblade",
    "Scion of Oona",
    "Sword of Light and Shadow",
    "Reckless Endeavor",
    "Garruk, Primal Hunter",
    // Core theme d3, batch 43
    "Zur the Enchanter",
    "Nim Deathmantle",
    "Scourge of Valkas",
    "Atarka, World Render",
    "Lathliss, Dragon Queen",
    "Scourge of the Throne",
    "Veil of Summer",
    "Allosaurus Shepherd",
    "Finale of Devastation",
    "Song of Totentanz",
    "Archon of Cruelty",
    "Papalymo Totolymo",
    "Urza, Lord High Artificer",
    "Autumn's Veil",
    "Regrowth",
    "Bala Ged Recovery // Bala Ged Sanctuary",
    "Broodcaller Scourge",
    // Core theme d3, batch 50
    "Hearthhull, the Worldseed",
    "Chain of Vapor",
    // Core theme d3, batch 51
    "Whirlwind Denial",
    "Saw in Half",
    "Captivating Vampire",
    // Core theme d3, batch 52
    "Open the Armory",
    "Burning Inquiry",
    "Rakdos Charm",
    "Exhume",
    "Living Death",
    // Core theme d3, batch 53
    "Ethereal Armor",
    "All That Glitters",
    "Auramancer's Guise",
    "Sage's Reverie",
    // Core theme d3, batch 54
    "Hoarding Broodlord",
    "Unquestioned Authority",
    "Daybreak Coronet",
    "Super State",
    "Vile Mutilator",
    // Core theme d3, batch 55
    "Single Combat",
    "Consuming Tide",
    "Gifts Ungiven",
    "Burning-Rune Demon",
    // Core theme d3, batch 56
    "Heliod, the Radiant Dawn // Heliod, the Warped Eclipse",
    // Core theme d3, batch 57
    "The Scarab God",
    "Emiel the Blessed",
    "Feldon of the Third Path",
    "Ondu Spiritdancer",
    // Core theme d3, batch 58
    "City on Fire",
    "Fracturing Gust",
    "Iroas, God of Victory",
    "Citadel Siege",
    // Core theme d3, batch 59
    "Death Cloud",
    "Liliana of the Dark Realms",
    "Sudden Spoiling",
    // Night round 2, batch 61
    "Time Warp",
    "Blossoming Defense",
    "Wargate",
    "Woodland Bellower",
    "Planar Bridge",
    "Asceticism",
    "Moon-Vigil Adherents",
    // Night round 2, batch 62
    "Terastodon",
    "Intruder Alarm",
    "Blatant Thievery",
    "Treachery",
    "Brought Back",
    "Eclipsed Elf",
    "Stalactite Dagger",
    "Tam, Mindful First-Year",
    // Night round 2, batch 63
    "Enter the Infinite",
    "Bloodline Bidding",
    "Spry and Mighty",
    "Trystan's Command",
    "Semester's End",
    "Venser, the Sojourner",
    // Night round 2, batch 64
    "Abdel Adrian, Gorion's Ward",
    "Omni-Changeling",
    "Dawn-Blessed Pennant",
];
