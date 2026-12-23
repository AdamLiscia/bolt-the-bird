//! Cards push 3, desktop lane D11: NL precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_d11.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpPbEffect, LpPdSlot, LpUEffect, MpPcRole};

/// "target land": anyone's.
const LAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    lands: true,
    ..Filter::ANY
};

fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

/// "X target ...": a slot per possible target, exactly X of them filled (as Entreat the Dead).
fn x_targets(f: Filter, effects: Vec<Effect>) -> Ability {
    let mut a = Ability::new(vec![f; 20], effects);
    a.min_targets = Some(0);
    a.targets_exactly_x = true;
    a
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Spawning Bed" => s(
            &[
                "{T}: Add {C}.",
                "{6}, {T}, Sacrifice this land: Create three 1/1 colorless Eldrazi Scion creature tokens. They have \"Sacrifice this token: Add {C}.\"",
            ],
            |d, t| {
                colorless(d);
                let n = activated(d, "{6}", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.eldrazi_scion, n: 3 }]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Ageless Entity" => s(&["Whenever you gain life, put that many +1/+1 counters on this creature."], |d, _| {
            on(d, When::YouGainLife, vec![], vec![Effect::CountersSelfAmount]);
        }),
        "Meeting of Minds" => s(&["Convoke", "Draw two cards."], |d, _| {
            d.mana_ext.convoke = true;
            spell(d, vec![], vec![draw(2)]);
        }),
        "Memorial to War" => s(
            &["This land enters tapped.", "{T}: Add {R}.", "{4}{R}, {T}, Sacrifice this land: Destroy target land."],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Red]));
                let n = activated(d, "{4}{R}", true, vec![LAND], vec![Effect::Destroy(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // As Mind Flayer, an artifact instead.
        "Master Thief" => s(
            &["When this creature enters, gain control of target artifact for as long as you control this creature."],
            |d, _| on(d, When::Enters, vec![ARTIFACT], vec![Effect::GainControlWhileSource(0)]),
        ),
        // Power and toughness as Barrowgoyf's, myriad as Goldlust Triad's.
        "Polygoyf" => s(
            &[
                "Trample, myriad",
                "Polygoyf's power is equal to the number of card types among cards in all graveyards and its toughness is equal to that number plus 1.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::TRAMPLE);
                d.mana_ext.myriad = 1;
                d.toughness = 1; // "*/1+*" (the loader reads "1+*" as 0)
                d.gr_pd.pt_card_types_in_graveyards = true;
            },
        ),
        // "Raid (the Fridge) —" with the parentheses stripped. "Partner—Character select" is deck
        // building only (CR 702.124), as Nardole's "Doctor's companion".
        "Michelangelo, the Heart" => s(
            &[
                "Raid  — At the beginning of your second main phase, if you attacked this turn, put a +1/+1 counter on target creature and create a Food token.",
                "Partner—Character select",
            ],
            |d, t| {
                let food = Effect::CreateToken { who: Who::You, def: t.food, n: 1 };
                let effects = vec![Effect::Counters { slot: 0, n: 1 }, food];
                conditional(d, When::W4cBugs14SecondMainYourTurn, Condition::Attacked, vec![CREATURE], effects);
            },
        ),
        "Invigorating Hot Spring" => s(
            &[
                "This enchantment enters with four +1/+1 counters on it.",
                "Modified creatures you control have haste.",
                "Remove a +1/+1 counter from this enchantment: Put a +1/+1 counter on target creature you control. Activate only as a sorcery and only once each turn.",
            ],
            |d, _| {
                d.enters_counters = Some((4, Condition::Always));
                static_on(d, Scope::LpHModifiedYourCreatures, false, Keywords::HASTE);
                let n = activated(d, "", false, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                d.activated[n].remove_plus_counters = 1;
                d.activated[n].sorcery = true;
                d.activated[n].once_each_turn = true;
            },
        ),
        "Fields of Strife" => s(
            &["This land enters tapped.", "{T}: Add {R} or {W}.", "{2}{R}{W}, {T}: Surveil 1."],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Red, Color::White]));
                activated(d, "{2}{R}{W}", true, vec![], vec![Effect::Surveil { n: 1 }]);
            },
        ),
        "Memory Worm" => s(
            &["Paradox — Whenever you cast a spell from anywhere other than your hand, this creature deals 2 damage to target player. That player discards a card, then draws a card. Put a +1/+1 counter on this creature."],
            |d, _| {
                let that = Who::TargetPlayer(0);
                let effects = vec![
                    damage(2, Recipient::Target(0)),
                    Effect::Discard { who: that, n: 1 },
                    Effect::Draw { who: that, n: 1 },
                    Effect::CountersSelf { n: 1 },
                ];
                on(d, When::LpPbYouCastNotFromHand, vec![Filter::PLAYER], effects);
            },
        ),
        // Each target slot as Entreat the Dead's, the granted trigger as Herd Heirloom's.
        "Open into Wonder" => s(
            &["X target creatures can't be blocked this turn. Until end of turn, those creatures gain \"Whenever this creature deals combat damage to a player, draw a card.\""],
            |d, _| {
                on(d, When::Never, vec![], vec![draw(1)]);
                let effects = (0..20)
                    .flat_map(|slot| {
                        [
                            Effect::Grant { slot, keywords: Keywords::UNBLOCKABLE },
                            Effect::GrantCombatDamageTrigger { slot, trigger: 0 },
                        ]
                    })
                    .collect();
                d.spell = Some(x_targets(CREATURE, effects));
            },
        ),
        "Anafenza, Kin-Tree Spirit" => s(&["Whenever another nontoken creature you control enters, bolster 1."], |d, _| {
            on(d, When::AnotherNontokenCreatureYouControlEnters, vec![], vec![Effect::LaneLpU(LpUEffect::Bolster(1))]);
        }),
        "Supreme Phantom" => s(&["Other Spirits you control get +1/+1."], |d, _| lord(d, "Spirit")),
        "Moira, Urborg Haunt" => s(
            &["Whenever Moira deals combat damage to a player, return to the battlefield target creature card in your graveyard that was put there from the battlefield this turn."],
            |d, _| {
                let died = Filter { from_battlefield_this_turn: true, ..graveyard_cards(true, Controller::You) };
                on(d, When::DealsCombatDamageToPlayer, vec![died], vec![Effect::Reanimate(0)]);
            },
        ),
        // As Faerie Conclave.
        "Celestial Colonnade" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {W} or {U}.",
                "{3}{W}{U}: Until end of turn, this land becomes a 4/4 white and blue Elemental creature with flying and vigilance. It's still a land.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::White, Color::Blue]));
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 4,
                    toughness: 4,
                    subtypes: &["Elemental"],
                    keywords: Keywords::FLYING.with(Keywords::VIGILANCE),
                    colors: Some([true, true, false, false, false]),
                    artifact: false,
                    all_creature_types: false,
                };
                activated(d, "{3}{W}{U}", false, vec![], vec![animate]);
            },
        ),
        // Ravenous as Jacked Rabbit's.
        "Mawloc" => s(
            &[
                "Ravenous",
                "Terror from the Deep — When this creature enters, it fights up to one target creature an opponent controls. If that creature would die this turn, exile it instead.",
            ],
            |d, _| {
                d.enters_with_x_counters = true;
                conditional(d, When::Enters, Condition::XAtLeast(5), vec![], vec![draw(1)]);
                // Deaths wait for the whole ability, so the replacement can be set up first.
                let effects = vec![Effect::ExileIfDiesThisTurn(0), Effect::Fight(0)];
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![OPP_CREATURE], effects) });
            },
        ),
        // As Flayer of Loyalties, one creature per opponent.
        "Hideous Taskmaster" => s(
            &[
                "Devoid",
                "When you cast this spell, for each opponent, gain control of up to one target creature that player controls until end of turn. Untap those creatures. They gain trample, haste, and annihilator 1 until end of turn.",
                "Trample, haste, annihilator 1",
            ],
            |d, _| {
                d.colors = [false; 5];
                d.keywords = d.keywords.with(Keywords::TRAMPLE).with(Keywords::HASTE);
                d.mp_pc.role = MpPcRole::ThatPlayer; // annihilator's defending player
                let k = Keywords::TRAMPLE.with(Keywords::HASTE);
                let mut effects = per_slot(OPP_CREATURE, Effect::GainControlUntilEot);
                effects.extend(per_slot(OPP_CREATURE, Effect::UntapTarget));
                effects.extend(per_slot(OPP_CREATURE, |slot| Effect::Grant { slot, keywords: k }));
                // Trigger 1, below: annihilator 1 for each stolen creature this turn.
                effects.extend(per_slot(OPP_CREATURE, |slot| Effect::GrantAttackTrigger { slot, trigger: 1 }));
                let ability = up_to(per_player(OPP_CREATURE, LpPdSlot::EachUpTo), effects);
                d.triggers.push(Trigger { when: When::CastThisSpell, ability });
                on(d, When::Attacks, vec![], vec![Effect::SacrificePermanents { who: Who::EachOpponent, n: 1 }]);
            },
        ),
        // As Marrow-Gnawer's "All Rats have fear".
        "Crystalline Sliver" => s(&["All Slivers have shroud."], |d, _| {
            static_on(d, Scope::LpJSubtypeCreatures("Sliver"), false, Keywords::SHROUD);
        }),
        // As Brainstorm.
        "Riverwise Augur" => s(
            &["When this creature enters, draw three cards, then put two cards from your hand on top of your library in any order."],
            |d, _| on(d, When::Enters, vec![], vec![Effect::DrawThenPutBack { draw: 3, back: 2 }]),
        ),
        "Hunted Troll" => s(
            &[
                "When this creature enters, target opponent creates four 1/1 blue Faerie creature tokens with flying.",
                "{G}: Regenerate this creature.",
            ],
            |d, t| {
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let faeries = Effect::CreateToken { who: Who::TargetPlayer(0), def: t.grown("faerie_1_1_blue_flying"), n: 4 };
                on(d, When::Enters, vec![opponent], vec![faeries]);
                activated(d, "{G}", false, vec![], vec![Effect::RegenerateSelf]);
            },
        ),
        "Nissa, Leyline Tamer" => s(
            &["Landfall — Whenever a land you control enters, draw a card. Then if this is the first time this ability has resolved this turn, reveal cards from the top of your library until you reveal a creature card. Put that card onto the battlefield and the rest on the bottom of your library in a random order."],
            |d, _| {
                let effects = vec![
                    draw(1),
                    Effect::StopUnlessNthResolutionThisTurn(1),
                    Effect::RevealUntilCreatureOntoBattlefield,
                ];
                on(d, When::LandYouControlEnters, vec![], effects);
            },
        ),
        "Endless Obedience" => s(
            &["Convoke", "Put target creature card from a graveyard onto the battlefield under your control."],
            |d, _| {
                d.mana_ext.convoke = true;
                spell(d, vec![graveyard_cards(true, Controller::Any)], vec![Effect::Reanimate(0)]);
            },
        ),
        // As Entreat the Dead, outlaws only.
        "Back in Town" => s(&["Return X target outlaw creature cards from your graveyard to the battlefield."], |d, _| {
            let outlaw = Filter {
                subtypes_any: &["Assassin", "Mercenary", "Pirate", "Rogue", "Warlock"],
                ..graveyard_cards(true, Controller::You)
            };
            d.spell = Some(x_targets(outlaw, (0..20).map(Effect::Reanimate).collect()));
        }),
        "Strength Bobblehead" => s(
            &[
                "{T}: Add one mana of any color.",
                "{3}, {T}: Put X +1/+1 counters on target creature, where X is the number of Bobbleheads you control. Activate only as a sorcery.",
            ],
            |d, _| {
                const COUNTERS: &Effect = &Effect::Counters { slot: 0, n: 0 };
                d.mana = Some(ManaSource::of(&Color::ALL));
                let per = LpPbEffect::PerSubtypeYouControl { sub: "Bobblehead", mult: 1, e: COUNTERS };
                let n = activated(d, "{3}", true, vec![CREATURE], vec![Effect::LaneLpPb(per)]);
                d.activated[n].sorcery = true;
            },
        ),
        _ => None,
    }
}

pub const W3_D11_SCRIPTED: &[&str] = &[
    "Spawning Bed",
    "Ageless Entity",
    "Meeting of Minds",
    "Memorial to War",
    "Master Thief",
    "Polygoyf",
    "Michelangelo, the Heart",
    "Invigorating Hot Spring",
    "Fields of Strife",
    "Memory Worm",
    "Open into Wonder",
    "Anafenza, Kin-Tree Spirit",
    "Supreme Phantom",
    "Moira, Urborg Haunt",
    "Celestial Colonnade",
    "Mawloc",
    "Hideous Taskmaster",
    "Crystalline Sliver",
    "Riverwise Augur",
    "Hunted Troll",
    "Nissa, Leyline Tamer",
    "Endless Obedience",
    "Back in Town",
    "Strength Bobblehead",
];
