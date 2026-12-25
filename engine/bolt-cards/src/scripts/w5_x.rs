//! Cards push 5, lane X: the next most-used Commander cards (pool round 4), card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_x.rs.
#![allow(unused_imports)]

use super::*;

fn pump(slot: u8, power: i32, toughness: i32) -> Effect {
    Effect::Pump {
        slot,
        power,
        toughness,
    }
}

fn grant(slot: u8, keywords: Keywords) -> Effect {
    Effect::Grant { slot, keywords }
}

/// A static on `scope` granting `power`/`toughness` and `keywords`, as Anthem of Champions'.
fn anthem(d: &mut CardDef, scope: Scope, power: i32, toughness: i32, keywords: Keywords) {
    d.statics.push(Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope,
        your_turn_only: false,
        condition: None,
        power,
        toughness,
        keywords,
        set_colors: None,
        becomes_land: false,
    });
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Tooth and Nail's search, for enchantments ("reveal" isn't modelled).
        "Plea for Guidance" => s(
            &["Search your library for up to two enchantment cards, reveal them, put them into your hand, then shuffle."],
            |d, _| {
                let find = Effect::Search { what: SearchFor::Enchantment, to: SearchTo::Hand, n: 2, kicked_n: None };
                spell(d, vec![], vec![find]);
            },
        ),
        // As Bite Down: the two slots can't overlap (yours / not yours).
        "Hard-Hitting Question" => s(
            &["Target creature you control deals damage equal to its power to target creature or planeswalker you don't control."],
            |d, _| {
                let theirs = Filter { players: false, ..Filter::ANY }.controlled_by(Controller::Opponent);
                spell(d, vec![YOUR_CREATURE, theirs], vec![Effect::Bite { from: 0, to: 1 }])
            },
        ),
        // As Beregond of the Guard; Appa is an Ally himself.
        "Appa, the Vigilant" => s(
            &["Whenever Appa or another Ally you control enters, creatures you control get +1/+1 and gain flying and vigilance until end of turn."],
            |d, _| {
                let effects = vec![
                    Effect::PumpAll { who: Who::You, power: 1, toughness: 1 },
                    Effect::GrantAll { who: Who::You, keywords: Keywords::FLYING.with(Keywords::VIGILANCE) },
                ];
                on(d, When::SubtypeYouControlEnters("Ally"), vec![], effects);
            },
        ),
        "Myr Scrapling" => s(&["Sacrifice this creature: Put a +1/+1 counter on target creature."], |d, _| {
            let n = activated(d, "", false, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
            d.activated[n].sacrifice_self = true;
        }),
        // As Suplex.
        "Agate Assault" => s(
            &[
                "Choose one —",
                "• Agate Assault deals 4 damage to target creature. If that creature would die this turn, exile it instead.",
                "• Exile target artifact.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE], vec![Effect::ExileIfDiesThisTurn(0), damage(4, Recipient::Target(0))]),
                        Ability::new(vec![ARTIFACT], vec![Effect::Exile(0)]),
                    ],
                );
            },
        ),
        "Antagonize" => s(&["Target creature gets +4/+3 until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![pump(0, 4, 3)]);
        }),
        "Jace's Ingenuity" => s(&["Draw three cards."], |d, _| spell(d, vec![], vec![draw(3)])),
        "Mind Sculpt" => s(&["Target opponent mills seven cards."], |d, _| {
            let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
            spell(d, vec![opponent], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 7 }]);
        }),
        "Gaea's Anthem" => s(&["Creatures you control get +1/+1."], |d, _| {
            anthem(d, Scope::YourCreatures, 1, 1, Keywords::NONE);
        }),
        // As Cybernetic Specialist's, without the tap.
        "Tomb Trawler" => s(&["{2}: Put target card from your graveyard on the bottom of your library."], |d, _| {
            activated(d, "{2}", false, vec![graveyard_cards(false, Controller::You)], vec![Effect::ToLibrary(0, false)]);
        }),
        "Spider-Man, Peter Parker" => s(
            &["Whenever you gain life, put a +1/+1 counter on target creature you control. It gains indestructible until end of turn."],
            |d, _| {
                let effects = vec![Effect::Counters { slot: 0, n: 1 }, grant(0, Keywords::INDESTRUCTIBLE)];
                on(d, When::YouGainLife, vec![YOUR_CREATURE], effects);
            },
        ),
        "Scale of Chiss-Goria" => s(
            &["Affinity for artifacts", "{T}: Target creature gets +0/+1 until end of turn."],
            |d, _| {
                d.reduction = Some(Reduction::PerArtifactYouControl);
                activated(d, "", true, vec![CREATURE], vec![pump(0, 0, 1)]);
            },
        ),
        // Sun Titan's attack half, for creature cards.
        "Bishop of Rebirth" => s(
            &["Whenever this creature attacks, you may return target creature card with mana value 3 or less from your graveyard to the battlefield."],
            |d, _| {
                let card = Filter { max_mana_value: Some(3), ..graveyard_cards(true, Controller::You) };
                may(d, When::Attacks, vec![card], vec![Effect::Reanimate(0)]);
            },
        ),
        "Charge Through" => s(&["Target creature gains trample until end of turn.", "Draw a card."], |d, _| {
            spell(d, vec![CREATURE], vec![grant(0, Keywords::TRAMPLE), draw(1)]);
        }),
        // Changeling as Chomping Changeling's; the pump as Undulating Witness's.
        "Mistwalker" => s(&["Changeling", "{1}{U}: This creature gets +1/-1 until end of turn."], |d, _| {
            d.changeling = true;
            activated(d, "{1}{U}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: -1 }]);
        }),
        // As Blade Splicer: it isn't a Golem, so "other" Golems are all of them.
        "Sensor Splicer" => s(
            &[
                "When this creature enters, create a 3/3 colorless Phyrexian Golem artifact creature token.",
                "Golem creatures you control have vigilance.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.golem, n: 1 }]);
                static_on(d, Scope::OtherYourSubtype("Golem"), false, Keywords::VIGILANCE);
            },
        ),
        "Momo, Rambunctious Rascal" => s(
            &["When Momo enters, he deals 4 damage to target tapped creature an opponent controls."],
            |d, _| {
                let tapped = Filter { tapped_only: true, ..OPP_CREATURE };
                on(d, When::Enters, vec![tapped], vec![damage(4, Recipient::Target(0))]);
            },
        ),
        "Serra's Guardian" => s(&["Other creatures you control have vigilance."], |d, _| {
            static_on(d, Scope::OtherYourCreatures, false, Keywords::VIGILANCE);
        }),
        "Phantom Ninja" => s(&["This creature can't be blocked."], |d, _| {
            static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
        }),
        "Storm Fleet Sprinter" => s(&["This creature can't be blocked."], |d, _| {
            static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
        }),
        "Titanic Growth" => s(&["Target creature gets +4/+4 until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![pump(0, 4, 4)]);
        }),
        "Rage Reflection" => s(&["Creatures you control have double strike."], |d, _| {
            static_on(d, Scope::YourCreatures, false, Keywords::DOUBLE_STRIKE);
        }),
        "Mighty Leap" => s(&["Target creature gets +2/+2 and gains flying until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![pump(0, 2, 2), grant(0, Keywords::FLYING)]);
        }),
        "Uncaged Fury" => s(&["Target creature gets +1/+1 and gains double strike until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![pump(0, 1, 1), grant(0, Keywords::DOUBLE_STRIKE)]);
        }),
        "Moaning Wall" => s(&["Cycling {2}"], |d, _| {
            let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
            d.activated[n].from_hand_discard = true;
        }),
        "Unruly Mob" => s(&["Whenever another creature you control dies, put a +1/+1 counter on this creature."], |d, _| {
            on(d, When::AnotherCreatureYouControlDies, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        // Entwined as Tooth and Nail: each "target" is its own word, so both may be the same permanent.
        "Dream's Grip" => s(
            &["Choose one —", "• Tap target permanent.", "• Untap target permanent.", "Entwine {1}"],
            |d, _| {
                let permanent = Filter { players: false, any_permanent: true, ..Filter::ANY };
                modes(
                    d,
                    vec![
                        Ability::new(vec![permanent], vec![Effect::Tap(0)]),
                        Ability::new(vec![permanent], vec![Effect::UntapTarget(0)]),
                        Ability::new(vec![permanent, permanent], vec![Effect::Tap(0), Effect::UntapTarget(1)]),
                    ],
                );
                d.entwine = ManaCost::parse("{1}");
            },
        ),
        "Scour All Possibilities" => s(&["Scry 2, then draw a card.", "Flashback {4}{U}"], |d, _| {
            spell(d, vec![], vec![Effect::Scry { n: 2 }, draw(1)]);
            d.flashback = ManaCost::parse("{4}{U}");
        }),
        // Crew as Turtle Blimp's.
        "High-Speed Hoverbike" => s(&["When this Vehicle enters, tap up to one target creature.", "Crew 1"], |d, _| {
            d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![CREATURE], vec![Effect::Tap(0)]) });
            let i = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
            d.activated[i].crew = 1;
        }),
        // As Relentless Dead's pay-then-return.
        "Tenacious Dead" => s(
            &["When this creature dies, you may pay {1}{B}. If you do, return it to the battlefield tapped under its owner's control."],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{1}{B}").expect("cost"));
                on(d, When::Dies, vec![], vec![pay, Effect::ReturnSelfTapped]);
            },
        ),
        // The return as Eternal Dragon's.
        "Gutterbones" => s(
            &[
                "This creature enters tapped.",
                "{1}{B}: Return this card from your graveyard to your hand. Activate only during your turn and only if an opponent lost life this turn.",
            ],
            |d, _| {
                d.enters_tapped = true;
                let n = activated(d, "{1}{B}", false, vec![], vec![Effect::ReturnSelfToHand]);
                d.activated[n].from_graveyard = true;
                let only = Condition::Both(Box::new(Condition::YourTurn), Box::new(Condition::OpponentLostLifeThisTurn));
                d.activated[n].lpa_only_if = Some(only);
            },
        ),
        // As Force of Negation's counter, any spell.
        "Assert Authority" => s(
            &[
                "Affinity for artifacts",
                "Counter target spell. If that spell is countered this way, exile it instead of putting it into its owner's graveyard.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::PerArtifactYouControl);
                spell(d, vec![SPELL], vec![Effect::CounterExile(0)]);
            },
        ),
        // Suspend as Rift Sower's.
        "Shivan Meteor" => s(&["Shivan Meteor deals 13 damage to target creature.", "Suspend 2—{1}{R}{R}"], |d, _| {
            spell(d, vec![CREATURE], vec![damage(13, Recipient::Target(0))]);
            let n = activated(d, "{1}{R}{R}", false, vec![], vec![Effect::SuspendSource(2)]);
            d.activated[n].plot = true;
            d.activated[n].sorcery = true;
        }),
        "Cunning Sparkmage" => s(&["{T}: This creature deals 1 damage to any target."], |d, _| {
            activated(d, "", true, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
        }),
        "Ravenous Rats" => s(&["When this creature enters, target opponent discards a card."], |d, _| {
            let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
            on(d, When::Enters, vec![opponent], vec![Effect::Discard { who: Who::TargetPlayer(0), n: 1 }]);
        }),
        "Chronomaton" => s(&["{1}, {T}: Put a +1/+1 counter on this creature."], |d, _| {
            activated(d, "{1}", true, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        "Aura Blast" => s(&["Destroy target enchantment.", "Draw a card."], |d, _| {
            let enchantment = Filter { players: false, creatures: false, planeswalkers: false, enchantments: true, ..Filter::ANY };
            spell(d, vec![enchantment], vec![Effect::Destroy(0), draw(1)]);
        }),
        "Leonin Scimitar" => s(&["Equipped creature gets +1/+1.", "Equip {1}"], |d, _| {
            attached(d, false, 1, 1, Keywords::NONE);
            equip(d, "{1}");
        }),
        "Darksteel Axe" => s(&["Equipped creature gets +2/+0.", "Equip {2}"], |d, _| {
            attached(d, false, 2, 0, Keywords::NONE);
            equip(d, "{2}");
        }),
        "Ritual of Rejuvenation" => s(&["You gain 4 life.", "Draw a card."], |d, _| {
            spell(d, vec![], vec![Effect::GainLife { who: Who::You, n: 4 }, draw(1)]);
        }),
        "Arcane Encyclopedia" => s(&["{3}, {T}: Draw a card."], |d, _| {
            activated(d, "{3}", true, vec![], vec![draw(1)]);
        }),
        "Fountain of Renewal" => s(
            &["At the beginning of your upkeep, you gain 1 life.", "{3}, Sacrifice this artifact: Draw a card."],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
                let n = activated(d, "{3}", false, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Infectious Horror" => s(&["Whenever this creature attacks, each opponent loses 2 life."], |d, _| {
            on(d, When::Attacks, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 2 }]);
        }),
        "Elvish Doomsayer" => s(&["When this creature dies, each opponent discards a card."], |d, _| {
            on(d, When::Dies, vec![], vec![Effect::Discard { who: Who::EachOpponent, n: 1 }]);
        }),
        _ => None,
    }
}

