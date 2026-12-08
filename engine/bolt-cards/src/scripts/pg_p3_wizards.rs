//! Part 3, Mac lane PA: the missing cards of Spr3adsh33t's Wizards (NL 172, Inalla, Archmage
//! Ritualist). Card text: assets/CMD_oracle.json. Tests: tests/pg_p3_wizards.rs. Engine pieces:
//! bolt-core/src/game/lp_pa.rs.

use super::*;
use bolt_core::card::EntryDoubler;
use bolt_core::LpPaEffect;

fn lane(e: LpPaEffect) -> Effect {
    Effect::LaneLpPa(e)
}

/// "target opponent"
const OPPONENT: Filter = Filter {
    controller: Controller::Opponent,
    ..Filter::PLAYER
};

/// A Wizard you control (for "Tap N untapped Wizards you control").
const YOUR_WIZARD: Filter = Filter {
    subtype: Some("Wizard"),
    ..YOUR_CREATURE
};

/// "target instant or sorcery spell"
const INSTANT_OR_SORCERY_SPELL: Filter = Filter {
    spell_instant_or_sorcery: true,
    ..SPELL
};

/// "Tap N untapped Wizards you control" in ability `n`'s cost: the player picks them (the source
/// may be one), as `Action::ActivateWith` and `Decision::TapNamedForCost`.
fn tap_wizards(d: &mut CardDef, n: usize, count: u8) {
    let a = &mut d.activated[n];
    a.tap_named_permanent = Some(YOUR_WIZARD);
    a.tap_named_count = count;
    a.tap_named_includes_source = true;
}

