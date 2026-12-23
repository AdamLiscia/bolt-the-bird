//! Push 4, engine lane P11: cards that need the composable target restrictions of
//! `Filter::w4c_p11` (bolt-core game/w4c_p11.rs). Card text: assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_p11.rs.

use super::*;
use bolt_core::W4cP11Check as C;
use bolt_core::W4cP11Effect;

/// Any permanent, lands included.
const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};
/// Any nonland permanent.
const NONLAND: Filter = Filter {
    any_permanent: false,
    nonland_permanents: true,
    ..PERMANENT
};

/// `f`, with these restrictions too.
const fn also(f: Filter, checks: &'static [C]) -> Filter {
    Filter { w4c_p11: checks, ..f }
}

const YOUR_ARTIFACT_OR_ENCHANTMENT_CARD: Filter = also(
    graveyard_cards(false, Controller::You),
    &[C::AnyOf(&[C::Artifact, C::Enchantment])],
);

fn colorless_mana(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

/// "Any number of target creatures": more slots than creatures a real game has on the battlefield.
const ANY_NUMBER: u8 = 100;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // The mode is chosen as it's activated (CR 700.2): one ability per mode, as Cankerbloom.
        "Goblin Cratermaker" => s(
            &[
                "{1}, Sacrifice this creature: Choose one —",
                "• This creature deals 2 damage to target creature.",
                "• Destroy target colorless nonland permanent.",
            ],
            |d, _| {
                for (target, effect) in [
                    (CREATURE, damage(2, Recipient::Target(0))),
                    (also(NONLAND, &[C::Colorless]), Effect::Destroy(0)),
                ] {
                    let n = activated(d, "{1}", false, vec![target], vec![effect]);
                    d.activated[n].sacrifice_self = true;
                }
            },
        ),
        // As Midgar, City of Mako.
        "Ishgard, the Holy See // Faith & Grief" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {W}.",
                "Omen: Return up to two target artifact and/or enchantment cards from your graveyard to your hand.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::White]));
                omen(
                    d,
                    up_to(
                        vec![YOUR_ARTIFACT_OR_ENCHANTMENT_CARD; 2],
                        vec![Effect::Bounce(0), Effect::Bounce(1)],
                    ),
                );
                d.adventure = true;
            },
        ),
        "Secret Tunnel" => s(
            &[
                "This land can't be blocked.",
                "{T}: Add {C}.",
                "{4}, {T}: Two target creatures you control that share a creature type can't be blocked this turn.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
                colorless_mana(d);
                let slip = |slot| Effect::Grant { slot, keywords: Keywords::UNBLOCKABLE };
                let kin = also(YOUR_CREATURE, &[C::SharesCreatureType]);
                activated(d, "{4}", true, vec![kin; 2], vec![slip(0), slip(1)]);
            },
        ),
        "Archenemy's Charm" => s(
            &[
                "Choose one —",
                "• Exile target creature or planeswalker.",
                "• Return one or two target creature and/or planeswalker cards from your graveyard to your hand.",
                "• Put two +1/+1 counters on target creature you control. It gains lifelink until end of turn.",
            ],
            |d, _| {
                let card = also(
                    graveyard_cards(false, Controller::You),
                    &[C::AnyOf(&[C::Creature, C::Planeswalker])],
                );
                let mut back = up_to(vec![card; 2], vec![Effect::Bounce(0), Effect::Bounce(1)]);
                back.min_targets = Some(1);
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE_OR_PLANESWALKER], vec![Effect::Exile(0)]),
                        back,
                        Ability::new(
                            vec![YOUR_CREATURE],
                            vec![
                                Effect::Counters { slot: 0, n: 2 },
                                Effect::Grant { slot: 0, keywords: Keywords::LIFELINK },
                            ],
                        ),
                    ],
                );
            },
        ),
        "Destroy Evil" => s(
            &[
                "Choose one —",
                "• Destroy target creature with toughness 4 or greater.",
                "• Destroy target enchantment.",
            ],
            |d, _| {
                let enchantment = Filter { enchantments: true, any_permanent: false, ..PERMANENT };
                modes(
                    d,
                    vec![
                        Ability::new(vec![also(CREATURE, &[C::ToughnessAtLeast(4)])], vec![Effect::Destroy(0)]),
                        Ability::new(vec![enchantment], vec![Effect::Destroy(0)]),
                    ],
                );
            },
        ),
        "Hanna, Ship's Navigator" => s(
            &["{1}{W}{U}, {T}: Return target artifact or enchantment card from your graveyard to your hand."],
            |d, _| {
                activated(d, "{1}{W}{U}", true, vec![YOUR_ARTIFACT_OR_ENCHANTMENT_CARD], vec![Effect::Bounce(0)]);
            },
        ),
        "Hidden Hideout" => s(
            &[
                "This land enters tapped.",
                "{T}: Add one mana of any color in your commander's color identity.",
                "{2}, {T}: Target creature you control with a counter on it gains lifelink until end of turn.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana_commander_identity = true;
                let lifelink = Effect::Grant { slot: 0, keywords: Keywords::LIFELINK };
                activated(d, "{2}", true, vec![also(YOUR_CREATURE, &[C::HasCounter])], vec![lifelink]);
            },
        ),
        "Hammerhead Tyrant" => s(
            &[
                "Whenever you cast a spell, return up to one target nonland permanent an opponent controls with mana value less than or equal to that spell's mana value to its owner's hand.",
            ],
            |d, _| {
                d.triggers.push(Trigger {
                    when: When::YouCast,
                    ability: up_to(vec![also(OPP_NONLAND, &[C::ManaValueAtMostAmount])], vec![Effect::Bounce(0)]),
                });
            },
        ),
        "Ruins of Oran-Rief" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {C}.",
                "{T}: Put a +1/+1 counter on target colorless creature that entered this turn.",
            ],
            |d, _| {
                d.enters_tapped = true;
                colorless_mana(d);
                let fresh = also(CREATURE, &[C::Colorless, C::EnteredThisTurn]);
                activated(d, "", true, vec![fresh], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        "Quandrix Command" => s(
            &[
                "Choose two —",
                "• Return target creature or planeswalker to its owner's hand.",
                "• Counter target artifact or enchantment spell.",
                "• Put two +1/+1 counters on target creature.",
                "• Target player shuffles up to three target cards from their graveyard into their library.",
            ],
            |d, _| {
                // The two modes chosen, as one mode for each pair (CR 700.2), as Prismari Command. The
                // last mode's cards come last, so they can be left out.
                let part = |i: usize, slot: u8| match i {
                    0 => (CREATURE_OR_PLANESWALKER, Effect::Bounce(slot)),
                    1 => (also(SPELL, &[C::AnyOf(&[C::Artifact, C::Enchantment])]), Effect::Counter(slot)),
                    2 => (CREATURE, Effect::Counters { slot, n: 2 }),
                    _ => (
                        Filter::PLAYER,
                        Effect::LaneW4cP11(W4cP11Effect::ShuffleTargetsIntoLibrary { player: slot, first: slot + 1, n: 3 }),
                    ),
                };
                let mut pairs = Vec::new();
                for i in 0..4 {
                    for j in i + 1..4 {
                        let ((fa, ea), (fb, eb)) = (part(i, 0), part(j, 1));
                        let mut pair = Ability::new(vec![fa, fb], vec![ea, eb]);
                        if j == 3 {
                            let theirs = also(graveyard_cards(false, Controller::Any), &[C::GraveyardOf(1)]);
                            pair.targets.extend([theirs; 3]);
                            pair.min_targets = Some(2);
                        }
                        pairs.push(pair);
                    }
                }
                modes(d, pairs);
            },
        ),
        "Reconstruct History" => s(
            &[
                "Return up to one target artifact card, up to one target enchantment card, up to one target instant card, up to one target sorcery card, and up to one target planeswalker card from your graveyard to your hand.",
                "Exile Reconstruct History.",
            ],
            |d, _| {
                // One word with a slot per role, so any role can be left out. A card chosen for two of
                // them (an artifact enchantment) would only be returned once anyway.
                let card = also(
                    graveyard_cards(false, Controller::You),
                    &[C::DistinctRoles(&[
                        C::Artifact,
                        C::Enchantment,
                        C::Instant,
                        C::Sorcery,
                        C::Planeswalker,
                    ])],
                );
                let mut effects: Vec<Effect> = (0..5).map(Effect::Bounce).collect();
                effects.push(Effect::ExileSourceSpell);
                d.spell = Some(up_to(vec![card; 5], effects));
            },
        ),
        "V.A.T.S." => s(
            &[
                "Split second",
                "Choose any number of target creatures with equal toughness. Destroy the chosen creatures.",
            ],
            |d, _| {
                d.split_second = true;
                let equal = also(CREATURE, &[C::EqualToughness]);
                d.spell = Some(up_to(
                    vec![equal; ANY_NUMBER as usize],
                    (0..ANY_NUMBER).map(Effect::Destroy).collect(),
                ));
            },
        ),
        "Hope of Ghirapur" => s(
            &["Sacrifice Hope of Ghirapur: Until your next turn, target player who was dealt combat damage by Hope of Ghirapur this turn can't cast noncreature spells."],
            |d, _| {
                let hit = also(Filter::PLAYER, &[C::DealtCombatDamageBySource]);
                let lock = Effect::LaneW4cP11(W4cP11Effect::CantCastNoncreatureUntilYourNextTurn { player: 0 });
                let n = activated(d, "", false, vec![hit], vec![lock]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Sorceress's Schemes" => s(
            &[
                "Return target instant or sorcery card from your graveyard or exiled card with flashback you own to your hand. Add {R}.",
                "Flashback {4}{R}",
            ],
            |d, _| {
                let card = Filter {
                    instant_or_sorcery: true,
                    ..also(
                        graveyard_cards(false, Controller::You),
                        &[C::OrExiled(&[C::Flashback, C::OwnedByYou])],
                    )
                };
                spell(d, vec![card], vec![Effect::Bounce(0), Effect::AddMana { color: Color::Red, n: 1 }]);
                d.flashback = ManaCost::parse("{4}{R}");
            },
        ),
        "Needle Drop" => s(
            &["Needle Drop deals 1 damage to any target that was dealt damage this turn.", "Draw a card."],
            |d, _| {
                let hurt = also(Filter::ANY, &[C::DealtDamageThisTurn]);
                spell(d, vec![hurt], vec![damage(1, Recipient::Target(0)), draw(1)]);
            },
        ),
        "The Eldest Reborn" => s(
            &[
                "I — Each opponent sacrifices a creature or planeswalker of their choice.",
                "II — Each opponent discards a card.",
                "III — Put target creature or planeswalker card from a graveyard onto the battlefield under your control.",
            ],
            |d, _| {
                chapter(d, 1, Ability::new(vec![], vec![Effect::EachOpponentSacrificesCreatureOrPlaneswalker]));
                chapter(d, 2, Ability::new(vec![], vec![Effect::Discard { who: Who::EachOpponent, n: 1 }]));
                let card = also(
                    graveyard_cards(false, Controller::Any),
                    &[C::AnyOf(&[C::Creature, C::Planeswalker])],
                );
                chapter(d, 3, Ability::new(vec![card], vec![Effect::Reanimate(0)]));
            },
        ),
        "Drown in the Loch" => s(
            &[
                "Choose one —",
                "• Counter target spell with mana value less than or equal to the number of cards in its controller's graveyard.",
                "• Destroy target creature with mana value less than or equal to the number of cards in its controller's graveyard.",
            ],
            |d, _| {
                const LIMIT: &[C] = &[C::ManaValueAtMostItsControllersGraveyard];
                modes(
                    d,
                    vec![
                        Ability::new(vec![also(SPELL, LIMIT)], vec![Effect::Counter(0)]),
                        Ability::new(vec![also(CREATURE, LIMIT)], vec![Effect::Destroy(0)]),
                    ],
                );
            },
        ),
        _ => None,
    }
}

pub const W4_C_P11_SCRIPTED: &[&str] = &[
    "Goblin Cratermaker",
    "Ishgard, the Holy See // Faith & Grief",
    "Secret Tunnel",
    "Archenemy's Charm",
    "Destroy Evil",
    "Hanna, Ship's Navigator",
    "Hidden Hideout",
    "Hammerhead Tyrant",
    "Ruins of Oran-Rief",
    "Quandrix Command",
    "Reconstruct History",
    "V.A.T.S.",
    "Hope of Ghirapur",
    "Sorceress's Schemes",
    "Needle Drop",
    "The Eldest Reborn",
    "Drown in the Loch",
];

// Parked:
// Abstruse Archaic: [needs:choice] naming one activated or triggered ability on the stack as a target — `Filter::abilities` names its source and takes that source's topmost ability, so the player can't pick a lower one. It may be possible once lane C2 is merged: its `W4cC2Ask` with reason `Which` asks for one ability of several. The rest is ready: `Filter { spells: false, abilities: true, lppc_ability_you_control: true, w4c_p11: &[Colorless], ..SPELL }` with `Effect::CopyTargetAbilityYouControl(0)`, as Weaver of Harmony.
