//! Cards push 3, lane C_J: sneak on permanent spells, and the other sneak cards (bolt-core
//! game/w3c_j.rs). Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_c_j.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpPbEffect, W3cBCond, W3cBEffect, W3cJEffect};

/// "Sneak {cost}" on a permanent, or on a spell with targets (CR 702.190).
fn sneak(d: &mut CardDef, cost: &str) {
    d.lp_pb.sneak = ManaCost::parse(cost);
    d.zones.w3c_j.sneak = true;
}

fn lane(e: W3cJEffect) -> Vec<Effect> {
    vec![Effect::LaneW3cJ(e)]
}

fn boost(scope: Scope, power: i32, keywords: Keywords, scale: Option<bolt_core::effect::Scale>) -> Static {
    Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale,
        scope,
        your_turn_only: false,
        condition: None,
        power,
        toughness: 0,
        keywords,
        set_colors: None,
        becomes_land: false,
    }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Instants and sorceries.
        "Donatello's Technique" => s(&["Sneak {U}", "Draw two cards."], |d, _| {
            d.lp_pb.sneak = ManaCost::parse("{U}");
            spell(d, vec![], vec![draw(2)]);
        }),
        "Jennika's Technique" => s(
            &["Sneak {R}", "Jennika's Technique deals 2 damage to each creature."],
            |d, _| {
                d.lp_pb.sneak = ManaCost::parse("{R}");
                spell(d, vec![], vec![damage(2, Recipient::EachCreature { without_flying: false })]);
            },
        ),
        // "Choose one or both": both is the third mode; its two "target" words may name the same
        // creature (CR 115.3), so the second filter differs only to make them two words.
        "Karai's Technique" => s(
            &[
                "Sneak {W}{B}",
                "Choose one or both \u{2014}",
                "\u{2022} Target creature gets +3/+3 until end of turn.",
                "\u{2022} Target creature gets -3/-3 until end of turn.",
            ],
            |d, _| {
                sneak(d, "{W}{B}");
                let pump = |slot, n| Effect::Pump { slot, power: n, toughness: n };
                let second_word = Filter { creature_min_power: Some(i32::MIN), ..CREATURE };
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE], vec![pump(0, 3)]),
                        Ability::new(vec![CREATURE], vec![pump(0, -3)]),
                        Ability::new(vec![CREATURE, second_word], vec![pump(0, 3), pump(1, -3)]),
                    ],
                );
            },
        ),
        "Michelangelo's Technique" => s(
            &[
                "Sneak {3}{G}",
                "Look at the top eight cards of your library. Put up to two creature cards with total mana value 6 or less from among them onto the battlefield and the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                d.lp_pb.sneak = ManaCost::parse("{3}{G}");
                let look = W3cJEffect::TopCreaturesTotalManaValue { look: 8, up_to: 2, total: 6 };
                spell(d, vec![], lane(look));
            },
        ),
        "Raphael's Technique" => s(
            &["Sneak {2}{R}", "Each player may discard their hand and draw seven cards."],
            |d, _| {
                d.lp_pb.sneak = ManaCost::parse("{2}{R}");
                spell(d, vec![], lane(W3cJEffect::EachMayDiscardHandDraw(7)));
            },
        ),
        "Shredder's Technique" => s(
            &[
                "Sneak {B}",
                "Destroy target creature or enchantment. If an enchantment was destroyed this way, you lose 2 life.",
            ],
            |d, _| {
                sneak(d, "{B}");
                let target = Filter { enchantments: true, ..CREATURE };
                spell(d, vec![target], lane(W3cJEffect::DestroyLoseLifeIfEnchantment { slot: 0, life: 2 }));
            },
        ),
        "The Last Ronin's Technique" => s(
            &[
                "Sneak {1}{W}",
                "Create three 1/1 white Ninja Turtle Spirit creature tokens. If this spell's sneak cost was paid, they enter tapped and attacking.",
            ],
            |d, t| {
                sneak(d, "{1}{W}");
                let def = t.grown("ninja_turtle_spirit_1_1_white");
                let mut effects = vec![Effect::CreateToken { who: Who::You, def, n: 3 }];
                effects.extend(lane(W3cJEffect::CreatedAttackIfSneaked));
                spell(d, vec![], effects);
            },
        ),
        // Permanents.
        "Dark Leo & Shredder" => s(
            &[
                "Sneak {W}{B}",
                "Attacking Ninjas you control have deathtouch.",
                "Whenever Dark Leo & Shredder deal combat damage to a player, create a 1/1 black Ninja creature token. Then if you control five or more Ninjas, that player loses half their life, rounded up.",
            ],
            |d, t| {
                sneak(d, "{W}{B}");
                static_on(d, Scope::W3cJYourAttackingSubtype("Ninja"), false, Keywords::DEATHTOUCH);
                d.zones.w3c_j.about_damaged_player = true;
                let ninja = Effect::CreateToken { who: Who::You, def: t.grown("ninja_1_1_black"), n: 1 };
                // Counted once the token is there.
                let five = W3cBCond::Holds(Condition::ControlSubtypeAtLeast("Ninja", 5));
                let lose = Effect::LaneLpPb(LpPbEffect::GrowLoseHalfLife(Who::OpponentThatPlayer));
                let half = Effect::LaneW3cB(W3cBEffect::If {
                    cond: Box::leak(Box::new(five)),
                    then: vec![lose].leak(),
                    otherwise: &[],
                });
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![ninja, half]);
            },
        ),
        "Donatello, Gadget Master" => s(
            &[
                "Sneak {1}{U}",
                "Whenever Donatello deals combat damage to a player, create a token that's a copy of target artifact you control.",
            ],
            |d, _| {
                sneak(d, "{1}{U}");
                let yours = ARTIFACT.controlled_by(Controller::You);
                let copy = Effect::TokenCopyOfSlot { slot: 0, subtype: None, nonlegendary: false };
                on(d, When::DealsCombatDamageToPlayer, vec![yours], vec![copy]);
            },
        ),
        "Elektra, Daughter of the Hand" => s(
            &[
                "Sneak {1}{B}{B}",
                "When Elektra enters, destroy target creature an opponent controls with power 3 or less.",
            ],
            |d, _| {
                sneak(d, "{1}{B}{B}");
                let small = Filter { creature_max_power: Some(3), ..OPP_CREATURE };
                on(d, When::Enters, vec![small], vec![Effect::Destroy(0)]);
            },
        ),
        "Foot Ninjas" => s(&["Sneak {3}{W/B}", "When this creature enters, you gain 3 life."], |d, _| {
            sneak(d, "{3}{W/B}");
            on(d, When::Enters, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]);
        }),
        "Karai, Future of the Foot" => s(
            &[
                "Sneak {2}{W}{B}",
                "Whenever Karai deals combat damage to a player, return target creature card from your graveyard to your hand. If her sneak cost was paid this turn, instead return that card to the battlefield.",
            ],
            |d, _| {
                sneak(d, "{2}{W}{B}");
                let card = graveyard_cards(true, Controller::You);
                on(
                    d,
                    When::DealsCombatDamageToPlayer,
                    vec![card],
                    lane(W3cJEffect::ReturnToHandOrBattlefieldIfSneaked(0)),
                );
            },
        ),
        // "Each other creature you control": the count includes Leonardo, so one is taken off.
        "Leonardo, Big Brother" => s(
            &["Sneak {W}", "Leonardo gets +1/+0 for each other creature you control."],
            |d, _| {
                sneak(d, "{W}");
                let all = Some(bolt_core::effect::Scale::PerCreatureYouControl);
                d.statics.push(boost(Scope::This, 1, Keywords::NONE, all));
                d.statics.push(boost(Scope::This, -1, Keywords::NONE, None));
            },
        ),
        "Leonardo, Cutting Edge" => s(
            &["Sneak {W}", "Whenever you gain life, put a +1/+1 counter on Leonardo."],
            |d, _| {
                sneak(d, "{W}");
                on(d, When::YouGainLife, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Leonardo, Leader in Blue" => s(
            &[
                "Sneak {3}{W}{W}",
                "When Leonardo enters, if his sneak cost was paid, creatures you control get +2/+0 until end of turn.",
                "{1}{W}: Leonardo gains first strike until end of turn.",
            ],
            |d, _| {
                sneak(d, "{3}{W}{W}");
                let team = Effect::PumpAll { who: Who::You, power: 2, toughness: 0 };
                on_if(d, Condition::W3cJSneakPaid, vec![], vec![team]);
                let first = Effect::GrantSelf { keywords: Keywords::FIRST_STRIKE };
                activated(d, "{1}{W}", false, vec![], vec![first]);
            },
        ),
        "Leonardo, Sewer Samurai" => s(
            &[
                "Sneak {2}{W}{W}",
                "During your turn, you may cast creature spells with power or toughness 1 or less from your graveyard. If you cast a spell this way, that creature enters with a finality counter on it.",
            ],
            |d, _| {
                sneak(d, "{2}{W}{W}");
                d.zones.w3c_j.small_creatures_from_graveyard = Some(1);
            },
        ),
        "Michelangelo, Improviser" => s(
            &[
                "Sneak {2}{G}{G}",
                "Whenever Michelangelo deals combat damage to a player, you may put a creature card and/or a land card from your hand onto the battlefield.",
            ],
            |d, _| {
                sneak(d, "{2}{G}{G}");
                on(d, When::DealsCombatDamageToPlayer, vec![], lane(W3cJEffect::CreatureAndOrLandFromHand));
            },
        ),
        "Ninja Teen" => s(
            &[
                "Whenever a creature you control leaves the battlefield, each opponent loses 1 life.",
                "{1}{B}: Level 2",
                "Creatures you control get +1/+0 and have menace.",
                "{B}: Level 3",
                "Creature cards in your graveyard have sneak {3}{B}.",
                "You may cast creature spells from your graveyard using their sneak abilities.",
            ],
            |d, _| {
                let drain = Effect::LoseLife { who: Who::EachOpponent, n: 1 };
                on(d, When::CreatureYouControlLeavesBattlefield, vec![], vec![drain]);
                for (level, cost) in [(2, "{1}{B}"), (3, "{B}")] {
                    let n = activated(d, cost, false, vec![], vec![Effect::ClassLevelUp(level)]);
                    d.activated[n].sorcery = true;
                    d.activated[n].level_up_to = level;
                }
                let mut team = boost(Scope::YourCreatures, 1, Keywords::MENACE, None);
                team.condition = Some(StaticCondition::ClassLevelAtLeast(2));
                d.statics.push(team);
                d.zones.w3c_j.level3_graveyard_sneak = ManaCost::parse("{3}{B}");
            },
        ),
        "Oroku Saki, Shredder Rising" => s(
            &[
                "Sneak {1}{B}",
                "Whenever Oroku Saki deals combat damage to a player, you draw a card and lose 1 life.",
            ],
            |d, _| {
                sneak(d, "{1}{B}");
                let lose = Effect::LoseLife { who: Who::You, n: 1 };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1), lose]);
            },
        ),
        "Raphael, the Nightwatcher" => s(
            &["Sneak {1}{R}{R}", "Attacking creatures you control have double strike."],
            |d, _| {
                sneak(d, "{1}{R}{R}");
                static_on(d, Scope::YourAttackingCreatures, false, Keywords::DOUBLE_STRIKE);
            },
        ),
        "Shark Shredder, Killer Clone" => s(
            &[
                "Sneak {3}{B}{B}",
                "Whenever Shark Shredder deals combat damage to a player, put up to one target creature card from that player's graveyard onto the battlefield under your control. It enters tapped and attacking that player.",
            ],
            |d, _| {
                sneak(d, "{3}{B}{B}");
                d.zones.w3c_j.about_damaged_player = true;
                let theirs = Filter { lppa_about_controls: true, ..graveyard_cards(true, Controller::Any) };
                d.triggers.push(Trigger {
                    when: When::DealsCombatDamageToPlayer,
                    ability: up_to(vec![theirs], lane(W3cJEffect::ReanimateAttackingThatPlayer(0))),
                });
            },
        ),
        "Shredder, Unrelenting" => s(
            &[
                "Sneak {3}{B}",
                "Whenever Shredder enters or attacks, another target creature you control gains deathtouch until end of turn.",
            ],
            |d, _| {
                sneak(d, "{3}{B}");
                let another = Filter { other: true, ..YOUR_CREATURE };
                let grant = Effect::Grant { slot: 0, keywords: Keywords::DEATHTOUCH };
                on(d, When::Enters, vec![another], vec![grant]);
                on(d, When::Attacks, vec![another], vec![grant]);
            },
        ),
        "Splinter, Hamato Yoshi" => s(&["Sneak {B}", "Other Ninjas you control get +1/+1."], |d, _| {
            sneak(d, "{B}");
            lord(d, "Ninja");
        }),
        "Turncoat Kunoichi" => s(
            &[
                "Sneak {2}{W}{B}",
                "When this creature enters, choose target creature an opponent controls. Exile that creature until this creature leaves the battlefield. If this creature's sneak cost was paid, instead exile the chosen creature.",
            ],
            |d, _| {
                sneak(d, "{2}{W}{B}");
                on(
                    d,
                    When::Enters,
                    vec![OPP_CREATURE],
                    lane(W3cJEffect::ExileUntilLeavesOrForGoodIfSneaked(0)),
                );
            },
        ),
        _ => None,
    }
}

pub const W3_C_J_SCRIPTED: &[&str] = &[
    "Donatello's Technique",
    "Jennika's Technique",
    "Karai's Technique",
    "Michelangelo's Technique",
    "Raphael's Technique",
    "Shredder's Technique",
    "Donatello, Gadget Master",
    "Elektra, Daughter of the Hand",
    "Foot Ninjas",
    "Karai, Future of the Foot",
    "Leonardo, Big Brother",
    "Leonardo, Cutting Edge",
    "Leonardo, Leader in Blue",
    "Leonardo, Sewer Samurai",
    "Michelangelo, Improviser",
    "Ninja Teen",
    "Oroku Saki, Shredder Rising",
    "Raphael, the Nightwatcher",
    "Shark Shredder, Killer Clone",
    "Shredder, Unrelenting",
    "Splinter, Hamato Yoshi",
    "Turncoat Kunoichi",
    "Dark Leo & Shredder",
    "The Last Ronin's Technique",
];
