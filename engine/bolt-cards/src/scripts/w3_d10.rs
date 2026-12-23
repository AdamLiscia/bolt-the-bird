//! Cards push 3, desktop lane D10: NL precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_d10.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::S13Effect;
use bolt_core::LpPaEffect;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Fallowsage" => s(&["Whenever this creature becomes tapped, you may draw a card."], |d, _| {
            may(d, When::BecomesTapped, vec![], vec![draw(1)]);
        }),
        "Dominate" => s(&["Gain control of target creature with mana value X or less."], |d, _| {
            let f = Filter { mana_value_at_most_x: true, ..CREATURE };
            spell(d, vec![f], vec![Effect::LaneLpPa(LpPaEffect::GainControl(0))]);
        }),
        // The paid mana ability as Planar Nexus'.
        "Conduit Pylons" => s(
            &["When this land enters, surveil 1.", "{T}: Add {C}.", "{1}, {T}: Add one mana of any color."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Surveil { n: 1 }]);
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let any = ManaSource::of(&Color::ALL);
                d.paid_mana = Some((ManaCost::parse("{1}").expect("a mana cost"), [any, ManaSource::default()]));
            },
        ),
        // As Spectral Flight; flash is a keyword line.
        "Epic Proportions" => s(&["Enchant creature", "Enchanted creature gets +5/+5 and has trample."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            attached(d, false, 5, 5, Keywords::TRAMPLE);
        }),
        "Goblin Medics" => s(&["Whenever this creature becomes tapped, it deals 1 damage to any target."], |d, _| {
            on(d, When::BecomesTapped, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
        }),
        "Lessons from Life" => s(
            &["Draw three cards. You may put a land card from your hand onto the battlefield tapped."],
            |d, _| spell(d, vec![], vec![draw(3), Effect::MayPutLandFromHandTapped]),
        ),
        // The delayed trigger as End-Blaze Epiphany's.
        "Fight for the Throne" => s(
            &["Put a +1/+1 counter on target creature you control. Then it fights target creature an opponent controls. When the creature an opponent controls dies this turn, if you control your commander, you become the monarch."],
            |d, _| {
                let n = d.triggers.len();
                spell(
                    d,
                    vec![YOUR_CREATURE, OPP_CREATURE],
                    vec![
                        Effect::Counters { slot: 0, n: 1 },
                        Effect::FightBetween { a: 0, b: 1 },
                        Effect::DelayedWhenSlotDiesThisTurn { slot: 1, trigger: n },
                    ],
                );
                conditional(d, When::Never, Condition::ControlCommander, vec![], vec![Effect::BecomeMonarch]);
            },
        ),
        // As Angel of Vitality.
        "Honor Troll" => s(
            &[
                "If you would gain life, you gain that much life plus 1 instead.",
                "This creature gets +2/+1 as long as you have 25 or more life.",
            ],
            |d, _| {
                d.lp_a.life_gain_plus_one = true;
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("a static");
                (st.power, st.toughness) = (2, 1);
                st.condition = Some(StaticCondition::LifeAtLeast(25));
            },
        ),
        // As Abzan Falconer.
        "Abzan Battle Priest" => s(
            &["Outlast {W}", "Each creature you control with a +1/+1 counter on it has lifelink."],
            |d, _| {
                let n = activated(d, "{W}", true, vec![], vec![Effect::CountersSelf { n: 1 }]);
                d.activated[n].sorcery = true;
                static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::LIFELINK);
            },
        ),
        // Each mode alone, or both together, as Soul Manipulation.
        "Artistic Refusal" => s(
            &["Convoke", "Choose one or both —", "• Counter target spell.", "• Draw two cards, then discard a card."],
            |d, _| {
                d.mana_ext.convoke = true;
                modes(
                    d,
                    vec![
                        Ability::new(vec![SPELL], vec![Effect::Counter(0)]),
                        Ability::new(vec![], vec![draw(2), discard(1)]),
                        Ability::new(vec![SPELL], vec![Effect::Counter(0), draw(2), discard(1)]),
                    ],
                );
            },
        ),
        // It targets, so it isn't a mana ability (CR 605.1a): it uses the stack.
        "Red Death, Shipwrecker" => s(
            &["Alluring Eyes — {T}: Goad target creature an opponent controls. That player draws a card. You add {R}."],
            |d, _| {
                let effects = vec![
                    Effect::Goad(0),
                    Effect::Draw { who: Who::ControllerOf(0), n: 1 },
                    Effect::AddMana { color: Color::Red, n: 1 },
                ];
                activated(d, "", true, vec![OPP_CREATURE], effects);
            },
        ),
        "Act of Aggression" => s(
            &["Gain control of target creature an opponent controls until end of turn. Untap that creature. It gains haste until end of turn."],
            |d, _| {
                let effects = vec![
                    Effect::GainControlUntilEot(0),
                    Effect::UntapTarget(0),
                    Effect::Grant { slot: 0, keywords: Keywords::HASTE },
                ];
                spell(d, vec![OPP_CREATURE], effects);
            },
        ),
        _ => None,
    }
}

pub const W3_D10_SCRIPTED: &[&str] = &[
    "Fallowsage",
    "Dominate",
    "Conduit Pylons",
    "Epic Proportions",
    "Goblin Medics",
    "Lessons from Life",
    "Fight for the Throne",
    "Honor Troll",
    "Abzan Battle Priest",
    "Artistic Refusal",
    "Red Death, Shipwrecker",
    "Act of Aggression",
];