/// "[Wizard]cycling {cost}": discard it from your hand to search for a `sub` card.
fn typecycling(d: &mut CardDef, cost: &str, sub: &'static str) {
    let n = activated(
        d,
        cost,
        false,
        vec![],
        vec![search(SearchFor::Subtype(sub), SearchTo::Hand)],
    );
    d.activated[n].from_hand_discard = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Academy Elite" => s(
            &[
                "This creature enters with X +1/+1 counters on it, where X is the number of instant and sorcery cards in all graveyards.",
                "{2}{U}, Remove a +1/+1 counter from this creature: Draw a card, then discard a card.",
            ],
            |d, _| {
                d.lp_pa.enters_counters_per_graveyard_spells = true;
                let n = activated(d, "{2}{U}", false, vec![], vec![draw(1), discard(1)]);
                d.activated[n].remove_plus_counters = 1;
            },
        ),
        "Aether Adept" => s(&["When this creature enters, return target creature to its owner's hand."], |d, _| {
            on(d, When::Enters, vec![CREATURE], vec![Effect::Bounce(0)])
        }),
        "Anathemancer" => s(
            &[
                "When this creature enters, it deals damage to target player equal to the number of nonbasic lands that player controls.",
                "Unearth {5}{B}{R}",
            ],
            |d, _| {
                on(d, When::Enters, vec![Filter::PLAYER], vec![lane(LpPaEffect::DamageSlotPerNonbasicLands(0))]);
                let n = activated(d, "{5}{B}{R}", false, vec![], vec![Effect::Unearth]);
                d.activated[n].from_graveyard = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Apprentice Necromancer" => s(
            &["{B}, {T}, Sacrifice this creature: Return target creature card from your graveyard to the battlefield. That creature gains haste. At the beginning of the next end step, sacrifice it."],
            |d, _| {
                let card = graveyard_cards(true, Controller::You);
                let n = activated(d, "{B}", true, vec![card], vec![lane(LpPaEffect::ReanimateHasteSacrificeAtEnd(0))]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Azami, Lady of Scrolls" => s(&["Tap an untapped Wizard you control: Draw a card."], |d, _| {
            let n = activated(d, "", false, vec![], vec![draw(1)]);
            tap_wizards(d, n, 1);
        }),
        "Basalt Ravager" => s(
            &["When this creature enters, it deals X damage to any target, where X is the greatest number of creatures you control that have a creature type in common."],
            |d, _| on(d, When::Enters, vec![Filter::ANY], vec![lane(LpPaEffect::DamageSlotGreatestSharedType(0))]),
        ),
        "Bloodline Necromancer" => s(
            &["When this creature enters, you may return target Vampire or Wizard creature card from your graveyard to the battlefield."],
            |d, _| {
                let card = Filter { subtypes_any: &["Vampire", "Wizard"], ..graveyard_cards(true, Controller::You) };
                may(d, When::Enters, vec![card], vec![Effect::Reanimate(0)]);
            },
        ),
        "Dire Fleet Ravager" => s(&["When this creature enters, each player loses a third of their life, rounded up."], |d, _| {
            on(d, When::Enters, vec![], vec![lane(LpPaEffect::EachPlayerLosesThirdRoundedUp)])
        }),
        "Docent of Perfection // Final Iteration" => s(
            &[
                "Whenever you cast an instant or sorcery spell, create a 1/1 blue Human Wizard creature token. Then if you control three or more Wizards, transform this creature.",
                "Back: Wizards you control get +2/+1 and have flying.",
                "Back: Whenever you cast an instant or sorcery spell, create a 1/1 blue Human Wizard creature token.",
            ],
            |d, t| {
                let wizard = Effect::CreateToken { who: Who::You, def: t.human_wizard_blue, n: 1 };
                let three = lane(LpPaEffect::StopUnlessControlSubtype { sub: "Wizard", n: 3 });
                on(d, When::YouCastInstantOrSorcery, vec![], vec![wizard, three, Effect::TransformSelf]);
                let b = d.back.as_mut().expect("Final Iteration");
                // Final Iteration itself is an Eldrazi Insect: "Wizards you control" are the others.
                static_on(b, Scope::OtherYourSubtype("Wizard"), false, Keywords::FLYING);
                let st = b.statics.last_mut().expect("just pushed");
                st.power = 2;
                st.toughness = 1;
                on(b, When::YouCastInstantOrSorcery, vec![], vec![wizard]);
            },
        ),
        "Dualcaster Mage" => s(
            &["When this creature enters, copy target instant or sorcery spell. You may choose new targets for the copy."],
            |d, _| on(d, When::Enters, vec![INSTANT_OR_SORCERY_SPELL], vec![Effect::CopyTargetSpell(0)]),
        ),
        "Ertai Resurrected" => s(
            &[
                "When Ertai Resurrected enters, choose up to one \u{2014}",
                "\u{2022} Counter target spell, activated ability, or triggered ability. Its controller draws a card.",
                "\u{2022} Destroy another target creature or planeswalker. Its controller draws a card.",
            ],
            |d, _| {
                // Its controller draws first (still known while it's on the stack or battlefield).
                let draws = Effect::Draw { who: Who::ControllerOf(0), n: 1 };
                let another = Filter { other: true, players: false, ..Filter::ANY };
                on_modal(
                    d,
                    When::Enters,
                    None,
                    vec![
                        Ability::new(vec![Filter { abilities: true, ..SPELL }], vec![draws, Effect::CounterSpellOrAbility(0)]),
                        Ability::new(vec![another], vec![draws, Effect::Destroy(0)]),
                        Ability::new(vec![], vec![]), // "up to one": none
                    ],
                );
            },
        ),
        "Firefist Adept" => s(
            &["When this creature enters, it deals X damage to target creature an opponent controls, where X is the number of Wizards you control."],
            |d, _| {
                let e = lane(LpPaEffect::DamageSlotPerSubtypeYouControl { slot: 0, sub: "Wizard" });
                on(d, When::Enters, vec![OPP_CREATURE], vec![e]);
            },
        ),
        "Flame of Anor" => s(
            &[
                "Choose one. If you control a Wizard as you cast this spell, you may choose two instead.",
                "\u{2022} Target player draws two cards.",
                "\u{2022} Destroy target artifact.",
                "\u{2022} Flame of Anor deals 5 damage to target creature.",
            ],
            |d, _| {
                let draw2 = Effect::Draw { who: Who::TargetPlayer(0), n: 2 };
                let burn = |slot| Effect::Damage { amount: 5, kicked: None, to: Recipient::Target(slot) };
                d.modes = vec![
                    Ability::new(vec![Filter::PLAYER], vec![draw2]),
                    Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0)]),
                    Ability::new(vec![CREATURE], vec![burn(0)]),
                    Ability::new(vec![Filter::PLAYER, ARTIFACT], vec![draw2, Effect::Destroy(1)]),
                    Ability::new(vec![Filter::PLAYER, CREATURE], vec![draw2, burn(1)]),
                    Ability::new(vec![ARTIFACT, CREATURE], vec![Effect::Destroy(0), burn(1)]),
                ];
                d.lp_pa.modes_from_need_subtype = Some((3, "Wizard"));
            },
        ),
        "Galecaster Colossus" => s(
            &["Tap an untapped Wizard you control: Return target nonland permanent you don't control to its owner's hand."],
            |d, _| {
                let n = activated(d, "", false, vec![OPP_NONLAND], vec![Effect::Bounce(0)]);
                tap_wizards(d, n, 1);
            },
        ),
        "Inalla, Archmage Ritualist" => s(
            &[
                "Eminence \u{2014} Whenever another nontoken Wizard you control enters, if Inalla is in the command zone or on the battlefield, you may pay {1}. If you do, create a token that's a copy of that Wizard. The token gains haste. Exile it at the beginning of the next end step.",
                "Tap five untapped Wizards you control: Target player loses 7 life.",
            ],
            |d, _| {
                d.lp_pa.eminence_wizard_enters_trigger = Some(d.triggers.len());
                let it = Filter { triggering: true, ..CREATURE };
                let pay = Effect::MayPay(ManaCost::parse("{1}").expect("cost"));
                on(d, When::Never, vec![it], vec![pay, lane(LpPaEffect::CopyTokenHasteExileAtEnd(0))]);
                let n = activated(d, "", false, vec![Filter::PLAYER], vec![Effect::LoseLife { who: Who::TargetPlayer(0), n: 7 }]);
                tap_wizards(d, n, 5);
            },
        ),
        "Naban, Dean of Iteration" => s(
            &["If a Wizard you control entering causes a triggered ability of a permanent you control to trigger, that ability triggers an additional time."],
            |d, _| d.entering_triggers_again = Some(EntryDoubler::LpPaSubtypeYouControl("Wizard")),
        ),
        "Naru Meha, Master Wizard" => s(
            &[
                "When Naru Meha enters, copy target instant or sorcery spell you control. You may choose new targets for the copy.",
                "Other Wizards you control get +1/+1.",
            ],
            |d, _| {
                let yours = Filter { controller: Controller::You, ..INSTANT_OR_SORCERY_SPELL };
                on(d, When::Enters, vec![yours], vec![Effect::CopyTargetSpellYouControl { slot: 0, permanent: false }]);
                static_on(d, Scope::OtherYourSubtype("Wizard"), false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just pushed");
                st.power = 1;
                st.toughness = 1;
            },
        ),
        "Obeka, Brute Chronologist" => s(&["{T}: The player whose turn it is may end the turn."], |d, _| {
            activated(d, "", true, vec![], vec![lane(LpPaEffect::ActivePlayerMayEndTurn)]);
        }),
        "Patron Wizard" => s(&["Tap an untapped Wizard you control: Counter target spell unless its controller pays {1}."], |d, _| {
            let n = activated(d, "", false, vec![SPELL], vec![Effect::CounterUnlessPays(0, 1, 1)]);
            tap_wizards(d, n, 1);
        }),
        "Reflections of Littjara" => s(
            &[
                "As this enchantment enters, choose a creature type.",
                "Whenever you cast a spell of the chosen type, copy that spell.",
            ],
            |d, _| {
                d.choose_creature_type = true;
                d.lp_pa.copy_chosen_type_spell_trigger = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![Effect::CopySpellNewTargets]);
            },
        ),
        "Sage of Fables" => s(
            &[
                "Each other Wizard creature you control enters with an additional +1/+1 counter on it.",
                "{2}, Remove a +1/+1 counter from a creature you control: Draw a card.",
            ],
            |d, _| {
                d.subtype_enters_with_counter = Some("Wizard");
                let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
                d.activated[n].lpq_remove_plus_counter_from_yours = true;
            },
        ),
        "Sea Gate Oracle" => s(
            &["When this creature enters, look at the top two cards of your library. Put one of them into your hand and the other on the bottom of your library."],
            |d, _| {
                let look = Effect::LookAtTop { n: 2, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: LookRest::BottomAnyOrderTakeOne };
                on(d, When::Enters, vec![], vec![look]);
            },
        ),
        "Sower of Temptation" => s(
            &["When this creature enters, gain control of target creature for as long as this creature remains on the battlefield."],
            |d, _| on(d, When::Enters, vec![CREATURE], vec![lane(LpPaEffect::GainControlWhileSourceOnBattlefield(0))]),
        ),
        "Step Through" => s(&["Return two target creatures to their owners' hands.", "Wizardcycling {2}"], |d, _| {
            spell(d, vec![CREATURE, CREATURE], vec![Effect::Bounce(0), Effect::Bounce(1)]);
            typecycling(d, "{2}", "Wizard");
        }),
        "Stonybrook Banneret" => s(&["Merfolk spells and Wizard spells you cast cost {1} less to cast."], |d, _| {
            d.lp_f.spell_discount_subtypes = &["Merfolk", "Wizard"];
        }),
        "Sundial of the Infinite" => s(&["{1}, {T}: End the turn. Activate only during your turn."], |d, _| {
            let n = activated(d, "{1}", true, vec![], vec![Effect::EndTheTurn]);
            d.activated[n].your_turn_only = true;
        }),
        "Tempest Caller" => s(&["When this creature enters, tap all creatures target opponent controls."], |d, _| {
            on(d, When::Enters, vec![OPPONENT], vec![lane(LpPaEffect::TapAllCreaturesOfSlotPlayer(0))])
        }),
        "Timestream Navigator" => s(
            &[
                "Ascend",
                "{2}{U}{U}, {T}, Put this creature on the bottom of its owner's library: Take an extra turn after this one. Activate only if you have the city's blessing.",
            ],
            |d, _| {
                d.ascend = true;
                let n = activated(d, "{2}{U}{U}", true, vec![], vec![Effect::ExtraTurn]);
                let a = &mut d.activated[n];
                a.lppa_bottom_self = true;
                a.lpa_only_if = Some(Condition::YouHaveCitysBlessing);
            },
        ),
        "Vedalken Aethermage" => s(
            &["When this creature enters, return target Sliver to its owner's hand.", "Wizardcycling {3}"],
            |d, _| {
                let sliver = Filter { subtype: Some("Sliver"), ..CREATURE };
                on(d, When::Enters, vec![sliver], vec![Effect::Bounce(0)]);
                typecycling(d, "{3}", "Wizard");
            },
        ),
        "Watcher for Tomorrow" => s(
            &[
                "Hideaway 4",
                "This creature enters tapped.",
                "When this creature leaves the battlefield, put the exiled card into its owner's hand.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Hideaway(4)]);
                d.enters_tapped = true;
                on(d, When::LeavesBattlefield, vec![], vec![lane(LpPaEffect::HideawayToHand)]);
            },
        ),
        "Wizard's Retort" => s(&["This spell costs {1} less to cast if you control a Wizard.", "Counter target spell."], |d, _| {
            d.reduction = Some(Reduction::IfYouControl("Wizard".into(), 1));
            spell(d, vec![SPELL], vec![Effect::Counter(0)]);
        }),
        "Beguiler of Wills" => s(
            &["{T}: Gain control of target creature with power less than or equal to the number of creatures you control."],
            |d, _| {
                let capped = Filter { lppa_power_at_most_your_creatures: true, ..CREATURE };
                activated(d, "", true, vec![capped], vec![lane(LpPaEffect::GainControl(0))]);
            },
        ),
        "Black Sun's Twilight" => s(
            &["Up to one target creature gets -X/-X until end of turn. If X is 5 or more, return a creature card with mana value X or less from your graveyard to the battlefield tapped."],
            |d, _| {
                let effects = vec![Effect::PumpMinusXMinusX(0), lane(LpPaEffect::ReturnCreatureMvAtMostXTappedIfXAtLeast(5))];
                d.spell = Some(up_to(vec![CREATURE], effects));
            },
        ),
        "Marchesa, the Black Rose" => s(
            &[
                "Dethrone",
                "Other creatures you control have dethrone.",
                "Whenever a creature you control with a +1/+1 counter on it dies, return that card to the battlefield under your control at the beginning of the next end step.",
            ],
            |d, _| {
                // Dethrone (CR 702.105a) on Marchesa and each other creature you control, pushed as
                // attackers are declared (game/lp_pa.rs).
                d.lp_pa.grants_dethrone_trigger = Some(d.triggers.len());
                let attacker = Filter { triggering: true, ..CREATURE };
                on(d, When::Never, vec![attacker], vec![Effect::Counters { slot: 0, n: 1 }]);
                d.lp_pa.counter_creature_dies_trigger = Some(d.triggers.len());
                let card = Filter { triggering: true, ..graveyard_cards(true, Controller::Any) };
                on(d, When::Never, vec![card], vec![lane(LpPaEffect::ReturnAtNextEndStepUnderYou(0))]);
            },
        ),
        "Portal Mage" => s(
            &["When this creature enters during the declare attackers step, you may reselect which player or permanent target attacking creature is attacking."],
            |d, _| {
                let attacking = Filter { attacking: true, ..CREATURE };
                let reselect = vec![lane(LpPaEffect::ReselectAttack(0))];
                conditional(d, When::Enters, Condition::LpPaDuringDeclareAttackers, vec![attacking], reselect);
            },
        ),
        "Spawnbroker" => s(
            &["When this creature enters, you may exchange control of target creature you control and target creature with power less than or equal to that creature's power an opponent controls."],
            |d, _| {
                let theirs = Filter {
                    lppa_power_at_most_first_target: true,
                    ..CREATURE.controlled_by(Controller::Opponent)
                };
                may(d, When::Enters, vec![YOUR_CREATURE, theirs], vec![lane(LpPaEffect::ExchangeControl(0, 1))]);
            },
        ),
        _ => None,
    }
}