pub const W5_X_SCRIPTED: &[&str] = &[
    "Plea for Guidance",
    "Hard-Hitting Question",
    "Appa, the Vigilant",
    "Myr Scrapling",
    "Agate Assault",
    "Antagonize",
    "Jace's Ingenuity",
    "Mind Sculpt",
    "Gaea's Anthem",
    "Tomb Trawler",
    "Spider-Man, Peter Parker",
    "Scale of Chiss-Goria",
    "Bishop of Rebirth",
    "Charge Through",
    "Mistwalker",
    "Sensor Splicer",
    "Momo, Rambunctious Rascal",
    "Serra's Guardian",
    "Phantom Ninja",
    "Storm Fleet Sprinter",
    "Titanic Growth",
    "Rage Reflection",
    "Mighty Leap",
    "Uncaged Fury",
    "Moaning Wall",
    "Unruly Mob",
    "Dream's Grip",
    "Scour All Possibilities",
    "High-Speed Hoverbike",
    "Tenacious Dead",
    "Gutterbones",
    "Assert Authority",
    "Shivan Meteor",
    "Cunning Sparkmage",
    "Ravenous Rats",
    "Chronomaton",
    "Aura Blast",
    "Leonin Scimitar",
    "Darksteel Axe",
    "Ritual of Rejuvenation",
    "Arcane Encyclopedia",
    "Fountain of Renewal",
    "Infectious Horror",
    "Elvish Doomsayer",
];
