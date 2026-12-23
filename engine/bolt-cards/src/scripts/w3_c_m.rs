//! Cards push 3, lane C_M: the power-up cards (engine/bolt-core/src/game/w3c_m.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_c_m.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::W3cMEffect;

/// "Power-up — [cost]: ..." (once only, cheaper by its mana cost the turn it entered).
fn power_up(d: &mut CardDef, cost: &str, ability: Ability) {
    let n = activated(d, cost, false, vec![], vec![]);
    d.activated[n].ability = ability;
    d.activated[n].w3c_m_power_up = true;
}

fn no_target(effects: Vec<Effect>) -> Ability {
    Ability::new(vec![], effects)
}

const fn lane(e: W3cMEffect) -> Effect {
    Effect::LaneW3cM(e)
}

/// "Put `n` +1/+1 counters on [this]", if it's still the same permanent. (`put!(1; more)`: and those
/// effects on it.)
macro_rules! put {
    ($n:literal $(; $more:expr)*) => {{
        const ON_IT: &[Effect] = &[Effect::CountersSelf { n: $n } $(, $more)*];
        lane(W3cMEffect::OnSameSource(ON_IT))
    }};
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Aerial Doombot" => s(&["Power-up — {5}{U}: Put three +1/+1 counters on this creature."], |d, _| {
            power_up(d, "{5}{U}", no_target(vec![put!(3)]));
        }),
        "Brave Brawler" => s(&["Power-up — {4}{W}: Put two +1/+1 counters on this creature."], |d, _| {
            power_up(d, "{4}{W}", no_target(vec![put!(2)]));
        }),
        "Serpent Specialist" => s(&["Power-up — {3}{G}: Put two +1/+1 counters on this creature."], |d, _| {
            power_up(d, "{3}{G}", no_target(vec![put!(2)]));
        }),
        "Volcanic Villain" => s(&["Power-up — {5}{R}: Put two +1/+1 counters on this creature."], |d, _| {
            power_up(d, "{5}{R}", no_target(vec![put!(2)]));
        }),
        "Bold Biochemist" => s(&["Power-up — {5}{U}: Put a +1/+1 counter on this creature and draw two cards."], |d, _| {
            power_up(d, "{5}{U}", no_target(vec![put!(1), draw(2)]));
        }),
        "Ninja of the Hand" => s(&["Power-up — {4}{B}: Each opponent discards a card. Put a +1/+1 counter on this creature."], |d, _| {
            let discard = Effect::Discard { who: Who::EachOpponent, n: 1 };
            power_up(d, "{4}{B}", no_target(vec![discard, put!(1)]));
        }),
        "Captain Marvel, Earth's Protector" => s(&["Power-up — {5}{W}{W}: Put a +1/+1 counter and an indestructible counter on Captain Marvel."], |d, _| {
            power_up(d, "{5}{W}{W}", no_target(vec![put!(1; Effect::KeywordCounterSelf(Keywords::INDESTRUCTIBLE))]));
        }),
        "Hercules, Prince of Power" => s(&["Power-up — {4}{G}: Put a +1/+1 counter on Hercules. He gains vigilance, indestructible, and haste until end of turn."], |d, _| {
            power_up(d, "{4}{G}", no_target(vec![put!(1;
                Effect::GrantSelf { keywords: Keywords::VIGILANCE };
                Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE };
                Effect::GrantSelf { keywords: Keywords::HASTE })]));
        }),
        "Quicksilver, Brash Blur" => s(
            &[
                "If Quicksilver, Brash Blur is in your opening hand, you may begin the game with him on the battlefield.",
                "Power-up — {4}{R}: Put a +1/+1 counter and a double strike counter on Quicksilver.",
            ],
            |d, _| {
                d.zones.w3c_m.may_begin_on_battlefield = true;
                power_up(d, "{4}{R}", no_target(vec![put!(1; Effect::KeywordCounterSelf(Keywords::DOUBLE_STRIKE))]));
            },
        ),
        "Abomination, Terrifying Titan" => s(
            &["Power-up — {5}{R/G}{R/G}: Put a +1/+1 counter on Abomination. He fights up to one target creature an opponent controls."],
            |d, _| {
                let fight = up_to(vec![OPP_CREATURE], vec![put!(1), lane(W3cMEffect::FightSlot(0))]);
                power_up(d, "{5}{R/G}{R/G}", fight);
            },
        ),
        "She-Hulk, Jade Defender" => s(
            &["Power-up — {4}{G}{G}: Destroy up to one target artifact or enchantment. Put a +1/+1 counter on She-Hulk."],
            |d, _| {
                let destroy = up_to(vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0), put!(1)]);
                power_up(d, "{4}{G}{G}", destroy);
            },
        ),
        "Unliving Legionnaire" => s(
            &["Power-up — {5}{B}{B}: Return up to one target creature card from your graveyard to your hand. Put two +1/+1 counters on this creature."],
            |d, _| {
                let back = up_to(vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0), put!(2)]);
                power_up(d, "{5}{B}{B}", back);
            },
        ),
        "Stature, Size Shifter" => s(
            &["Stature can't be blocked if her power is 1 or less.", "Power-up — {X}{U}{U}: Put X +1/+1 counters on Stature."],
            |d, _| {
                d.zones.w3c_m.unblockable_at_power = Some(1);
                power_up(d, "{X}{U}{U}", no_target(vec![lane(W3cMEffect::CountersX)]));
            },
        ),
        "Viv Vision, Teen Synthezoid" => s(
            &[
                "Cybernetic Senses — Whenever Viv Vision attacks, draw a card if her power is 4 or greater.",
                "Power-up — {7}: Put two +1/+1 counters on Viv Vision.",
            ],
            |d, _| {
                on(d, When::Attacks, vec![], vec![lane(W3cMEffect::StopUnlessSourcePower(4)), draw(1)]);
                power_up(d, "{7}", no_target(vec![put!(2)]));
            },
        ),
        "Human Torch, Johnny Storm" => s(
            &[
                "Whenever you draw a card, if you control another Hero, Human Torch deals 1 damage to target opponent.",
                "Power-up — {6}{R}: Put three +1/+1 counters on Human Torch.",
            ],
            |d, _| {
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let hero = Condition::ControlAnother("Hero".into());
                conditional(d, When::YouDraw, hero, vec![opponent], vec![damage(1, Recipient::Target(0))]);
                power_up(d, "{6}{R}", no_target(vec![put!(3)]));
            },
        ),
        "Hulk, Gamma Goliath" => s(
            &["Power-up abilities of other creatures you control cost {3} less to activate.", "Power-up — {6}{R}{G}: Put five +1/+1 counters on Hulk."],
            |d, _| {
                d.zones.w3c_m.others_cost_less = 3;
                power_up(d, "{6}{R}{G}", no_target(vec![put!(5)]));
            },
        ),
        "Wonder Man, Hollywood Hero" => s(
            &["Each power-up ability of permanents you control can be activated an additional time.", "Power-up — {5}{R}{R}: Put two +1/+1 counters on Wonder Man."],
            |d, _| {
                d.zones.w3c_m.additional_activation = true;
                power_up(d, "{5}{R}{R}", no_target(vec![put!(2)]));
            },
        ),
        "Kang the Conqueror" => s(
            &["Power-up — {5}{U}{U}{U}: Put a +1/+1 counter on Kang. Take an extra turn after this one. During that turn, power-up abilities can't be activated."],
            |d, _| {
                power_up(d, "{5}{U}{U}{U}", no_target(vec![put!(1), lane(W3cMEffect::ExtraTurnWithoutPowerUps)]));
            },
        ),
        "Thanos, the Mad Titan" => s(
            &["Power-up — {C}{W}{U}{B}{R}{G}: Put two +1/+1 counters on Thanos. Choose odd or even. Destroy each other creature with mana value of the chosen quality."],
            |d, _| {
                let snap = lane(W3cMEffect::DestroyEachOtherCreatureOddOrEven);
                power_up(d, "{C}{W}{U}{B}{R}{G}", no_target(vec![put!(2), snap]));
            },
        ),
        "Loki Laufeyson" => s(
            &[
                "{1}, {T}: When you next cast an instant or sorcery spell with mana value less than or equal to Loki's power this turn, copy that spell. You may choose new targets for the copy.",
                "Power-up — {4}{R}: Put two +1/+1 counters on Loki.",
            ],
            |d, _| {
                on(d, When::Never, vec![], vec![Effect::CopySpellNewTargets]); // trigger 0, the delayed one
                activated(d, "{1}", true, vec![], vec![lane(W3cMEffect::NextInstantOrSorceryUpToPower(0))]);
                power_up(d, "{4}{R}", no_target(vec![put!(2)]));
            },
        ),
        "Nick Fury, Agent of S.H.I.E.L.D." => s(
            &["Power-up — {W}{U}{B}{R}{G}: Put two +1/+1 counters on Nick Fury, then look at the top seven cards of your library. You may put a Hero, Equipment, or Vehicle card from among them onto the battlefield. If it's a double-faced card, you may transform it. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 7,
                    pick: Pick::SubtypesAny(&["Hero", "Equipment", "Vehicle"]),
                    chosen_to: LookTo::Battlefield,
                    rest_to: LookRest::BottomRandom,
                };
                let effects = vec![put!(2), lane(W3cMEffect::NoteTop(7)), look, lane(W3cMEffect::MayTransformPut)];
                power_up(d, "{W}{U}{B}{R}{G}", no_target(effects));
            },
        ),
        "Pet Avengers" => s(
            &["Power-up — {6}{G}: Put a +1/+1 counter on this creature and create a 3/2 white Hero creature token with vigilance."],
            |d, t| {
                let hero = Effect::CreateToken {
                    who: Who::You,
                    def: t.grown("hero_3_2_white_vigilance"),
                    n: 1,
                };
                power_up(d, "{6}{G}", no_target(vec![put!(1), hero]));
            },
        ),
        "White Tiger, Ava Ayala" => s(
            &["Power-up — {5}{G}: Put a +1/+1 counter on White Tiger and create The Tiger God, a legendary 4/4 green Cat God creature token with \"The Tiger God can't be blocked by more than one creature.\""],
            |d, t| {
                let god = Effect::CreateToken {
                    who: Who::You,
                    def: t.grown("the_tiger_god"),
                    n: 1,
                };
                power_up(d, "{5}{G}", no_target(vec![put!(1), god]));
            },
        ),
        "Ultron Drone" => s(
            &["Power-up — {6}: Put two +1/+1 counters on this creature and create a 2/2 colorless Robot Villain artifact creature token."],
            |d, t| {
                let robot = Effect::CreateToken {
                    who: Who::You,
                    def: t.grown("robot_villain_2_2_artifact"),
                    n: 1,
                };
                power_up(d, "{6}", no_target(vec![put!(2), robot]));
            },
        ),
        _ => None,
    }
}

pub const W3_C_M_SCRIPTED: &[&str] = &[
    "Aerial Doombot",
    "Brave Brawler",
    "Serpent Specialist",
    "Volcanic Villain",
    "Bold Biochemist",
    "Ninja of the Hand",
    "Captain Marvel, Earth's Protector",
    "Hercules, Prince of Power",
    "Quicksilver, Brash Blur",
    "Abomination, Terrifying Titan",
    "She-Hulk, Jade Defender",
    "Unliving Legionnaire",
    "Stature, Size Shifter",
    "Viv Vision, Teen Synthezoid",
    "Human Torch, Johnny Storm",
    "Hulk, Gamma Goliath",
    "Wonder Man, Hollywood Hero",
    "Kang the Conqueror",
    "Thanos, the Mad Titan",
    "Loki Laufeyson",
    "Nick Fury, Agent of S.H.I.E.L.D.",
    "Pet Avengers",
    "White Tiger, Ava Ayala",
    "Ultron Drone",
];