/// Every card this module scripts (checked by `tests/pg_p3_wizards.rs`). Covered by lane PD: Crumbling Necropolis, Maestros Theater,
/// Riptide Laboratory.
pub const PG_P3_WIZARDS_SCRIPTED: &[&str] = &[
    "Beguiler of Wills",
    "Black Sun's Twilight",
    "Marchesa, the Black Rose",
    "Portal Mage",
    "Spawnbroker",
    "Academy Elite",
    "Aether Adept",
    "Anathemancer",
    "Apprentice Necromancer",
    "Azami, Lady of Scrolls",
    "Basalt Ravager",
    "Bloodline Necromancer",
    "Dire Fleet Ravager",
    "Docent of Perfection // Final Iteration",
    "Dualcaster Mage",
    "Ertai Resurrected",
    "Firefist Adept",
    "Flame of Anor",
    "Galecaster Colossus",
    "Inalla, Archmage Ritualist",
    "Naban, Dean of Iteration",
    "Naru Meha, Master Wizard",
    "Obeka, Brute Chronologist",
    "Patron Wizard",
    "Reflections of Littjara",
    "Sage of Fables",
    "Sea Gate Oracle",
    "Sower of Temptation",
    "Step Through",
    "Stonybrook Banneret",
    "Sundial of the Infinite",
    "Tempest Caller",
    "Timestream Navigator",
    "Vedalken Aethermage",
    "Watcher for Tomorrow",
    "Wizard's Retort",
];
