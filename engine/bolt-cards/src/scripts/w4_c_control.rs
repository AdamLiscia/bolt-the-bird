//! Cards push 4, engine lane control: changing control, and what a stolen permanent then becomes or
//! may not do (bolt-core/src/game/w4c_control.rs). Card text: assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_control.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{
    LpPdCheck, LpPdSlot, W4cControlAt as At, W4cControlCheck as Check, W4cControlDo as Do,
    W4cControlEffect as Ctl, W4cControlIf as If, W4cControlTo as To, W4cControlUntil as Until,
    W4cControlWhat as What,
};

const OPPONENT: Filter = Filter {
    controller: Controller::Opponent,
    ..Filter::PLAYER
};
const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};
const HASTE: Do = Do::Gains(Keywords::HASTE);

fn lane(e: Ctl) -> Effect {
    Effect::LaneW4cControl(e)
}

fn gain(what: What, to: To, until: Until) -> Effect {
    lane(Ctl::Gain { what, to, until })
}

/// "You gain control of it until end of turn."
fn take(what: What) -> Effect {
    gain(what, To::You, Until::EndOfTurn)
}

fn each(what: What, does: Do) -> Effect {
    lane(Ctl::Each(what, does))
}

/// A card of this lane (it turns the lane on in a game).
fn uses(d: &mut CardDef) {
    d.mana_ext.w4c_control.effects = true;
}

