//! Cards push 3, desktop lane D12: NL precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_d12.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{G5Effect, GrowPcEffect, LpNsEffect, LpPbEffect};

fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

/// "This land enters tapped." / "{T}: Add {a} or {b}." (the common taplands)
fn tapland(d: &mut CardDef, colors: &[Color]) {
    d.enters_tapped = true;
    d.mana = Some(ManaSource::of(colors));
}

fn pc(e: GrowPcEffect) -> Effect {
    Effect::GrowPc(e)
}

/// "Miracle {cost}" (CR 702.94), as Reforge the Soul.
fn miracle(d: &mut CardDef, cost: &str) {
    d.lp_ns.miracle = ManaCost::parse(cost);
    on(
        d,
        When::LpNsMiracle,
        vec![],
        vec![Effect::LaneLpNs(LpNsEffect::MiracleCastWindow)],
    );
}

/// "Crew N"
fn crew(d: &mut CardDef, n: u8) {
    let k = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
    d.activated[k].crew = n;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Sanitarium Skeleton" => s(&["{2}{B}: Return this card from your graveyard to your hand."], |d, _| {
            let n = activated(d, "{2}{B}", false, vec![], vec![Effect::ReturnSelfToHand]);
            d.activated[n].from_graveyard = true;
        }),
        "Somberwald Beastmaster" => s(
            &[
                "When this creature enters, create a 2/2 green Wolf creature token, a 3/3 green Beast creature token, and a 4/4 green Beast creature token.",
                "Creature tokens you control have deathtouch.",
            ],
            |d, t| {
                let make = |def| Effect::CreateToken { who: Who::You, def, n: 1 };
                let beasts = [t.grown("beast_3_3_green"), t.grown("beast_4_4_green")];
                on(d, When::Enters, vec![], vec![make(t.wolf_green), make(beasts[0]), make(beasts[1])]);
                static_on(d, Scope::YourCreatureTokens, false, Keywords::DEATHTOUCH);
            },
        ),
        "Where Ancients Tread" => s(
            &["Whenever a creature you control with power 5 or greater enters, you may have this enchantment deal 5 damage to any target."],
            |d, _| {
                let five = vec![damage(5, Recipient::Target(0))];
                may(d, When::YourCreatureEntersWithPowerAtLeast(5), vec![Filter::ANY], five);
            },
        ),
        "Angel of Flight Alabaster" => s(
            &["At the beginning of your upkeep, return target Spirit card from your graveyard to your hand."],
            |d, _| {
                let spirit = Filter { subtype: Some("Spirit"), ..graveyard_cards(false, Controller::You) };
                on(d, When::Upkeep { your_turn_only: true }, vec![spirit], vec![Effect::Bounce(0)]);
            },
        ),
        // Evolve as Gyre Sage's.
        "Experiment One" => s(
            &["Evolve", "Remove two +1/+1 counters from this creature: Regenerate it."],
            |d, _| {
                let that = Filter { triggering: true, ..CREATURE };
                on(d, When::AnotherCreatureYouControlEnters, vec![that], vec![Effect::Evolve(0)]);
                let n = activated(d, "", false, vec![], vec![Effect::RegenerateSelf]);
                d.activated[n].remove_plus_counters = 2;
            },
        ),
        "Dreadbringer Lampads" => s(
            &["Constellation — Whenever this creature or another enchantment you control enters, target creature gains intimidate until end of turn."],
            |d, _| {
                let grant = Effect::Grant { slot: 0, keywords: Keywords::INTIMIDATE };
                on(d, When::EnchantmentYouControlEnters, vec![CREATURE], vec![grant]);
            },
        ),
        // Bestow (CR 702.103) as Nighthowler's.
        "Chromanticore" => s(
            &[
                "Bestow {2}{W}{U}{B}{R}{G}",
                "Enchanted creature gets +4/+4 and has flying, first strike, vigilance, trample, and lifelink.",
            ],
            |d, _| {
                d.alt_cost = Some((ManaCost::parse("{2}{W}{U}{B}{R}{G}").expect("cost"), 0));
                d.overload_spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.mana_ext.bestow = true;
                let k = Keywords::FLYING
                    .with(Keywords::FIRST_STRIKE)
                    .with(Keywords::VIGILANCE)
                    .with(Keywords::TRAMPLE)
                    .with(Keywords::LIFELINK);
                attached(d, false, 4, 4, k);
            },
        ),
        // As Commandeer, for any spell.
        "Aethersnatch" => s(&["Gain control of target spell. You may choose new targets for it."], |d, _| {
            spell(d, vec![SPELL], vec![pc(GrowPcEffect::GainControlOfSpell(0))]);
        }),
        "Hidden Nursery" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {G}.",
                "{4}{G}, {T}, Sacrifice this land: Discover 4. Activate only as a sorcery.",
            ],
            |d, _| {
                tapland(d, &[Color::Green]);
                let n = activated(d, "{4}{G}", true, vec![], vec![Effect::Discover(4)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Strategic Planning" => s(
            &["Look at the top three cards of your library. Put one of them into your hand and the rest into your graveyard."],
            |d, _| {
                let rest_to = LookRest::GraveyardTakeOne;
                let look = Effect::LookAtTop { n: 3, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to };
                spell(d, vec![], vec![look]);
            },
        ),
        // As Lumbering Falls.
        "Stirring Wildwood" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {G} or {W}.",
                "{1}{G}{W}: Until end of turn, this land becomes a 3/4 green and white Elemental creature with reach. It's still a land.",
            ],
            |d, _| {
                tapland(d, &[Color::Green, Color::White]);
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 3,
                    toughness: 4,
                    subtypes: &["Elemental"],
                    keywords: Keywords::REACH,
                    colors: Some([true, false, false, false, true]),
                    artifact: false,
                    all_creature_types: false,
                };
                activated(d, "{1}{G}{W}", false, vec![], vec![animate]);
            },
        ),
        "Forum of Amity" => s(&["This land enters tapped.", "{T}: Add {W} or {B}.", "{2}{W}{B}, {T}: Surveil 1."], |d, _| {
            tapland(d, &[Color::White, Color::Black]);
            activated(d, "{2}{W}{B}", true, vec![], vec![Effect::Surveil { n: 1 }]);
        }),
        "Heralds of Tzeentch" => s(&["Cascade"], |d, _| {
            on(d, When::CastThisSpell, vec![], vec![Effect::Cascade]);
        }),
        "Sister Repentia" => s(
            &["Martyrdom — When this creature dies, you gain 2 life and draw two cards.", "Miracle {W}{B}"],
            |d, _| {
                on(d, When::Dies, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }, draw(2)]);
                miracle(d, "{W}{B}");
            },
        ),
        "Atalan Jackal" => s(
            &["Skilled Outrider — Whenever this creature deals combat damage to a player, you may search your library for a basic land card, put it onto the battlefield tapped, then shuffle."],
            |d, _| {
                let land = search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true });
                may(d, When::DealsCombatDamageToPlayer, vec![], vec![land]);
            },
        ),
        "Winged Sliver" => s(&["All Sliver creatures have flying."], |d, _| {
            static_on(d, Scope::LpJSubtypeCreatures("Sliver"), false, Keywords::FLYING);
        }),
        // Its own haste apart, as Goblin Warchief's.
        "Blur Sliver" => s(&["Sliver creatures you control have haste."], |d, _| {
            static_on(d, Scope::OtherYourSubtype("Sliver"), false, Keywords::HASTE);
            static_on(d, Scope::This, false, Keywords::HASTE);
        }),
        "Arcade Cabinet" => s(
            &[
                "When this artifact enters, put a +1/+1 counter on each of up to four target creatures.",
                "{2}, {T}, Sacrifice a token: Double the number of each kind of counter on target creature.",
            ],
            |d, _| {
                let effects = (0..4).map(|slot| Effect::Counters { slot, n: 1 }).collect();
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![CREATURE; 4], effects) });
                let n = activated(d, "{2}", true, vec![CREATURE], vec![Effect::DoubleEachCounter(0)]);
                d.activated[n].sacrifice_token = true;
            },
        ),
        "Haunted Cloak" => s(&["Equipped creature has vigilance, trample, and haste.", "Equip {1}"], |d, _| {
            attached(d, false, 0, 0, Keywords::VIGILANCE.with(Keywords::TRAMPLE).with(Keywords::HASTE));
            equip(d, "{1}");
        }),
        "Mask of Riddles" => s(
            &[
                "Equipped creature has fear.",
                "Whenever equipped creature deals combat damage to a player, you may draw a card.",
                "Equip {2}",
            ],
            |d, _| {
                attached(d, false, 0, 0, Keywords::FEAR);
                may(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![draw(1)]);
                equip(d, "{2}");
            },
        ),
        // "Doctor's companion" is a deck-building rule (CR 702.124m), nothing in play.
        "Leela, Sevateem Warrior" => s(
            &[
                "Whenever an opponent draws a card except the first one they draw in each of their draw steps, put a +1/+1 counter on Leela.",
                "Doctor's companion",
            ],
            |d, _| on(d, When::OpponentDrawsExceptFirstInDrawStep, vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Rogue Refiner" => s(&["When this creature enters, draw a card and you get {E}{E} ."], |d, _| {
            on(d, When::Enters, vec![], vec![draw(1), Effect::Energy(2)]);
        }),
        "Sinister Starfish" => s(&["{T}: Surveil 1."], |d, _| {
            activated(d, "", true, vec![], vec![Effect::Surveil { n: 1 }]);
        }),
        // The lands' mana as Primal Beyond's.
        "Avengers Tower" => s(
            &[
                "{T}: Add {C}.",
                "{T}: Add one mana of any color. Spend this mana only to cast a Hero spell or to activate an ability of a Hero source.",
                "{4}, {T}: Look at the top three cards of your library. You may reveal a Hero card from among them and put it into your hand. Put the rest on the bottom of your library in any order.",
            ],
            |d, _| {
                colorless(d);
                d.lp_pb.any_color_for_subtype = Some("Hero");
                let pick = Pick::SubtypesAny(&["Hero"]);
                let look = Effect::LookAtTop { n: 3, pick, chosen_to: LookTo::Hand, rest_to: LookRest::LpGuBottomAnyOrder };
                activated(d, "{4}", true, vec![], vec![look]);
            },
        ),
        // As Breath Weapon.
        "Vampires' Vengeance" => s(
            &["Vampires' Vengeance deals 2 damage to each non-Vampire creature. Create a Blood token."],
            |d, t| {
                let burn = Effect::LaneLpPb(LpPbEffect::G5(G5Effect::DamageEachCreatureExceptSubtype(2, "Vampire")));
                spell(d, vec![], vec![burn, Effect::CreateToken { who: Who::You, def: t.blood, n: 1 }]);
            },
        ),
        "Augur of Bolas" => s(
            &["When this creature enters, look at the top three cards of your library. You may reveal an instant or sorcery card from among them and put it into your hand. Put the rest on the bottom of your library in any order."],
            |d, _| {
                let rest_to = LookRest::LpGuBottomAnyOrder;
                let look = Effect::LookAtTop { n: 3, pick: Pick::InstantOrSorcery, chosen_to: LookTo::Hand, rest_to };
                on(d, When::Enters, vec![], vec![look]);
            },
        ),
        "Farm // Market" => s(
            &[
                "Destroy target attacking or blocking creature.",
                "Split: Aftermath",
                "Split: Draw two cards, then discard two cards.",
            ],
            |d, _| {
                spell(d, vec![Filter { lpo_attacking_or_blocking: true, ..CREATURE }], vec![Effect::Destroy(0)]);
                omen(d, Ability::new(vec![], vec![draw(2), discard(2)]));
                d.aftermath = true;
            },
        ),
        // As Crush Contraband. The two "target"s may be one artifact land (CR 115.3).
        "Fissure Vent" => s(
            &["Choose one or both —", "• Destroy target artifact.", "• Destroy target nonbasic land."],
            |d, _| {
                let land = Filter { artifacts: false, lands: true, nonbasic: true, ..ARTIFACT };
                modes(
                    d,
                    vec![
                        Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0)]),
                        Ability::new(vec![land], vec![Effect::Destroy(0)]),
                        Ability::new(vec![ARTIFACT, land], vec![Effect::Destroy(0), Effect::Destroy(1)]),
                    ],
                )
            },
        ),
        // Overload as Damn's.
        "Blustersquall" => s(&["Tap target creature you don't control.", "Overload {3}{U}"], |d, _| {
            spell(d, vec![OPP_CREATURE], vec![Effect::Tap(0)]);
            d.alt_cost = Some((ManaCost::parse("{3}{U}").expect("cost"), 0));
            d.overload_spell = Some(Ability::new(vec![], vec![pc(GrowPcEffect::TapOpponentsCreatures)]));
        }),
        "Haunted Library" => s(
            &["Whenever a creature an opponent controls dies, you may pay {1}. If you do, create a 1/1 white Spirit creature token with flying."],
            |d, t| {
                let pay = Effect::MayPay(ManaCost::parse("{1}").expect("cost"));
                let spirit = Effect::CreateToken { who: Who::You, def: t.spirit, n: 1 };
                on(d, When::OpponentCreatureDies, vec![], vec![pay, spirit]);
            },
        ),
        "Erkenbrand, Lord of Westfold" => s(
            &["Whenever Erkenbrand or another Human you control enters, creatures you control get +1/+0 until end of turn."],
            |d, _| {
                for when in [When::Enters, When::AnotherYouControlEntersWithSubtype("Human")] {
                    on(d, when, vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 0 }]);
                }
            },
        ),
        "Daxos's Torment" => s(
            &["Constellation — Whenever this enchantment or another enchantment you control enters, this enchantment becomes a 5/5 Demon creature with flying and haste in addition to its other types until end of turn."],
            |d, _| {
                let demon = Effect::BecomeCreatureUntilEotWith {
                    power: 5,
                    toughness: 5,
                    subtypes: &["Demon"],
                    keywords: Keywords::FLYING.with(Keywords::HASTE),
                    colors: None,
                    artifact: false,
                    all_creature_types: false,
                };
                on(d, When::EnchantmentYouControlEnters, vec![], vec![demon]);
            },
        ),
        "Sure-Footed Infiltrator" => s(
            &[
                "Tap another untapped Rogue you control: This creature can't be blocked this turn.",
                "Whenever this creature deals combat damage to a player, draw a card.",
            ],
            |d, _| {
                let rogue = Filter { creatures: false, any_permanent: true, subtype: Some("Rogue"), ..YOUR_CREATURE };
                let n = activated(d, "", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::UNBLOCKABLE }]);
                d.activated[n].tap_named_permanent = Some(rogue);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1)]);
            },
        ),
        "Mirkwood Elk" => s(
            &["Whenever this creature enters or attacks, return target Elf card from your graveyard to your hand. You gain life equal to that card's power."],
            |d, _| {
                let elf = Filter { subtype: Some("Elf"), ..graveyard_cards(false, Controller::You) };
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![elf], vec![Effect::Bounce(0), Effect::GainLifeSlotPower(0)]);
                }
            },
        ),
        "Night Scythe" => s(
            &["Invasion Beams — When this Vehicle enters, create a 2/2 black Necron Warrior artifact creature token.", "Crew 2"],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.necron_warrior, n: 1 }]);
                crew(d, 2);
            },
        ),
        _ => None,
    }
}

pub const W3_D12_SCRIPTED: &[&str] = &[
    "Sanitarium Skeleton",
    "Somberwald Beastmaster",
    "Where Ancients Tread",
    "Angel of Flight Alabaster",
    "Experiment One",
    "Dreadbringer Lampads",
    "Chromanticore",
    "Aethersnatch",
    "Hidden Nursery",
    "Strategic Planning",
    "Stirring Wildwood",
    "Forum of Amity",
    "Heralds of Tzeentch",
    "Sister Repentia",
    "Atalan Jackal",
    "Winged Sliver",
    "Blur Sliver",
    "Arcade Cabinet",
    "Haunted Cloak",
    "Mask of Riddles",
    "Leela, Sevateem Warrior",
    "Rogue Refiner",
    "Sinister Starfish",
    "Avengers Tower",
    "Vampires' Vengeance",
    "Augur of Bolas",
    "Farm // Market",
    "Fissure Vent",
    "Blustersquall",
    "Haunted Library",
    "Erkenbrand, Lord of Westfold",
    "Daxos's Torment",
    "Sure-Footed Infiltrator",
    "Mirkwood Elk",
    "Night Scythe",
];
