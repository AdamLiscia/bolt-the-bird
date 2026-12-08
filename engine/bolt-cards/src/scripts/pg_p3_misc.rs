//! Part 3, lane PC: families from part3.json (other mana rocks, charms, airbend). Conventions:
//! docs/lane-brief.md. Card text: assets/CMD_oracle.json. Tests: tests/pg_p3_misc.rs. Engine
//! pieces: bolt-core/src/game/lp_pc.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPcEffect;

fn lane(e: LpPcEffect) -> Effect {
    Effect::LaneLpPc(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- other mana rocks ----
        "Relic of Legends" => s(
            &["{T}: Add one mana of any color.", "Tap an untapped legendary creature you control: Add one mana of any color."],
            |d, _| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                let n = activated(d, "", false, vec![], vec![Effect::AddManaAnyColor]);
                d.activated[n].tap_named_permanent = Some(Filter { legendary_only: true, ..YOUR_CREATURE });
            },
        ),
        "The Celestus" => s(
            &[
                "If it's neither day nor night, it becomes day as The Celestus enters.",
                "{T}: Add one mana of any color.",
                "{3}, {T}: If it's night, it becomes day. Otherwise, it becomes night. Activate only as a sorcery.",
                "Whenever day becomes night or night becomes day, you gain 1 life. You may draw a card. If you do, discard a card.",
            ],
            |d, _| {
                d.lp_pc.day_as_it_enters = true;
                d.mana = Some(ManaSource::of(&Color::ALL));
                let n = activated(d, "{3}", true, vec![], vec![lane(LpPcEffect::ToggleDayNight)]);
                d.activated[n].sorcery = true;
                let loot = vec![
                    Effect::GainLife { who: Who::You, n: 1 },
                    Effect::MayContinue,
                    draw(1),
                    Effect::Discard { who: Who::You, n: 1 },
                ];
                on(d, When::LpPcDayNightChanges, vec![], loot);
            },
        ),
        // ---- charms ----
        "Naya Charm" => s(
            &[
                "Choose one —",
                "\u{2022} Naya Charm deals 3 damage to target creature.",
                "\u{2022} Return target card from a graveyard to its owner's hand.",
                "\u{2022} Tap all creatures target player controls.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE], vec![damage(3, Recipient::Target(0))]),
                        Ability::new(vec![graveyard_cards(false, Controller::Any)], vec![Effect::Bounce(0)]),
                        Ability::new(vec![Filter::PLAYER], vec![lane(LpPcEffect::TapAllCreaturesTargetPlayerControls(0))]),
                    ],
                );
            },
        ),
        "Collective Defiance" => s(
            &[
                "Escalate {1}",
                "Choose one or more —",
                "\u{2022} Target player discards all the cards in their hand, then draws that many cards.",
                "\u{2022} Collective Defiance deals 4 damage to target creature.",
                "\u{2022} Collective Defiance deals 3 damage to target opponent or planeswalker.",
            ],
            |d, _| {
                // Escalate (CR 702.120): {1} more for each mode beyond the first, as Spree's
                // per-combination costs (a mode here is one combination of the chosen modes).
                let wheel = |slot| lane(LpPcEffect::TargetPlayerDiscardsHandDrawsThatMany(slot));
                let four = |slot| damage(4, Recipient::Target(slot));
                let three = |slot| damage(3, Recipient::Target(slot));
                let opp_or_pw = Filter { creatures: false, ..Filter::ANY }.controlled_by(Controller::Opponent);
                let p = Filter::PLAYER;
                modes(
                    d,
                    vec![
                        Ability::new(vec![p], vec![wheel(0)]),
                        Ability::new(vec![CREATURE], vec![four(0)]),
                        Ability::new(vec![opp_or_pw], vec![three(0)]),
                        Ability::new(vec![p, CREATURE], vec![wheel(0), four(1)]),
                        Ability::new(vec![p, opp_or_pw], vec![wheel(0), three(1)]),
                        Ability::new(vec![CREATURE, opp_or_pw], vec![four(0), three(1)]),
                        Ability::new(vec![p, CREATURE, opp_or_pw], vec![wheel(0), four(1), three(2)]),
                    ],
                );
                d.mode_costs = ["{0}", "{0}", "{0}", "{1}", "{1}", "{1}", "{2}"]
                    .map(|c| ManaCost::parse(c).expect("cost"))
                    .to_vec();
            },
        ),
        // ---- airbend ----
        "Airbender Ascension" => s(
            &[
                "When this enchantment enters, airbend up to one target creature.",
                "Whenever a creature you control enters, put a quest counter on this enchantment.",
                "At the beginning of your end step, if this enchantment has four or more quest counters on it, exile up to one target creature you control, then return it to the battlefield under its owner's control.",
            ],
            |d, _| {
                on(d, When::Enters, vec![CREATURE], vec![lane(LpPcEffect::AirbendSlot(0))]);
                d.triggers.last_mut().expect("the trigger").ability.min_targets = Some(0);
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::QuestCounterSelf]);
                let four = Condition::SourceQuestCountersAtLeast(4);
                conditional(d, When::EndStep { your_turn_only: true }, four, vec![YOUR_CREATURE], vec![Effect::BlinkSlotToOwner(0)]);
                d.triggers.last_mut().expect("the trigger").ability.min_targets = Some(0);
            },
        ),
        "Avatar's Wrath" => s(
            &[
                "Choose up to one target creature, then airbend all other creatures.",
                "Until your next turn, your opponents can't cast spells from anywhere other than their hands.",
                "Exile Avatar's Wrath.",
            ],
            |d, _| {
                let effects = vec![
                    lane(LpPcEffect::AirbendAllCreaturesExceptSlot(0)),
                    lane(LpPcEffect::OpponentsCastOnlyFromHandUntilYourNextTurn),
                    Effect::ExileSourceSpell,
                ];
                d.spell = Some(up_to(vec![CREATURE], effects));
            },
        ),
        // ---- copy a triggered or activated ability (CR 707.10) ----
        "Strionic Resonator" => s(
            &["{2}, {T}: Copy target triggered ability you control. You may choose new targets for the copy."],
            |d, _| {
                let ability = Filter { spells: false, abilities: true, lppc_ability_you_control: true, lppc_triggered_only: true, ..SPELL };
                activated(d, "{2}", true, vec![ability], vec![Effect::CopyTargetAbilityYouControl(0)]);
            },
        ),
        "Weaver of Harmony" => s(
            &[
                "Other enchantment creatures you control get +1/+1.",
                "{G}, {T}: Copy target activated or triggered ability you control from an enchantment source. You may choose new targets for the copy.",
            ],
            |d, _| {
                // +1/+1 on a noncreature enchantment does nothing, so "your other enchantments".
                static_on(d, Scope::OtherYourEnchantments, false, Keywords::NONE);
                let anthem = d.statics.last_mut().expect("just added");
                (anthem.power, anthem.toughness) = (1, 1);
                let ability = Filter { spells: false, abilities: true, lppc_ability_you_control: true, lppc_enchantment_source: true, ..SPELL };
                activated(d, "{G}", true, vec![ability], vec![Effect::CopyTargetAbilityYouControl(0)]);
            },
        ),
        // ---- mana-ability triggers (CR 605.1b, 605.4a) ----
        "Regal Behemoth" => s(
            &[
                "When this creature enters, you become the monarch.",
                "Whenever you tap a land for mana while you're the monarch, add an additional one mana of any color.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
                // A triggered mana ability: it resolves at once (CR 605.4a), as more mana from the land.
                d.lp_pc.lands_extra_any_while_monarch = true;
            },
        ),
        "Zhur-Taa Druid" => s(
            &["{T}: Add {G}.", "Whenever you tap this creature for mana, it deals 1 damage to each opponent."],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Green]));
                // Not a mana ability (it doesn't add mana): it uses the stack (CR 605.1b).
                on(d, When::TappedForMana, vec![], vec![damage(1, Recipient::EachOpponent)]);
            },
        ),
        // ---- fate counters ----
        "Oblivion Stone" => s(
            &[
                "{4}, {T}: Put a fate counter on target permanent.",
                "{5}, {T}, Sacrifice this artifact: Destroy each nonland permanent without a fate counter on it, then remove all fate counters from all permanents.",
            ],
            |d, _| {
                let any = Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, ..Filter::ANY };
                activated(d, "{4}", true, vec![any], vec![lane(LpPcEffect::FateCounterSlot(0))]);
                let n = activated(d, "{5}", true, vec![], vec![lane(LpPcEffect::DestroyNonlandWithoutFateThenClear)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // ---- exert as a mana-ability cost ----
        "Arena of Glory" => s(
            &[
                "This land enters tapped unless you control a Mountain.",
                "{T}: Add {R}.",
                "{R}, {T}, Exert this land: Add {R}{R}. If any of that mana is spent on a creature spell, it gains haste until end of turn.",
            ],
            |d, _| {
                d.enters_tapped_unless = Some(["Mountain", "Mountain"]);
                let red = ManaSource::of(&[Color::Red]);
                d.mana = Some(red);
                // The player chooses to activate it (a mana ability, CR 605.3a), never auto-payment.
                let rr = vec![Effect::AddMana { color: Color::Red, n: 2 }, lane(LpPcEffect::ExertSelfHasteRed)];
                activated(d, "{R}", true, vec![], rr);
            },
        ),
        // ---- fuse ----
        "Wear // Tear" => s(
            &["Destroy target artifact.", "Fuse", "Split: Destroy target enchantment.", "Split: Fuse"],
            |d, _| {
                let enchantment = Filter { artifacts: false, ..ARTIFACT_OR_ENCHANTMENT };
                spell(d, vec![ARTIFACT], vec![Effect::Destroy(0)]); // Wear
                omen(d, Ability::new(vec![enchantment], vec![Effect::Destroy(0)])); // Tear
                // Fused from hand: Wear's cost plus Tear's ({W}), both halves (CR 702.102b-d).
                d.lp_pc.fuse = true;
                d.kicker = ManaCost::parse("{W}");
                d.kicked_spell = Some(Ability::new(vec![ARTIFACT, enchantment], vec![Effect::Destroy(0), Effect::Destroy(1)]));
            },
        ),
        _ => None,
    }
}

pub const PG_P3_MISC_SCRIPTED: &[&str] = &[
    "Strionic Resonator",
    "Weaver of Harmony",
    "Regal Behemoth",
    "Zhur-Taa Druid",
    "Oblivion Stone",
    "Arena of Glory",
    "Wear // Tear",
    "Relic of Legends",
    "The Celestus",
    "Naya Charm",
    "Collective Defiance",
    "Airbender Ascension",
    "Avatar's Wrath",
];
