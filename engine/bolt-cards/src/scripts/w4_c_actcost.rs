//! Cards push 4, core lane actcost: cards unlocked by unusual ability costs and by payments made as
//! something resolves (bolt-core game/w4c_actcost.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_actcost.rs.

use super::*;
use bolt_core::{G13Effect, LpFEffect, LpPaEffect, LpPbEffect, LpPcEffect};
use bolt_core::{
    W4cActcostCost as Cost, W4cActcostEffect as Op, W4cActcostPart as Part, W4cActcostPrice as Price,
    W4cActcostThen as Then, W4cActcostVerb as Verb, W4cActcostWhat as What,
};

const fn op(e: Op) -> Effect {
    Effect::LaneW4cActcost(e)
}

const fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

/// "You may [price]. If you do, [the rest]."
const fn may_pay(price: &'static Price) -> Effect {
    op(Op::MayPay {
        price,
        then: Then::Rest,
        otherwise: &[],
    })
}

/// "Waterbend {N}: ..."
fn waterbend(d: &mut CardDef, n: u8, effects: Vec<Effect>) -> usize {
    let i = activated(d, "", false, vec![], effects);
    d.activated[i].w4c_actcost.waterbend = n;
    i
}

/// `activated`, with these objects in the cost.
fn costing(
    d: &mut CardDef,
    cost: &str,
    tap: bool,
    parts: &'static [Part],
    targets: Vec<Filter>,
    effects: Vec<Effect>,
) -> usize {
    let n = activated(d, cost, tap, targets, effects);
    d.activated[n].w4c_actcost = Cost {
        parts,
        ..Cost::default()
    };
    n
}

fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
}

