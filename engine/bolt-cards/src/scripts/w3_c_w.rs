//! Push 3 core, lane W: the teamwork cards, on bolt-core's game/w3c_w.rs.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_c_w.rs.
//!
//! Known caps, all accepted (more in game/w3c_w.rs):
//! - Teamwork isn't offered if the first 256 sets of creatures tried all leave the mana unpayable.
//! - Cruel Alliance and Too Evil to Stay Dead cast from a graveyard need a target that's legal
//!   without teamwork.
//! - Earth's Mightiest Heroes: the creatures enter one after another.
//! - The modal cards (Atlantis Attacks, Go Nuts!, HULK SMASH!, Murdock's Crusade, Widow's Bite) given
//!   flashback and cast without teamwork do nothing until lane bugs' fix for every modal spell
//!   ("a modal spell cast with flashback has its mode chosen") is merged.

use super::*;
use bolt_core::{LpPdCheck, W3cWEffect};

/// Teamwork `n`: `with` is what the spell does if it was cast using teamwork (`d.spell`, or one of
/// `d.modes`, if it wasn't).
fn teamwork(d: &mut CardDef, n: u8, with: Ability) {
    d.zones.w3c_w_teamwork = n;
    d.kicked_spell = Some(with);
}

/// A second "target creature" that may be the same creature as the first (CR 115.3): the filter
/// differs only so that the slots are two words.
const SECOND_CREATURE: Filter = Filter {
    creature_min_power: Some(i32::MIN),
    ..CREATURE
};

