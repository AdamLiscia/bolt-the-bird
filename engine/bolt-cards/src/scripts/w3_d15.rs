//! Cards push 3, desktop lane D15: NL precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_d15.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpAEffect, LpPaEffect};

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

/// "Suspend N—{cost}" (CR 702.62), as Rift Sower's.
fn suspend(d: &mut CardDef, n: u8, cost: &str) {
    let i = activated(d, cost, false, vec![], vec![Effect::SuspendSource(n)]);
    d.activated[i].plot = true;
    d.activated[i].sorcery = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Nebelgast Herald" => s(
            &["Whenever this creature or another Spirit you control enters, tap target creature an opponent controls."],
            |d, _| {
                on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::Tap(0)]);
                on(d, When::AnotherYouControlEntersWithSubtype("Spirit"), vec![OPP_CREATURE], vec![Effect::Tap(0)]);
            },
        ),
        "Here Comes a New Hero!" => s(
            &["Target player draws X cards. Create a token that's a copy of up to one target creature with mana value X or less."],
            |d, _| {
                let small = Filter { mana_value_at_most_x: true, ..CREATURE };
                let copy = Effect::TokenCopyOfSlot { slot: 1, subtype: None, nonlegendary: false };
                spell(d, vec![Filter::PLAYER, small], vec![Effect::DrawXTarget(0), copy]);
                d.spell.as_mut().expect("the spell").min_targets = Some(1);
            },
        ),
        // Replicate as Pyromatics' (its copies keep the spell's targets).
        "Super Combo" => s(
            &["Replicate {2}", "Target creature you control deals damage equal to its power to target creature an opponent controls."],
            |d, _| {
                d.mana_ext.multikicker = ManaCost::parse("{2}");
                on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpellPerReplicate]);
                spell(d, vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::Bite { from: 0, to: 1 }]);
            },
        ),
        "Soul Snuffers" => s(&["When this creature enters, put a -1/-1 counter on each creature."], |d, _| {
            let each = vec![Effect::MinusCounterEach(Who::You), Effect::MinusCounterEach(Who::EachOpponent)];
            on(d, When::Enters, vec![], each);
        }),
        "Omnath, Locus of the Roil" => s(
            &[
                "When Omnath enters, it deals damage to any target equal to the number of Elementals you control.",
                "Landfall — Whenever a land you control enters, put a +1/+1 counter on target Elemental you control. If you control eight or more lands, draw a card.",
            ],
            |d, _| {
                let hit = Effect::DamagePerYouControlSubtype { subtype: "Elemental", slot: 0 };
                on(d, When::Enters, vec![Filter::ANY], vec![hit]);
                let elemental = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    any_permanent: true,
                    subtype: Some("Elemental"),
                    controller: Controller::You,
                    ..Filter::ANY
                };
                let effects = vec![Effect::Counters { slot: 0, n: 1 }, Effect::DrawMoreIfLands { n: 0, more: 1, lands: 8 }];
                on(d, When::LandYouControlEnters, vec![elemental], effects);
            },
        ),
        "Blade Sliver" => s(&["All Sliver creatures get +1/+0."], |d, _| {
            static_on(d, Scope::LpJSubtypeCreatures("Sliver"), false, Keywords::NONE);
            d.statics.last_mut().expect("just pushed").power = 1;
        }),
        "Goliath Truck" => s(
            &["Stowage — Whenever this Vehicle attacks, put two +1/+1 counters on another target attacking creature.", "Crew 2"],
            |d, _| {
                let attacker = Filter { attacking: true, other: true, ..CREATURE };
                on(d, When::Attacks, vec![attacker], vec![Effect::Counters { slot: 0, n: 2 }]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
            },
        ),
        // The granted trigger is written as this card's own, once per Sliver, as Moria Marauder's.
        "Capricious Sliver" => s(
            &["Sliver creatures you control have \"Whenever this creature deals combat damage to a player, exile the top card of your library. You may play that card this turn.\""],
            |d, _| {
                let when = When::YourCreatureOfSubtypesDealsCombatDamageToPlayer(&["Sliver"]);
                on(d, when, vec![], vec![Effect::ExileTopToPlayThisTurn(1)]);
            },
        ),
        "Blood Rites" => s(&["{1}{R}, Sacrifice a creature: This enchantment deals 2 damage to any target."], |d, _| {
            let n = activated(d, "{1}{R}", false, vec![Filter::ANY], vec![damage(2, Recipient::Target(0))]);
            d.activated[n].sacrifice_creature = true;
        }),
        "Abraded Bluffs" => s(
            &["This land enters tapped.", "When this land enters, it deals 1 damage to target opponent.", "{T}: Add {R} or {W}."],
            |d, _| {
                d.enters_tapped = true;
                on(d, When::Enters, vec![OPPONENT], vec![damage(1, Recipient::Target(0))]);
                d.mana = Some(ManaSource::of(&[Color::Red, Color::White]));
            },
        ),
        "Rix Maadi, Dungeon Palace" => s(
            &["{T}: Add {C}.", "{1}{B}{R}, {T}: Each player discards a card. Activate only as a sorcery."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                // APNAP (CR 101.4), as Rankle's.
                let effects = vec![
                    Effect::Discard { who: Who::ActivePlayer, n: 1 },
                    Effect::Discard { who: Who::NonActivePlayers, n: 1 },
                ];
                let n = activated(d, "{1}{B}{R}", true, vec![], effects);
                d.activated[n].sorcery = true;
            },
        ),
        "Military Intelligence" => s(&["Whenever you attack with two or more creatures, draw a card."], |d, _| {
            on(d, When::YouAttackWithAtLeast(2), vec![], vec![draw(1)]);
        }),
        "Raugrin Crystal" => s(&["{T}: Add {U}, {R}, or {W}.", "Cycling {2}"], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Blue, Color::Red, Color::White]));
            let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
            d.activated[n].from_hand_discard = true;
        }),
        "Kellogg, Dangerous Mind" => s(
            &[
                "Whenever Kellogg attacks, create a Treasure token.",
                "Sacrifice five Treasures: Gain control of target creature for as long as you control Kellogg. Activate only as a sorcery.",
            ],
            |d, t| {
                on(d, When::Attacks, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
                let n = activated(d, "", false, vec![CREATURE], vec![Effect::GainControlWhileSource(0)]);
                d.activated[n].sacrifice_subtype = Some("Treasure");
                d.activated[n].sacrifice_subtype_count = 5;
                d.activated[n].sorcery = true;
            },
        ),
        "Auron, Venerated Guardian" => s(
            &["Shooting Star — Whenever Auron attacks, put a +1/+1 counter on it. When you do, exile target creature defending player controls with power less than Auron's power until Auron leaves the battlefield."],
            |d, _| {
                on(d, When::Attacks, vec![], vec![Effect::CountersSelf { n: 1 }, Effect::Reflexive(1)]);
                let theirs = Filter { mp_that_player: true, power_less_than_source: true, ..OPP_CREATURE };
                on(d, When::Never, vec![theirs], vec![Effect::ExileUntilSourceLeaves(0)]);
            },
        ),
        "Atraxi Warden" => s(
            &["When this creature enters, exile up to one target tapped creature.", "Suspend 5—{1}{W}"],
            |d, _| {
                let tapped = Filter { tapped_only: true, ..CREATURE };
                let ability = up_to(vec![tapped], vec![Effect::Exile(0)]);
                d.triggers.push(Trigger { when: When::Enters, ability });
                suspend(d, 5, "{1}{W}");
            },
        ),
        "Voldaren Pariah" => s(
            &[
                "Sacrifice three other creatures: Transform this creature.",
                "Madness {B}{B}{B}",
                "Back: When this creature transforms into Abolisher of Bloodlines, target opponent sacrifices three creatures of their choice.",
            ],
            |d, _| {
                let n = activated(d, "", false, vec![], vec![Effect::TransformSelf]);
                d.activated[n].sacrifice_n_creatures = 3;
                d.activated[n].lppa_sacrifice_others = true;
                d.mana_ext.madness = Some(ManaCost::parse("{B}{B}{B}").expect("cost"));
                on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
                let b = d.back.as_mut().expect("Abolisher of Bloodlines");
                let three = Effect::SacrificeCreatures { who: Who::TargetPlayer(0), n: 3 };
                on(b, When::TransformsIntoThisFace, vec![OPPONENT], vec![three]);
            },
        ),
        "Pilfered Plans" => s(&["Target player mills two cards. Draw two cards."], |d, _| {
            spell(d, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 2 }, draw(2)]);
        }),
        "Pristine Skywise" => s(
            &["Whenever you cast a noncreature spell, untap this creature. It gains protection from the color of your choice until end of turn."],
            |d, _| {
                let effects = vec![Effect::UntapSelf, Effect::ProtectionChosenColorEot(None)];
                on(d, When::YouCastNoncreature, vec![], effects);
            },
        ),
        "Sisterhood of Karn" => s(
            &[
                "This creature enters with a +1/+1 counter on it.",
                "Paradox — Whenever you cast a spell from anywhere other than your hand, double the number of +1/+1 counters on this creature.",
            ],
            |d, _| {
                d.enters_counters = Some((1, Condition::Always));
                on(d, When::LpPbYouCastNotFromHand, vec![], vec![Effect::DoubleCountersSelf]);
            },
        ),
        // Partner with as Ukkima's (you, in a two-player game); must be blocked as Vinebred Brawler's.
        "Madame Vastra" => s(
            &[
                "Partner with Jenny Flint",
                "Madame Vastra must be blocked if able.",
                "Whenever a creature dealt damage by Madame Vastra this turn dies, create a Clue token and a Food token.",
            ],
            |d, t| {
                may(d, When::Enters, vec![], vec![search(SearchFor::Named(&["Jenny Flint"]), SearchTo::Hand)]);
                on(d, When::Attacks, vec![], vec![Effect::MustBeBlockedThisTurnSelf]);
                d.lp_q.tracks_creatures_damaged = true;
                let tokens = [t.clue, t.food].map(|def| Effect::CreateToken { who: Who::You, def, n: 1 });
                on(d, When::LpQCreatureDealtDamageByThisDies, vec![], tokens.to_vec());
            },
        ),
        "Stromkirk Condemned" => s(
            &["Discard a card: Vampires you control get +1/+1 until end of turn. Activate only once each turn."],
            |d, _| {
                let pump = Effect::PumpYourSubtypeEot { sub: "Vampire", power: 1, toughness: 1 };
                let n = activated(d, "", false, vec![], vec![pump]);
                d.activated[n].discard_cost = true;
                d.activated[n].once_each_turn = true;
            },
        ),
        "Master of Death" => s(
            &[
                "When this creature enters, surveil 2.",
                "At the beginning of your upkeep, if this card is in your graveyard, you may pay 1 life. If you do, return it to your hand.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Surveil { n: 2 }]);
                on(d, When::LpAYourUpkeepInGraveyard, vec![], vec![Effect::MayPayLife(1), Effect::ReturnSelfToHand]);
            },
        ),
        "Crushing Vines" => s(
            &["Choose one —", "\u{2022} Destroy target creature with flying.", "\u{2022} Destroy target artifact."],
            |d, _| {
                let flier = Filter { creature_needs_flying: true, ..CREATURE };
                modes(
                    d,
                    vec![
                        Ability::new(vec![flier], vec![Effect::Destroy(0)]),
                        Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0)]),
                    ],
                );
            },
        ),
        "Quagmire Druid" => s(&["{G}, {T}, Sacrifice a creature: Destroy target enchantment."], |d, _| {
            let enchantment = Filter { players: false, creatures: false, planeswalkers: false, enchantments: true, ..Filter::ANY };
            let n = activated(d, "{G}", true, vec![enchantment], vec![Effect::Destroy(0)]);
            d.activated[n].sacrifice_creature = true;
        }),
        "Sword of the Chosen" => s(&["{T}: Target legendary creature gets +2/+2 until end of turn."], |d, _| {
            let legend = Filter { legendary_only: true, ..CREATURE };
            activated(d, "", true, vec![legend], vec![Effect::Pump { slot: 0, power: 2, toughness: 2 }]);
        }),
        "Beregond of the Guard" => s(
            &["Whenever Beregond or another Human you control enters, creatures you control get +1/+1 and gain vigilance until end of turn."],
            |d, _| {
                for when in [When::Enters, When::AnotherYouControlEntersWithSubtype("Human")] {
                    let effects = vec![
                        Effect::PumpAll { who: Who::You, power: 1, toughness: 1 },
                        Effect::GrantAll { who: Who::You, keywords: Keywords::VIGILANCE },
                    ];
                    on(d, when, vec![], effects);
                }
            },
        ),
        // Level up as Guul Draz Assassin's.
        "Echo Mage" => s(
            &[
                "Level up {1}{U}",
                "LEVEL 2-3",
                "2/4",
                "{U}{U}, {T}: Copy target instant or sorcery spell. You may choose new targets for the copy.",
                "LEVEL 4+",
                "2/5",
                "{U}{U}, {T}: Copy target instant or sorcery spell twice. You may choose new targets for the copies.",
            ],
            |d, _| {
                let n = activated(d, "{1}{U}", false, vec![], vec![Effect::KindCounterSelf(1)]);
                d.activated[n].sorcery = true;
                d.mana_ext.level_pt = [(2, 2, 4), (4, 2, 5)];
                let target = Filter { spell_instant_or_sorcery: true, ..SPELL };
                let n = activated(d, "{U}{U}", true, vec![target], vec![Effect::CopyTargetSpell(0)]);
                d.activated[n].min_kind_counters = 2;
                d.activated[n].lp_v.max_kind_counters = 3;
                let twice = vec![Effect::CopyTargetSpell(0), Effect::CopyTargetSpell(0)];
                let n = activated(d, "{U}{U}", true, vec![target], twice);
                d.activated[n].min_kind_counters = 4;
            },
        ),
        _ => None,
    }
}

/// Every card this module scripts.
pub const W3_D15_SCRIPTED: &[&str] = &[
    "Nebelgast Herald",
    "Here Comes a New Hero!",
    "Super Combo",
    "Soul Snuffers",
    "Omnath, Locus of the Roil",
    "Blade Sliver",
    "Goliath Truck",
    "Capricious Sliver",
    "Blood Rites",
    "Abraded Bluffs",
    "Rix Maadi, Dungeon Palace",
    "Military Intelligence",
    "Raugrin Crystal",
    "Kellogg, Dangerous Mind",
    "Auron, Venerated Guardian",
    "Atraxi Warden",
    "Voldaren Pariah",
    "Pilfered Plans",
    "Pristine Skywise",
    "Sisterhood of Karn",
    "Madame Vastra",
    "Stromkirk Condemned",
    "Master of Death",
    "Crushing Vines",
    "Quagmire Druid",
    "Sword of the Chosen",
    "Beregond of the Guard",
    "Echo Mage",
];