fn when_if(d: &mut CardDef, when: When, condition: Condition, effects: Vec<Effect>) {
    let mut ability = Ability::new(vec![], effects);
    ability.condition = Some(condition);
    d.triggers.push(Trigger { when, ability });
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- "that player gains control" ----
        "Slicer, Hired Muscle // Slicer, High-Speed Antagonist" => s(
            &[
                "More Than Meets the Eye {2}{R}",
                "At the beginning of each opponent's upkeep, you may have that player gain control of Slicer until end of turn. If you do, untap Slicer, goad it, and it can't be sacrificed this turn. If you don't, convert it.",
                "Back: Living metal",
                "Back: Whenever Slicer deals combat damage to a player, convert it at end of combat.",
            ],
            |d, _| {
                // Both faces have the same three abilities by number, each triggering on its own
                // face only, so one that triggered resolves as itself whatever face is up by then.
                fn abilities(d: &mut CardDef, upkeep: When, damage: When) {
                    let offer = vec![
                        lane(Ctl::OfferSource),
                        gain(What::Source, To::ActivePlayer, Until::EndOfTurn),
                        lane(Ctl::IfGainedElseConvert),
                        each(What::Source, Do::Untap),
                        each(What::Source, Do::Goad),
                        each(What::Source, Do::CantBeSacrificedThisTurn),
                    ];
                    when_if(d, upkeep, Condition::NotYourTurn, offer);
                    let later = Ctl::At { when: At::EndOfThisCombat, what: What::Source, trigger: 2 };
                    on(d, damage, vec![], vec![lane(later)]);
                    on(d, When::Never, vec![], vec![lane(Ctl::Convert { from_back: true })]);
                }
                uses(d);
                d.mana_ext.w4c_control.converted_cast = ManaCost::parse("{2}{R}");
                abilities(d, When::Upkeep { your_turn_only: false }, When::Never);
                let b = d.back.as_mut().expect("Slicer, High-Speed Antagonist");
                b.mana_ext.w4c_control.living_metal = true;
                abilities(b, When::Never, When::DealsCombatDamageToPlayer);
            },
        ),
        "Assault Suit" => s(
            &[
                "Equipped creature gets +2/+2, has haste, can't attack you or planeswalkers you control, and can't be sacrificed.",
                "At the beginning of each opponent's upkeep, you may have that player gain control of equipped creature until end of turn. If you do, untap it.",
                "Equip {3}",
            ],
            |d, _| {
                attached(d, false, 2, 2, Keywords::HASTE);
                d.lp_o.enchanted_cant_attack_you = true;
                d.mana_ext.w4c_control.attached_cant_be_sacrificed = true;
                let effects = vec![
                    gain(What::Attached, To::ActivePlayer, Until::EndOfTurn),
                    lane(Ctl::IfGained),
                    each(What::Attached, Do::Untap),
                ];
                when_if(d, When::Upkeep { your_turn_only: false }, Condition::NotYourTurn, effects);
                d.triggers.last_mut().expect("the upkeep trigger").ability.optional = true;
                equip(d, "{3}");
            },
        ),
        "Kain, Traitorous Dragoon" => s(
            &[
                "Jump — During your turn, Kain has flying.",
                "Whenever Kain deals combat damage to a player, that player gains control of Kain. If they do, you draw that many cards, create that many tapped Treasure tokens, then lose that much life.",
            ],
            |d, t| {
                uses(d);
                static_on(d, Scope::This, true, Keywords::FLYING);
                let effects = vec![
                    gain(What::Source, To::DamagedPlayer, Until::Forever),
                    lane(Ctl::IfGained),
                    Effect::DrawAmount,
                    Effect::CreateTokensAmountTapped { def: t.treasure },
                    Effect::LoseLifeAmount(Who::You),
                ];
                on(d, When::DealsCombatDamageToPlayer, vec![], effects);
            },
        ),
        // "Doctor's companion" is a deck-building rule (CR 702.124m), nothing in play.
        "Vislor Turlough" => s(
            &[
                "Deal with the Black Guardian — When Vislor Turlough enters, you may have an opponent gain control of it. If you do, it's goaded for as long as they control it.",
                "At the beginning of your end step, draw a card, then you lose life equal to the number of cards in your hand.",
                "Doctor's companion",
            ],
            |d, _| {
                uses(d);
                let effects = vec![
                    gain(What::Source, To::AnOpponent, Until::Forever),
                    lane(Ctl::IfGained),
                    each(What::Source, Do::GoadWhileTheyControl),
                ];
                may(d, When::Enters, vec![], effects);
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![draw(1), Effect::LoseLifePerCardInHand]);
            },
        ),
        "Rainbow Vale" => s(
            &["{T}: Add one mana of any color. An opponent gains control of this land at the beginning of the next end step."],
            |d, _| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                d.mana_ext.w4c_control.tapped_for_mana_then = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![gain(What::Source, To::AnOpponent, Until::Forever)]);
            },
        ),
        "Iroh, Tea Master" => s(
            &[
                "When Iroh enters, create a Food token.",
                "At the beginning of combat on your turn, you may have target opponent gain control of target permanent you control. When you do, create a 1/1 white Ally creature token. Put a +1/+1 counter on that token for each permanent you own that your opponents control.",
            ],
            |d, t| {
                uses(d);
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]);
                let n = d.triggers.len();
                let yours = PERMANENT.controlled_by(Controller::You);
                let effects = vec![
                    gain(What::Slot(1), To::PlayerInSlot(0), Until::Forever),
                    lane(Ctl::IfGained),
                    Effect::Reflexive(n + 1),
                ];
                may(d, When::BeginCombatYourTurn, vec![OPPONENT, yours], effects);
                let ally = Effect::CreateToken { who: Who::You, def: t.grown("ally_1_1_white"), n: 1 };
                on(d, When::Never, vec![], vec![ally, lane(Ctl::CountersOnCreatedPerOwnedAway)]);
            },
        ),
        // ---- "gain control ... until end of turn" ----
        "Loki's Scepter" => s(
            &[
                "When Loki's Scepter enters, gain control of target creature until end of turn. Untap that creature. Until end of turn, it becomes a Villain in addition to its other types and gains haste.",
                "{T}: Add one mana of any color.",
            ],
            |d, _| {
                uses(d);
                let it = What::Slot(0);
                let effects = vec![take(it), each(it, Do::Untap), each(it, Do::AlsoTypes(&["Villain"])), each(it, HASTE)];
                on(d, When::Enters, vec![CREATURE], effects);
                d.mana = Some(ManaSource::of(&Color::ALL));
            },
        ),
        // "This creature or another Pirate you control": it is a Pirate itself.
        "Coercive Recruiter" => s(
            &["Whenever this creature or another Pirate you control enters, gain control of target creature until end of turn. Untap that creature. Until end of turn, it gains haste and becomes a Pirate in addition to its other types."],
            |d, _| {
                uses(d);
                let it = What::Slot(0);
                let effects = vec![take(it), each(it, Do::Untap), each(it, HASTE), each(it, Do::AlsoTypes(&["Pirate"]))];
                on(d, When::SubtypeYouControlEnters("Pirate"), vec![CREATURE], effects);
            },
        ),
        "Worf, Intelligence Contractor" => s(
            &["When Worf enters, for each opponent, gain control of up to one target creature that player controls with mana value 3 or less until end of turn. Untap those creatures. Until end of turn, they become Warriors in addition to their other types and gain haste."],
            |d, _| {
                uses(d);
                let small = Filter { max_mana_value: Some(3), ..OPP_CREATURE };
                let all = What::AllSlots;
                let effects = vec![take(all), each(all, Do::Untap), each(all, Do::AlsoTypes(&["Warrior"])), each(all, HASTE)];
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(per_player(small, LpPdSlot::EachUpTo), effects) });
            },
        ),
        "Zidane, Tantalus Thief" => s(
            &[
                "When Zidane enters, gain control of target creature an opponent controls until end of turn. Untap it. It gains lifelink and haste until end of turn.",
                "Whenever an opponent gains control of a permanent from you, you create a Treasure token.",
            ],
            |d, t| {
                uses(d);
                let it = What::Slot(0);
                let gains = Do::Gains(Keywords::LIFELINK.with(Keywords::HASTE));
                on(d, When::Enters, vec![OPP_CREATURE], vec![take(it), each(it, Do::Untap), each(it, gains)]);
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                on(d, When::W4cControlOpponentGainsFromYou, vec![], vec![treasure]);
            },
        ),
        "Evil's Thrall" => s(
            &["Gain control of target creature until end of turn. If you control a Villain with greater mana value than that creature, gain control of that creature until the end of your next turn instead. Untap that creature. It gains haste until end of turn."],
            |d, _| {
                uses(d);
                let it = What::Slot(0);
                let control = gain(it, To::You, Until::EndOfYourNextTurnIfGreater("Villain"));
                spell(d, vec![CREATURE], vec![control, each(it, Do::Untap), each(it, HASTE)]);
            },
        ),
        "Ray of Command" => s(
            &["Untap target creature an opponent controls and gain control of it until end of turn. That creature gains haste until end of turn. When you lose control of the creature, tap it."],
            |d, _| {
                uses(d);
                let it = What::Slot(0);
                let lost = Ctl::WhenLost { what: it, trigger: d.triggers.len(), this_turn: false };
                on(d, When::Never, vec![], vec![each(What::Extra, Do::Tap)]);
                spell(d, vec![OPP_CREATURE], vec![each(it, Do::Untap), take(it), each(it, HASTE), lane(lost)]);
            },
        ),
        "Stolen Uniform" => s(
            &["Choose target creature you control and target Equipment. Gain control of that Equipment until end of turn. Attach it to the chosen creature. When you lose control of that Equipment this turn, if it's attached to a creature you control, unattach it."],
            |d, _| {
                uses(d);
                let it = What::Slot(1);
                let lost = Ctl::WhenLost { what: it, trigger: d.triggers.len(), this_turn: true };
                on(d, When::Never, vec![], vec![each(What::Extra, Do::UnattachFromYours)]);
                let equipment = Filter { subtype: Some("Equipment"), ..PERMANENT };
                spell(d, vec![YOUR_CREATURE, equipment], vec![take(it), each(it, Do::AttachToSlot(0)), lane(lost)]);
            },
        ),
        "Frenzied Fugue" => s(
            &[
                "Enchant permanent",
                "When this Aura enters and at the beginning of your upkeep, gain control of enchanted permanent until end of turn. Untap that permanent. It gains haste until end of turn.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![PERMANENT], vec![]));
                d.mana_ext.w4c_control.enchants_permanent = true;
                for when in [When::Enters, When::Upkeep { your_turn_only: true }] {
                    let it = What::Attached;
                    on(d, when, vec![], vec![take(it), each(it, Do::Untap), each(it, HASTE)]);
                }
            },
        ),
        "The Wrath of Khan" => s(
            &[
                "I — This Saga deals 4 damage to target creature an opponent controls. At the beginning of the next combat this turn, gain control of that creature until end of turn. Untap it. It gains haste until end of turn.",
                "II — You may exile a card from your hand. If you do, draw a card.",
                "III — Each opponent sacrifices a nontoken permanent of their choice.",
            ],
            |d, _| {
                uses(d);
                let later = Ctl::At { when: At::NextCombatThisTurn, what: What::Slot(0), trigger: d.triggers.len() };
                let it = What::Extra;
                on(d, When::Never, vec![], vec![take(it), each(it, Do::Untap), each(it, HASTE)]);
                let one = vec![damage(4, Recipient::Target(0)), lane(later)];
                chapter(d, 1, Ability::new(vec![OPP_CREATURE], one));
                chapter(d, 2, Ability::new(vec![], vec![lane(Ctl::MayExileFromHand), draw(1)]));
                chapter(d, 3, Ability::new(vec![], vec![lane(Ctl::EachOpponentSacrificesNontoken)]));
            },
        ),
        // ---- for longer ----
        "Agent of Treachery" => s(
            &[
                "When this creature enters, gain control of target permanent.",
                "At the beginning of your end step, if you control three or more permanents you don't own, draw three cards.",
            ],
            |d, _| {
                uses(d);
                on(d, When::Enters, vec![PERMANENT], vec![gain(What::Slot(0), To::You, Until::Forever)]);
                let three = Condition::W4cControl(If::YouControlNotOwned(3));
                when_if(d, When::EndStep { your_turn_only: true }, three, vec![draw(3)]);
            },
        ),
        "Admiral Beckett Brass" => s(
            &[
                "Other Pirates you control get +1/+1.",
                "At the beginning of your end step, gain control of target nonland permanent controlled by a player who was dealt combat damage by three or more Pirates this turn.",
            ],
            |d, _| {
                static_on(d, Scope::OtherYourSubtype("Pirate"), false, Keywords::NONE);
                let lord = d.statics.last_mut().expect("the Pirates' bonus");
                (lord.power, lord.toughness) = (1, 1);
                d.mana_ext.w4c_control.counts_hits_by = Some("Pirate");
                let theirs = Filter {
                    any_permanent: false,
                    nonland_permanents: true,
                    lp_pd_check: LpPdCheck::W4cControl(Check::ControllerHitBy("Pirate", 3)),
                    ..PERMANENT
                };
                on(d, When::EndStep { your_turn_only: true }, vec![theirs], vec![gain(What::Slot(0), To::You, Until::Forever)]);
            },
        ),
        "Alicia Masters, Skilled Sculptor" => s(
            &[
                "At the beginning of combat on your turn, if you've cast a noncreature spell this turn, create a Treasure token.",
                "Sense the Good — At the beginning of your end step, each player gains control of all creatures they own.",
            ],
            |d, t| {
                uses(d);
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                let cast = Condition::W4cControl(If::CastNoncreatureThisTurn);
                when_if(d, When::BeginCombatYourTurn, cast, vec![treasure]);
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![lane(Ctl::OwnersRegainCreatures)]);
            },
        ),
        "Opportunistic Dragon" => s(
            &["When this creature enters, choose target Human or artifact an opponent controls. For as long as this creature remains on the battlefield, gain control of that permanent, it loses all abilities, and it can't attack or block."],
            |d, _| {
                uses(d);
                let theirs = Filter {
                    controller: Controller::Opponent,
                    lp_pd_check: LpPdCheck::W4cControl(Check::HumanOrArtifact),
                    ..PERMANENT
                };
                let it = What::Slot(0);
                let control = gain(it, To::You, Until::WhileSourceOnBattlefield);
                on(d, When::Enters, vec![theirs], vec![control, each(it, Do::SuppressWhileSource)]);
            },
        ),
        "Confiscate" => s(&["Enchant permanent", "You control enchanted permanent."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![PERMANENT], vec![]));
            d.mana_ext.w4c_control.enchants_permanent = true;
            d.mana_ext.w4c_control.controls_attached = true;
        }),
        "Spinal Embrace" => s(
            &[
                "Cast this spell only during combat.",
                "Untap target creature you don't control and gain control of it. It gains haste until end of turn. At the beginning of the next end step, sacrifice it. If you do, you gain life equal to its toughness.",
            ],
            |d, _| {
                uses(d);
                d.lp_pd.cast_only_during_combat = true;
                let it = What::Slot(0);
                let later = Ctl::At { when: At::NextEndStep, what: it, trigger: d.triggers.len() };
                on(d, When::Never, vec![], vec![each(What::Extra, Do::SacrificeGainToughness)]);
                let control = gain(it, To::You, Until::Forever);
                spell(d, vec![OPP_CREATURE], vec![each(it, Do::Untap), control, each(it, HASTE), lane(later)]);
            },
        ),
        // ---- back under your control ----
        "Unholy Indenture" => s(
            &[
                "Enchant creature",
                "When enchanted creature dies, return that card to the battlefield under your control with a +1/+1 counter on it.",
            ],
            |d, _| {
                uses(d);
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.lp_pa.ghostform_trigger = Some(d.triggers.len());
                d.lp_pa.ghostform_dies_only = true;
                on(d, When::Never, vec![], vec![lane(Ctl::ReturnDiedWithCounters(1))]);
            },
        ),
        "Okiba Reckoner Raid // Nezumi Road Captain" => s(
            &[
                "I, II — Each opponent loses 1 life and you gain 1 life.",
                "III — Exile this Saga, then return it to the battlefield transformed under your control.",
                "Back: Vehicles you control have menace.",
            ],
            |d, _| {
                uses(d);
                for n in [1, 2] {
                    let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
                    chapter(d, n, Ability::new(vec![], drain));
                }
                chapter(d, 3, Ability::new(vec![], vec![lane(Ctl::ExileReturnTransformedYours)]));
                let b = d.back.as_mut().expect("Nezumi Road Captain");
                static_on(b, Scope::OtherYourSubtypePermanents("Vehicle"), false, Keywords::MENACE);
            },
        ),
        // ---- "for as long as you control", and the rest of the second list ----
        "Dungeon Geists" => s(
            &["When this creature enters, tap target creature an opponent controls. That creature doesn't untap during its controller's untap step for as long as you control this creature."],
            |d, _| {
                uses(d);
                let it = What::Slot(0);
                on(d, When::Enters, vec![OPP_CREATURE], vec![each(it, Do::Tap), each(it, Do::HeldWhileYouControlSource)]);
            },
        ),
        // It is a Pirate itself.
        "Merchant Raiders" => s(
            &["Whenever this creature or another Pirate you control enters, tap up to one target creature. That creature doesn't untap during its controller's untap step for as long as you control this creature."],
            |d, _| {
                uses(d);
                let it = What::Slot(0);
                let effects = vec![each(it, Do::Tap), each(it, Do::HeldWhileYouControlSource)];
                d.triggers.push(Trigger { when: When::SubtypeYouControlEnters("Pirate"), ability: up_to(vec![CREATURE], effects) });
            },
        ),
        "Rubinia Soulsinger" => s(
            &[
                "You may choose not to untap Rubinia Soulsinger during your untap step.",
                "{T}: Gain control of target creature for as long as you control Rubinia Soulsinger and Rubinia Soulsinger remains tapped.",
            ],
            |d, _| {
                uses(d);
                d.mana_ext.w4c_control.may_stay_tapped = true;
                let control = gain(What::Slot(0), To::You, Until::WhileYouControlSourceTapped);
                activated(d, "", true, vec![CREATURE], vec![control]);
            },
        ),
        "Brooding Saurian" => s(
            &["At the beginning of each end step, each player gains control of all nontoken permanents they own."],
            |d, _| {
                uses(d);
                on(d, When::EndStep { your_turn_only: false }, vec![], vec![lane(Ctl::OwnersRegainNontokens)]);
            },
        ),
        "Crown of Doom" => s(
            &[
                "Whenever a creature attacks you or a planeswalker you control, it gets +2/+0 until end of turn.",
                "{2}: Target player other than this artifact's owner gains control of it. Activate only during your turn.",
            ],
            |d, _| {
                uses(d);
                on(d, When::LpNCreatureAttacksYou, vec![], vec![each(What::Extra, Do::Pump(2, 0))]);
                let other = Filter { lp_pd_check: LpPdCheck::W4cControl(Check::NotSourcesOwner), ..Filter::PLAYER };
                let give = gain(What::Source, To::PlayerInSlot(0), Until::Forever);
                let n = activated(d, "{2}", false, vec![other], vec![give]);
                d.activated[n].your_turn_only = true;
            },
        ),
        "Stilt-Man, Towering Terror" => s(
            &["Whenever one or more Villains you control deal combat damage to a player, gain control of target noncreature, nonland permanent that player controls until the end of your next turn. It gains \"This permanent can't be sacrificed\" until the end of your next turn."],
            |d, _| {
                uses(d);
                let theirs = Filter {
                    any_permanent: false,
                    nonland_permanents: true,
                    noncreature: true,
                    lppa_about_controls: true,
                    ..PERMANENT
                };
                let it = What::Slot(0);
                let control = gain(it, To::You, Until::EndOfYourNextTurn);
                let kept = each(it, Do::CantBeSacrificedUntilEndOfYourNextTurn);
                on(d, When::W4cControlYourSubtypeHitsPlayer("Villain"), vec![theirs], vec![control, kept]);
            },
        ),
        "Tahngarth, First Mate" => s(
            &[
                "Tahngarth can't be blocked by more than one creature.",
                "Whenever an opponent attacks with one or more creatures, if Tahngarth is tapped, you may have that opponent gain control of Tahngarth until end of combat. If you do, choose a player or planeswalker that opponent is attacking. Tahngarth is attacking that player or planeswalker.",
            ],
            |d, _| {
                uses(d);
                d.zones.lph_max_one_blocker = true;
                let effects = vec![
                    gain(What::Source, To::ActivePlayer, Until::EndOfCombat),
                    lane(Ctl::IfGained),
                    lane(Ctl::SourceJoinsAttack),
                ];
                when_if(d, When::W4cControlOpponentAttacks, Condition::W4cControl(If::SourceTapped), effects);
                d.triggers.last_mut().expect("the attack trigger").ability.optional = true;
            },
        ),
        _ => None,
    }
}

pub const W4_C_CONTROL_SCRIPTED: &[&str] = &[
    "Slicer, Hired Muscle // Slicer, High-Speed Antagonist",
    "Assault Suit",
    "Kain, Traitorous Dragoon",
    "Vislor Turlough",
    "Rainbow Vale",
    "Iroh, Tea Master",
    "Loki's Scepter",
    "Coercive Recruiter",
    "Worf, Intelligence Contractor",
    "Zidane, Tantalus Thief",
    "Evil's Thrall",
    "Ray of Command",
    "Stolen Uniform",
    "Frenzied Fugue",
    "The Wrath of Khan",
    "Agent of Treachery",
    "Admiral Beckett Brass",
    "Alicia Masters, Skilled Sculptor",
    "Opportunistic Dragon",
    "Confiscate",
    "Spinal Embrace",
    "Unholy Indenture",
    "Okiba Reckoner Raid // Nezumi Road Captain",
    "Dungeon Geists",
    "Merchant Raiders",
    "Rubinia Soulsinger",
    "Brooding Saurian",
    "Crown of Doom",
    "Stilt-Man, Towering Terror",
    "Tahngarth, First Mate",
];