/// Tranquil Frillback's "choose up to `n`": each set of at most `n` of the three modes, none too.
fn frillback_modes(n: u32) -> Vec<Ability> {
    (0..8u32)
        .filter(|set| set.count_ones() <= n)
        .map(|set| {
            let mut a = Ability::new(vec![], vec![]);
            if set & 1 > 0 {
                a.targets.push(ARTIFACT_OR_ENCHANTMENT);
                a.effects.push(Effect::Destroy(0));
            }
            if set & 2 > 0 {
                let slot = a.targets.len() as u8;
                a.targets.push(Filter::PLAYER);
                a.effects.push(Effect::ExileGraveyard {
                    who: Who::TargetPlayer(slot),
                });
            }
            if set & 4 > 0 {
                a.effects.push(gain(4));
            }
            a
        })
        .collect()
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Costs ----
        "Millikin" => s(&["{T}, Mill a card: Add {C}."], |d, _| {
            let n = activated(d, "", true, vec![], vec![Effect::AddColorless(1)]);
            d.activated[n].w4c_actcost.mill = 1;
        }),
        "Mount Doom" => s(
            &[
                "{T}, Pay 1 life: Add {B} or {R}.",
                "{1}{B}{R}, {T}: Mount Doom deals 1 damage to each opponent.",
                "{5}{B}{R}, {T}, Sacrifice Mount Doom and a legendary artifact: Choose up to two creatures, then destroy the rest. Activate only as a sorcery.",
            ],
            |d, _| {
                let n = activated(d, "", true, vec![], vec![Effect::AddManaEither(Color::Black, Color::Red)]);
                d.activated[n].life = 1;
                activated(d, "{1}{B}{R}", true, vec![], vec![damage(1, Recipient::EachOpponent)]);
                const ARTIFACT: What = What { legendary: true, other: true, ..What::ARTIFACT };
                const PARTS: &[Part] = &[Part { n: 1, more: 0, ways: &[(Verb::Sacrifice, ARTIFACT)] }];
                let n = costing(d, "{5}{B}{R}", true, PARTS, vec![], vec![op(Op::KeepCreaturesDestroyRest(2))]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Marwyn, the Clearcutter" => s(&["{2}, {T}, Sacrifice an artifact or land: Draw a card."], |d, _| {
            const WHAT: What = What { land: true, ..What::ARTIFACT };
            const PARTS: &[Part] = &[Part { n: 1, more: 0, ways: &[(Verb::Sacrifice, WHAT)] }];
            costing(d, "{2}", true, PARTS, vec![], vec![draw(1)]);
        }),
        "Rust Harvester" => s(
            &["{2}, {T}, Exile an artifact card from your graveyard: Put a +1/+1 counter on this creature, then it deals damage equal to its power to any target."],
            |d, _| {
                const PARTS: &[Part] = &[Part { n: 1, more: 0, ways: &[(Verb::ExileFromGraveyard, What::ARTIFACT)] }];
                let hit = Effect::LaneLpPa(LpPaEffect::DamageSourcePowerAnyTarget(0));
                costing(d, "{2}", true, PARTS, vec![Filter::ANY], vec![Effect::CountersSelf { n: 1 }, hit]);
            },
        ),
        "Postmortem Professor" => s(
            &[
                "This creature can't block.",
                "Whenever this creature attacks, each opponent loses 1 life and you gain 1 life.",
                "{1}{B}, Exile an instant or sorcery card from your graveyard: Return this card from your graveyard to the battlefield.",
            ],
            |d, _| {
                d.cant_block = true;
                on(d, When::Attacks, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, gain(1)]);
                const WHAT: What = What { instant: true, sorcery: true, ..What::ANY };
                const PARTS: &[Part] = &[Part { n: 1, more: 0, ways: &[(Verb::ExileFromGraveyard, WHAT)] }];
                let n = costing(d, "{1}{B}", false, PARTS, vec![], vec![Effect::ReturnSelfFromGraveyard]);
                d.activated[n].from_graveyard = true;
            },
        ),
        "Earthrumbler" => s(
            &[
                "Exile an artifact or creature card from your graveyard: This Vehicle becomes an artifact creature until end of turn.",
                "Crew 3",
            ],
            |d, _| {
                const WHAT: What = What { artifact: true, ..What::CREATURE };
                const PARTS: &[Part] = &[Part { n: 1, more: 0, ways: &[(Verb::ExileFromGraveyard, WHAT)] }];
                costing(d, "", false, PARTS, vec![], vec![Effect::CrewedSelf]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 3;
            },
        ),
        "Solitary Cell" => s(
            &[
                "When this artifact enters, exile target nonland permanent an opponent controls with mana value 3 or less until this artifact leaves the battlefield.",
                "{1}, {T}, Discard a legendary card: Draw a card.",
            ],
            |d, _| {
                let f = Filter { max_mana_value: Some(3), ..OPP_NONLAND };
                on(d, When::Enters, vec![f], vec![Effect::ExileUntilSourceLeaves(0)]);
                const WHAT: What = What { legendary: true, ..What::ANY };
                const PARTS: &[Part] = &[Part { n: 1, more: 0, ways: &[(Verb::Discard, WHAT)] }];
                costing(d, "{1}", true, PARTS, vec![], vec![draw(1)]);
            },
        ),
        // Not a mana ability: it has a target (CR 605.1a).
        "Radiant Lotus" => s(
            &["{T}, Sacrifice one or more artifacts: Choose a color. Target player adds three mana of the chosen color for each artifact sacrificed this way."],
            |d, _| {
                const PARTS: &[Part] = &[Part { n: 1, more: u8::MAX, ways: &[(Verb::Sacrifice, What::ARTIFACT)] }];
                let mana = op(Op::TargetPlayerAddsOneColorPerPaid { slot: 0, n: 3 });
                costing(d, "", true, PARTS, vec![Filter::PLAYER], vec![mana]);
            },
        ),
        "Basri, Tomorrow's Champion" => s(
            &[
                "{W}, {T}, Exert Basri: Create a 1/1 white Cat creature token with lifelink.",
                "Cycling {2}{W}",
                "When you cycle this card, Cats you control gain hexproof and indestructible until end of turn.",
            ],
            |d, t| {
                let cat = Effect::CreateToken { who: Who::You, def: t.grown("cat_1_1_white_lifelink"), n: 1 };
                let n = activated(d, "{W}", true, vec![], vec![cat]);
                d.activated[n].w4c_actcost.exert_self = true;
                cycling(d, "{2}{W}");
                let keywords = Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE);
                on(d, When::YouCycleThis, vec![], vec![Effect::GrantSubtypeYouControlEot { sub: "Cat", keywords }]);
            },
        ),
        "Bullseye, Death Dealer" => s(
            &[
                "When Bullseye enters, you may sacrifice an artifact or discard a nonland card. When you do, Bullseye deals 2 damage to any target.",
                "{3}, {T}, Sacrifice an artifact or discard a nonland card: Bullseye deals 2 damage to any target.",
            ],
            |d, _| {
                const NONLAND: What = What { nonland: true, ..What::ANY };
                const PARTS: &[Part] =
                    &[Part { n: 1, more: 0, ways: &[(Verb::Sacrifice, What::ARTIFACT), (Verb::Discard, NONLAND)] }];
                const PRICE: Price = Price { parts: PARTS, ..Price::FREE };
                let two = || vec![damage(2, Recipient::Target(0))];
                let pay = op(Op::MayPay { price: &PRICE, then: Then::Reflexive(1), otherwise: &[] });
                on(d, When::Enters, vec![], vec![pay]);
                on(d, When::Never, vec![Filter::ANY], two()); // trigger 1: "when you do"
                costing(d, "{3}", true, PARTS, vec![Filter::ANY], two());
            },
        ),
        "Ice Cream Kitty" => s(
            &[
                "{2}, Sacrifice another creature or token: Draw a card. Activate only as a sorcery.",
                "{2}, {T}, Sacrifice this creature: You gain 3 life.",
            ],
            |d, _| {
                const OTHER: What = What { or_token: true, other: true, ..What::CREATURE };
                const PARTS: &[Part] = &[Part { n: 1, more: 0, ways: &[(Verb::Sacrifice, OTHER)] }];
                let n = costing(d, "{2}", false, PARTS, vec![], vec![draw(1)]);
                d.activated[n].sorcery = true;
                let n = activated(d, "{2}", true, vec![], vec![gain(3)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Urban Retreat" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {G}, {W}, or {U}.",
                "{2}, Return a tapped creature you control to its owner's hand: Put this card from your hand onto the battlefield. Activate only as a sorcery.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Green, Color::White, Color::Blue]));
                const TAPPED: What = What { tapped: true, ..What::CREATURE };
                const PARTS: &[Part] = &[Part { n: 1, more: 0, ways: &[(Verb::ReturnToHand, TAPPED)] }];
                let put = Effect::LaneLpPb(LpPbEffect::G13(G13Effect::PutSelfFromHand));
                let n = costing(d, "{2}", false, PARTS, vec![], vec![put]);
                d.activated[n].sorcery = true;
                d.lp_pb.g13_from_hand = Some(n);
            },
        ),
        "Page, Loose Leaf" => s(
            &[
                "{T}: Add {C}.",
                "Grandeur \u{2014} Discard another card named Page, Loose Leaf: Reveal cards from the top of your library until you reveal an instant or sorcery card. Put that card into your hand and the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                const NAMESAKE: What = What { same_name: true, other: true, ..What::ANY };
                const PARTS: &[Part] = &[Part { n: 1, more: 0, ways: &[(Verb::Discard, NAMESAKE)] }];
                costing(d, "", false, PARTS, vec![], vec![op(Op::RevealUntilInstantOrSorcery)]);
            },
        ),
        "Sunforger" => s(
            &[
                "Equipped creature gets +4/+0.",
                "{R}{W}, Unattach this Equipment: Search your library for a red or white instant card with mana value 4 or less and cast that card without paying its mana cost. Then shuffle.",
                "Equip {3}",
            ],
            |d, _| {
                attached(d, false, 4, 0, Keywords::NONE);
                let what = SearchFor::W4cActcostInstant { colors: [true, false, false, true, false], mv: 4 };
                let find = search(what, SearchTo::LpPaHold);
                let n = activated(d, "{R}{W}", false, vec![], vec![find, op(Op::CastFoundFromLibraryFree)]);
                d.activated[n].w4c_actcost.unattach_self = true;
                equip(d, "{3}");
            },
        ),
        // ---- Waterbend ----
        "Katara, Water Tribe's Hope" => s(
            &[
                "When Katara enters, create a 1/1 white Ally creature token.",
                "Waterbend {X}: Creatures you control have base power and toughness X/X until end of turn. X can't be 0. Activate only during your turn.",
            ],
            |d, t| {
                let ally = Effect::CreateToken { who: Who::You, def: t.grown("ally_1_1_white"), n: 1 };
                on(d, When::Enters, vec![], vec![ally]);
                let n = activated(d, "", false, vec![], vec![Effect::LaneLpPb(LpPbEffect::YourCreaturesBaseXEot)]);
                d.activated[n].w4c_actcost.waterbend_x = true;
                d.activated[n].your_turn_only = true;
            },
        ),
        "Katara, Bending Prodigy" => s(
            &[
                "At the beginning of your end step, if Katara is tapped, put a +1/+1 counter on her.",
                "Waterbend {6}: Draw a card.",
            ],
            |d, _| {
                let end = When::EndStep { your_turn_only: true };
                conditional(d, end, Condition::SourceTapped, vec![], vec![Effect::CountersSelf { n: 1 }]);
                waterbend(d, 6, vec![draw(1)]);
            },
        ),
        "Flexible Waterbender" => s(
            &["Waterbend {3}: This creature has base power and toughness 5/2 until end of turn."],
            |d, _| {
                waterbend(d, 3, vec![op(Op::BaseSelfEot(5, 2))]);
            },
        ),
        "Foggy Swamp Vinebender" => s(
            &[
                "This creature can't be blocked by creatures with power 2 or less.",
                "Waterbend {5}: Put a +1/+1 counter on this creature. Activate only during your turn.",
            ],
            |d, _| {
                d.not_blocked_by_power_at_most = Some(2);
                let n = waterbend(d, 5, vec![Effect::CountersSelf { n: 1 }]);
                d.activated[n].your_turn_only = true;
            },
        ),
        "Geyser Leaper" => s(&["Waterbend {4}: Draw a card, then discard a card."], |d, _| {
            waterbend(d, 4, vec![draw(1), discard(1)]);
        }),
        "Giant Koi" => s(
            &["Waterbend {3}: This creature can't be blocked this turn.", "Islandcycling {2}"],
            |d, _| {
                waterbend(d, 3, vec![Effect::GrantSelf { keywords: Keywords::UNBLOCKABLE }]);
                let island = SearchFor::LandTypes { types: land_types(&["Island"]), basic: false };
                let n = activated(d, "{2}", false, vec![], vec![search(island, SearchTo::Hand)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Invasion Submersible" => s(
            &[
                "When this Vehicle enters, return up to one other target nonland permanent to its owner's hand.",
                "Exhaust — Waterbend {3}: This Vehicle becomes an artifact creature. Put three +1/+1 counters on it.",
            ],
            |d, _| {
                let other = Filter { other: true, controller: Controller::Any, ..OPP_NONLAND };
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![other], vec![Effect::Bounce(0)]) });
                let n = waterbend(d, 3, vec![op(Op::BecomeArtifactCreature), Effect::CountersSelf { n: 3 }]);
                d.activated[n].exhaust = true;
            },
        ),
        "Water Tribe Rallier" => s(
            &["Waterbend {5}: Look at the top four cards of your library. You may reveal a creature card with power 3 or less from among them and put it into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                let pick = Pick::CreaturePowerAtMost(3);
                let look = Effect::LookAtTop { n: 4, pick, chosen_to: LookTo::Hand, rest_to: LookRest::BottomRandom };
                waterbend(d, 5, vec![look]);
            },
        ),
        "Aang's Iceberg" => s(
            &[
                "When this enchantment enters, exile up to one other target nonland permanent until this enchantment leaves the battlefield.",
                "Waterbend {3}: Sacrifice this enchantment. If you do, scry 2.",
            ],
            |d, _| {
                let other = Filter { other: true, controller: Controller::Any, ..OPP_NONLAND };
                let exile = up_to(vec![other], vec![Effect::ExileUntilSourceLeaves(0)]);
                d.triggers.push(Trigger { when: When::Enters, ability: exile });
                waterbend(d, 3, vec![op(Op::SacrificeSourceIfYouDo), Effect::Scry { n: 2 }]);
            },
        ),
        "Waterbending Lesson" => s(&["Draw three cards. Then discard a card unless you waterbend {2}."], |d, _| {
            const PRICE: Price = Price { waterbend: 2, ..Price::FREE };
            const DISCARD: &[Effect] = &[Effect::Discard { who: Who::You, n: 1 }];
            let unless = op(Op::MayPay { price: &PRICE, then: Then::Rest, otherwise: DISCARD });
            spell(d, vec![], vec![draw(3), unless]);
        }),
        // ---- Ward ----
        "Ulamog's Dreadsire" => s(
            &[
                "Ward\u{2014}Sacrifice a permanent with mana value 1 or greater.",
                "{T}: Create a 10/10 colorless Eldrazi creature token.",
            ],
            |d, t| {
                d.ward_sacrifice = 1;
                d.lp_pb.w4c_actcost.ward_sacrifice_min_mv = 1;
                activated(d, "", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.eldrazi, n: 1 }]);
            },
        ),
        "Raubahn, Bull of Ala Mhigo" => s(
            &[
                "Ward\u{2014}Pay life equal to Raubahn's power.",
                "Whenever Raubahn attacks, attach up to one target Equipment you control to target attacking creature.",
            ],
            |d, _| {
                d.lp_pb.w4c_actcost.ward_life_power = true;
                // The creature first, so that only the Equipment can be left out.
                let attacker = Filter { attacking: true, ..CREATURE };
                let equipment = Filter { subtype: Some("Equipment"), ..ARTIFACT.controlled_by(Controller::You) };
                let attach = Effect::LaneLpF(LpFEffect::AttachSlotTo { what: 1, to: 0 });
                let mut a = Ability::new(vec![attacker, equipment], vec![attach]);
                a.min_targets = Some(1);
                d.triggers.push(Trigger { when: When::Attacks, ability: a });
            },
        ),
        // ---- Payments on resolution ----
        "Miara, Thorn of the Glade" => s(
            &[
                "Whenever Miara or another Elf you control dies, you may pay {1} and 1 life. If you do, draw a card.",
                "Partner",
            ],
            |d, _| {
                const PRICE: Price = Price { mana: Price::mana(1, [0; 5]), life: 1, ..Price::FREE };
                on(d, When::ThisOrAnotherYouControlDiesWithSubtype("Elf"), vec![], vec![may_pay(&PRICE), draw(1)]);
            },
        ),
        "Tranquil Frillback" => s(
            &[
                "When this creature enters, you may pay {G} up to three times. When you pay this cost one or more times, choose up to that many \u{2014}",
                "\u{2022} Destroy target artifact or enchantment.",
                "\u{2022} Exile target player's graveyard.",
                "\u{2022} You gain 4 life.",
            ],
            |d, _| {
                const PRICE: Price = Price { mana: Price::mana(0, [0, 0, 0, 0, 1]), times: 3, ..Price::FREE };
                let pay = op(Op::MayPay { price: &PRICE, then: Then::ReflexiveByCount(1), otherwise: &[] });
                on(d, When::Enters, vec![], vec![pay]);
                for n in 1..=3 {
                    on_modal(d, When::Never, None, frillback_modes(n)); // paid n times
                }
            },
        ),
        "Killer Service" => s(
            &[
                "When this enchantment enters, create a number of Food tokens equal to the number of opponents you have.",
                "At the beginning of your end step, you may pay {2} and sacrifice a token. If you do, create a 4/4 green Rhino Warrior creature token.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::LaneLpPa(LpPaEffect::CreateTokenPerOpponent(t.food))]);
                const PRICE: Price = Price {
                    mana: Price::mana(2, [0; 5]),
                    parts: &[Part { n: 1, more: 0, ways: &[(Verb::Sacrifice, What::TOKEN)] }],
                    ..Price::FREE
                };
                let rhino = Effect::CreateToken { who: Who::You, def: t.grown("rhino_warrior_4_4_green"), n: 1 };
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![may_pay(&PRICE), rhino]);
            },
        ),
        "Flameblast Dragon" => s(
            &["Whenever this creature attacks, you may pay {X}{R}. If you do, this creature deals X damage to any target."],
            |d, _| {
                let pay = op(Op::MayPayX(Price::mana(0, [0, 0, 0, 1, 0])));
                on(d, When::Attacks, vec![Filter::ANY], vec![pay, Effect::DamageX { to: Recipient::Target(0) }]);
            },
        ),
        "Command Bridge" => s(
            &[
                "This land enters tapped.",
                "When this land enters, sacrifice it unless you tap an untapped permanent you control.",
                "{T}: Add one mana of any color.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&Color::ALL));
                const PRICE: Price = Price {
                    parts: &[Part { n: 1, more: 0, ways: &[(Verb::Tap, What::ANY)] }],
                    ..Price::FREE
                };
                const SACRIFICE: &[Effect] = &[Effect::LaneLpPc(LpPcEffect::SacrificeSelf)];
                let unless = op(Op::MayPay { price: &PRICE, then: Then::Rest, otherwise: SACRIFICE });
                on(d, When::Enters, vec![], vec![unless]);
            },
        ),
        "Ravenous Rotbelly" => s(
            &["When this creature enters, you may sacrifice up to three Zombies. When you sacrifice one or more Zombies this way, each opponent sacrifices that many creatures of their choice."],
            |d, _| {
                const ZOMBIE: What = What { subtypes: &["Zombie"], ..What::ANY };
                const PRICE: Price = Price {
                    parts: &[Part { n: 1, more: 2, ways: &[(Verb::Sacrifice, ZOMBIE)] }],
                    ..Price::FREE
                };
                let pay = op(Op::MayPay { price: &PRICE, then: Then::ReflexiveByCount(1), otherwise: &[] });
                on(d, When::Enters, vec![], vec![pay]);
                for n in 1..=3 {
                    on(d, When::Never, vec![], vec![Effect::SacrificeCreatures { who: Who::EachOpponent, n }]);
                }
            },
        ),
        _ => None,
    }
}

pub const W4_C_ACTCOST_SCRIPTED: &[&str] = &[
    "Aang's Iceberg",
    "Basri, Tomorrow's Champion",
    "Bullseye, Death Dealer",
    "Command Bridge",
    "Earthrumbler",
    "Flameblast Dragon",
    "Flexible Waterbender",
    "Foggy Swamp Vinebender",
    "Geyser Leaper",
    "Giant Koi",
    "Ice Cream Kitty",
    "Invasion Submersible",
    "Katara, Bending Prodigy",
    "Katara, Water Tribe's Hope",
    "Killer Service",
    "Marwyn, the Clearcutter",
    "Miara, Thorn of the Glade",
    "Millikin",
    "Mount Doom",
    "Page, Loose Leaf",
    "Postmortem Professor",
    "Radiant Lotus",
    "Raubahn, Bull of Ala Mhigo",
    "Ravenous Rotbelly",
    "Rust Harvester",
    "Solitary Cell",
    "Sunforger",
    "Tranquil Frillback",
    "Ulamog's Dreadsire",
    "Urban Retreat",
    "Water Tribe Rallier",
    "Waterbending Lesson",
];