const CHOOSE: &str = "Choose one. If this spell was cast using teamwork, choose both instead.";

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Agent Maria Hill" => s(
            &["Whenever Agent Maria Hill becomes tapped to pay a teamwork cost, put a +1/+1 counter on her and draw a card."],
            |d, _| on(d, When::W3cWTappedForTeamwork, vec![], vec![Effect::CountersSelf { n: 1 }, draw(1)]),
        ),
        "Atlantis Attacks" => s(
            &[
                "Teamwork 4",
                CHOOSE,
                "\u{2022} Target player creates a 6/5 blue Leviathan creature token with hexproof.",
                "\u{2022} Return one or two target nonland permanents to their owners' hands.",
            ],
            |d, t| {
                let nonland = Filter { controller: Controller::Any, ..OPP_NONLAND };
                let def = t.grown("leviathan_6_5_blue_hexproof");
                let leviathan = Effect::CreateToken { who: Who::TargetPlayer(0), def, n: 1 };
                let mut bounce = Ability::new(vec![nonland; 2], vec![Effect::Bounce(0), Effect::Bounce(1)]);
                bounce.min_targets = Some(1);
                modes(d, vec![Ability::new(vec![Filter::PLAYER], vec![leviathan]), bounce]);
                // The "one or two" come last, so the second one is optional.
                let mut both = Ability::new(
                    vec![Filter::PLAYER, nonland, nonland],
                    vec![leviathan, Effect::Bounce(1), Effect::Bounce(2)],
                );
                both.min_targets = Some(2);
                teamwork(d, 4, both);
            },
        ),
        "Cruel Alliance" => s(
            &[
                "Teamwork 2",
                "Exile target creature with mana value 3 or less. If this spell was cast using teamwork, instead exile target creature and you gain 3 life.",
            ],
            |d, _| {
                let small = Filter { max_mana_value: Some(3), ..CREATURE };
                // Cap: with flashback, not offered when only a bigger creature is there.
                spell(d, vec![small], vec![Effect::Exile(0)]);
                let gain = Effect::GainLife { who: Who::You, n: 3 };
                teamwork(d, 2, Ability::new(vec![CREATURE], vec![Effect::Exile(0), gain]));
            },
        ),
        "Earth's Mightiest Heroes" => s(
            &[
                "Teamwork 5",
                "Reveal the top eight cards of your library. You may put a creature card from among them onto the battlefield. If this spell was cast using teamwork, put any number of creature cards from among them onto the battlefield instead. Put the rest into your graveyard.",
            ],
            |d, _| {
                let one = Effect::LookAtTop {
                    n: 8,
                    pick: Pick::CreatureManaValueAtMost(u32::MAX), // any creature card
                    chosen_to: LookTo::Battlefield,
                    rest_to: LookRest::Graveyard,
                };
                spell(d, vec![], vec![one]);
                // Cap: the creatures enter one after another, not together.
                let any = Effect::LaneW3cW(W3cWEffect::RevealTopPutCreatures { n: 8 });
                teamwork(d, 5, Ability::new(vec![], vec![any]));
            },
        ),
        "Go Nuts!" => s(
            &[
                "Teamwork 3",
                CHOOSE,
                "\u{2022} Put a +1/+1 counter on target creature.",
                "\u{2022} Target creature you control fights target creature an opponent controls.",
            ],
            |d, _| {
                let counter = Effect::Counters { slot: 0, n: 1 };
                let fight = |a, b| Effect::FightBetween { a, b };
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE], vec![counter]),
                        Ability::new(vec![YOUR_CREATURE, OPP_CREATURE], vec![fight(0, 1)]),
                    ],
                );
                let both = vec![CREATURE, YOUR_CREATURE, OPP_CREATURE];
                teamwork(d, 3, Ability::new(both, vec![counter, fight(1, 2)]));
            },
        ),
        "HULK SMASH!" => s(
            &[
                "Teamwork 4",
                CHOOSE,
                "\u{2022} Destroy target noncreature artifact.",
                "\u{2022} Target creature you control deals damage equal to its power to target creature an opponent controls.",
            ],
            |d, _| {
                let artifact = Filter { noncreature: true, ..ARTIFACT };
                let bite = |from, to| Effect::Bite { from, to };
                modes(
                    d,
                    vec![
                        Ability::new(vec![artifact], vec![Effect::Destroy(0)]),
                        Ability::new(vec![YOUR_CREATURE, OPP_CREATURE], vec![bite(0, 1)]),
                    ],
                );
                let both = vec![artifact, YOUR_CREATURE, OPP_CREATURE];
                teamwork(d, 4, Ability::new(both, vec![Effect::Destroy(0), bite(1, 2)]));
            },
        ),
        "Helicarrier Strike" => s(
            &[
                "Teamwork 2",
                "Helicarrier Strike deals 2 damage to target attacking or blocking creature. If this spell was cast using teamwork, it deals 4 damage to that creature instead.",
            ],
            |d, _| {
                let fighting = Filter { lpo_attacking_or_blocking: true, ..CREATURE };
                spell(d, vec![fighting], vec![damage(2, Recipient::Target(0))]);
                teamwork(d, 2, Ability::new(vec![fighting], vec![damage(4, Recipient::Target(0))]));
            },
        ),
        "Murdock's Crusade" => s(
            &[
                "Teamwork 4",
                CHOOSE,
                "\u{2022} Street Justice \u{2014} Exile target creature with toughness 4 or greater.",
                "\u{2022} Legal Justice \u{2014} Exile target enchantment with mana value 4 or greater.",
            ],
            |d, _| {
                let tough = Filter { lp_pd_check: LpPdCheck::W3cWToughnessAtLeast4, ..CREATURE };
                let enchantment = Filter { artifacts: false, enchantments: true, min_mana_value: Some(4), ..ARTIFACT };
                modes(
                    d,
                    vec![
                        Ability::new(vec![tough], vec![Effect::Exile(0)]),
                        Ability::new(vec![enchantment], vec![Effect::Exile(0)]),
                    ],
                );
                let both = vec![Effect::Exile(0), Effect::Exile(1)];
                teamwork(d, 4, Ability::new(vec![tough, enchantment], both));
            },
        ),
        "Repulsor Blast" => s(
            &[
                "Teamwork 2",
                "Repulsor Blast deals 5 damage to target creature. If this spell was cast using teamwork, it also deals 2 damage to that creature's controller.",
            ],
            |d, _| {
                let five = damage(5, Recipient::Target(0));
                spell(d, vec![CREATURE], vec![five]);
                let two = Effect::LaneW3cW(W3cWEffect::DamageSlotController { slot: 0, n: 2 });
                teamwork(d, 2, Ability::new(vec![CREATURE], vec![five, two]));
            },
        ),
        "Team Tactics" => s(
            &[
                "Teamwork 1",
                "Target creature gains double strike until end of turn. If this spell was cast using teamwork, that creature also gains trample until end of turn.",
            ],
            |d, _| {
                let double = Keywords::DOUBLE_STRIKE;
                let grant = |keywords| vec![Effect::Grant { slot: 0, keywords }];
                spell(d, vec![CREATURE], grant(double));
                teamwork(d, 1, Ability::new(vec![CREATURE], grant(double.with(Keywords::TRAMPLE))));
            },
        ),
        "Too Evil to Stay Dead" => s(
            &[
                "Teamwork 4",
                "Choose target creature card in your graveyard with mana value 4 or less. If this spell was cast using teamwork, instead choose target creature card in your graveyard. Return the chosen card to the battlefield.",
            ],
            |d, _| {
                let any = graveyard_cards(true, Controller::You);
                let small = Filter { max_mana_value: Some(4), ..any };
                // Cap: with flashback, not offered when only a bigger creature card is there.
                spell(d, vec![small], vec![Effect::Reanimate(0)]);
                teamwork(d, 4, Ability::new(vec![any], vec![Effect::Reanimate(0)]));
            },
        ),
        "We Say Thee Nay!" => s(
            &[
                "Teamwork 2",
                "Counter target spell unless its controller pays {2}. Counter that spell unless its controller pays {4} instead if this spell was cast using teamwork.",
            ],
            |d, _| {
                // The second number is the one paid for a spell cast using teamwork.
                let counter = vec![Effect::CounterUnlessPays(0, 2, 4)];
                spell(d, vec![SPELL], counter.clone());
                teamwork(d, 2, Ability::new(vec![SPELL], counter));
            },
        ),
        "Widow's Bite" => s(
            &[
                "Teamwork 3",
                CHOOSE,
                "\u{2022} Target creature gains deathtouch until end of turn.",
                "\u{2022} Target creature gets -2/-2 until end of turn.",
            ],
            |d, _| {
                let touch = Effect::Grant { slot: 0, keywords: Keywords::DEATHTOUCH };
                let shrink = |slot| Effect::Pump { slot, power: -2, toughness: -2 };
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE], vec![touch]),
                        Ability::new(vec![CREATURE], vec![shrink(0)]),
                    ],
                );
                let both = vec![CREATURE, SECOND_CREATURE];
                teamwork(d, 3, Ability::new(both, vec![touch, shrink(1)]));
            },
        ),
        _ => None,
    }
}

pub const W3_C_W_SCRIPTED: &[&str] = &[
    "Agent Maria Hill",
    "Atlantis Attacks",
    "Cruel Alliance",
    "Earth's Mightiest Heroes",
    "Go Nuts!",
    "HULK SMASH!",
    "Helicarrier Strike",
    "Murdock's Crusade",
    "Repulsor Blast",
    "Team Tactics",
    "Too Evil to Stay Dead",
    "We Say Thee Nay!",
    "Widow's Bite",
];
