//! Cards push 5, lane attack: the parked cards core lane attack's pieces unlock (bolt-core
//! game/w5c_attack.rs): graveyard card kinds ("artifact or enchantment card", "creature or
//! planeswalker card", "basic land card", "Aura or Equipment card"), "dealt damage this turn" for
//! players too, a must pick from your graveyard, "you may sacrifice another creature or artifact"
//! and "pay {2} and sacrifice a token", surveil X, and "destroy that creature at end of combat".
//! Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_attack.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cBAct, W3cBEffect, W3cBWho};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cAWhat as What, W3cAWho as W,
};
use bolt_core::{W5cAttackAct, W5cAttackEffect, W5cAttackOnly, W5cAttackWhen, W5cSmallKinds, W5cSmallWhen};

/// No card kind (built on with struct update syntax).
const NO_KINDS: W5cSmallKinds = W5cSmallKinds {
    land: false,
    creature: false,
    artifact: false,
    enchantment: false,
    planeswalker: false,
    instant: false,
    sorcery: false,
    subtypes: &[],
};
const ARTIFACT_OR_ENCHANTMENT_CARD: W5cSmallKinds = W5cSmallKinds {
    artifact: true,
    enchantment: true,
    ..NO_KINDS
};
const CREATURE_OR_PLANESWALKER_CARD: W5cSmallKinds = W5cSmallKinds {
    creature: true,
    planeswalker: true,
    ..NO_KINDS
};
const CREATURE_OR_ARTIFACT: W5cSmallKinds = W5cSmallKinds {
    creature: true,
    artifact: true,
    ..NO_KINDS
};

fn attack(e: W5cAttackEffect) -> Effect {
    Effect::LaneW5cAttack(e)
}

/// Count on resolution, then do it (game/w3c_a.rs).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// Surveil X, X `n` as it resolves.
fn surveil(n: N) -> Effect {
    attack(W5cAttackEffect::Surveil(Box::leak(Box::new(n))))
}

/// "Target [kinds] card from your graveyard".
const fn your_graveyard(only: W5cAttackOnly) -> Filter {
    Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        graveyard: Some(false),
        controller: Controller::You,
        w5c_attack: only,
        ..Filter::ANY
    }
}

const fn cards(k: W5cSmallKinds) -> W5cAttackOnly {
    W5cAttackOnly::Cards(k)
}

/// "You may `act`. If you do, `then`." (lane B's `May` with this lane's payment)
fn may_pay(act: W5cAttackAct, then: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::May {
        who: W3cBWho::You,
        act: W3cBAct::W5cAttack(act),
        then: then.leak(),
        otherwise: &[],
    })
}

/// "You may sacrifice another creature or artifact. If you do, `then`."
fn may_sacrifice_another(then: Vec<Effect>) -> Effect {
    may_pay(W5cAttackAct::SacrificeAnother(CREATURE_OR_ARTIFACT), then)
}

fn enchant_creature(d: &mut CardDef) {
    d.aura = true;
    d.spell = Some(Ability::new(vec![CREATURE], vec![]));
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- graveyard card kinds ----
        "Hanna, Ship's Navigator" => s(
            &["{1}{W}{U}, {T}: Return target artifact or enchantment card from your graveyard to your hand."],
            |d, _| {
                let card = your_graveyard(cards(ARTIFACT_OR_ENCHANTMENT_CARD));
                activated(d, "{1}{W}{U}", true, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        "Argivian Find" => s(
            &["Return target artifact or enchantment card from your graveyard to your hand."],
            |d, _| spell(d, vec![your_graveyard(cards(ARTIFACT_OR_ENCHANTMENT_CARD))], vec![Effect::Bounce(0)]),
        ),
        // "Each of up to two target creatures": two different creatures (one "target" word).
        "White Widow, Free Agent" => s(
            &[
                "When White Widow enters, choose one \u{2014}",
                "\u{2022} Put a +1/+1 counter on each of up to two target creatures.",
                "\u{2022} Return target artifact or enchantment card from your graveyard to your hand.",
            ],
            |d, _| {
                let counters = up_to(
                    vec![CREATURE, CREATURE],
                    vec![Effect::Counters { slot: 0, n: 1 }, Effect::Counters { slot: 1, n: 1 }],
                );
                let card = your_graveyard(cards(ARTIFACT_OR_ENCHANTMENT_CARD));
                let back = Ability::new(vec![card], vec![Effect::Bounce(0)]);
                on_modal(d, When::Enters, None, vec![counters, back]);
            },
        ),
        // The Golem goes to the target's controller as it last existed, even if it wasn't destroyed
        // (lane A's `W::Slot`); no target, no Golem.
        "Cavalier of Dawn" => s(
            &[
                "When this creature enters, destroy up to one target nonland permanent. Its controller creates a 3/3 colorless Golem artifact creature token.",
                "When this creature dies, return target artifact or enchantment card from your graveyard to your hand.",
            ],
            |d, t| {
                let nonland = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    nonland_permanents: true,
                    controller: Controller::Any,
                    ..Filter::ANY
                };
                let golem = t.grown("golem_3_3_artifact");
                let effects = vec![
                    W3cAEffect::Destroy(On::Slot(0)).effect(),
                    run(N::Fixed(1), Do::Tokens { who: W::Slot(0), def: golem }),
                ];
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![nonland], effects) });
                let card = your_graveyard(cards(ARTIFACT_OR_ENCHANTMENT_CARD));
                on(d, When::Dies, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        "Treasury Thrull" => s(
            &[
                "Extort",
                "Whenever this creature attacks, you may return target artifact, creature, or enchantment card from your graveyard to your hand.",
            ],
            |d, _| {
                extort(d);
                let k = W5cSmallKinds { artifact: true, creature: true, enchantment: true, ..NO_KINDS };
                may(d, When::Attacks, vec![your_graveyard(cards(k))], vec![Effect::Bounce(0)]);
            },
        ),
        "Emergency Weld" => s(
            &["Return target artifact or creature card from your graveyard to your hand. Create a 1/1 colorless Soldier artifact creature token."],
            |d, t| {
                let make = Effect::CreateToken { who: Who::You, def: t.soldier_artifact, n: 1 };
                spell(d, vec![your_graveyard(cards(CREATURE_OR_ARTIFACT))], vec![Effect::Bounce(0), make]);
            },
        ),
        "Ragamuffin Raptor" => s(
            &["When this creature enters, return up to one target creature or Food card from your graveyard to your hand."],
            |d, _| {
                let k = W5cSmallKinds { creature: true, subtypes: &["Food"], ..NO_KINDS };
                let ability = up_to(vec![your_graveyard(cards(k))], vec![Effect::Bounce(0)]);
                d.triggers.push(Trigger { when: When::Enters, ability });
            },
        ),
        // The Aura case: its owner (you) picks what it enters attached to (CR 303.4f).
        "Repair and Recharge" => s(
            &["Return target artifact, enchantment, or planeswalker card from your graveyard to the battlefield. Create a tapped Powerstone token."],
            |d, t| {
                let k = W5cSmallKinds { artifact: true, enchantment: true, planeswalker: true, ..NO_KINDS };
                let effects = vec![attack(W5cAttackEffect::ToBattlefield(0)), Effect::CreateTokensTapped { def: t.powerstone, n: 1 }];
                spell(d, vec![your_graveyard(cards(k))], effects);
            },
        ),
        "Harnessed Snubhorn" => s(
            &[
                "Whenever this creature deals combat damage to a player, return target artifact or enchantment card from your graveyard to the battlefield.",
            ],
            |d, _| {
                let card = your_graveyard(cards(ARTIFACT_OR_ENCHANTMENT_CARD));
                on(d, When::DealsCombatDamageToPlayer, vec![card], vec![attack(W5cAttackEffect::ToBattlefield(0))]);
            },
        ),
        "Seedship Broodtender" => s(
            &[
                "When this creature enters, mill three cards.",
                "{3}{B}{G}, Sacrifice this creature: Return target creature or Spacecraft card from your graveyard to the battlefield. Activate only as a sorcery.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 3 }]);
                let k = W5cSmallKinds { creature: true, subtypes: &["Spacecraft"], ..NO_KINDS };
                let back = vec![attack(W5cAttackEffect::ToBattlefield(0))];
                let n = activated(d, "{3}{B}{G}", false, vec![your_graveyard(cards(k))], back);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "The Eldest Reborn" => s(
            &[
                "I \u{2014} Each opponent sacrifices a creature or planeswalker of their choice.",
                "II \u{2014} Each opponent discards a card.",
                "III \u{2014} Put target creature or planeswalker card from a graveyard onto the battlefield under your control.",
            ],
            |d, _| {
                chapter(d, 1, Ability::new(vec![], vec![Effect::EachOpponentSacrificesCreatureOrPlaneswalker]));
                chapter(d, 2, Ability::new(vec![], vec![Effect::Discard { who: Who::EachOpponent, n: 1 }]));
                let card = Filter {
                    controller: Controller::Any,
                    ..your_graveyard(cards(CREATURE_OR_PLANESWALKER_CARD))
                };
                chapter(d, 3, Ability::new(vec![card], vec![Effect::Reanimate(0)]));
            },
        ),
        // "One or two target ... cards": two different cards (one "target" word), the second optional.
        "Archenemy's Charm" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Exile target creature or planeswalker.",
                "\u{2022} Return one or two target creature and/or planeswalker cards from your graveyard to your hand.",
                "\u{2022} Put two +1/+1 counters on target creature you control. It gains lifelink until end of turn.",
            ],
            |d, _| {
                let permanent = Filter { players: false, ..Filter::ANY };
                let exile = Ability::new(vec![permanent], vec![Effect::Exile(0)]);
                let card = your_graveyard(cards(CREATURE_OR_PLANESWALKER_CARD));
                let mut back = Ability::new(vec![card, card], vec![Effect::Bounce(0), Effect::Bounce(1)]);
                back.min_targets = Some(1);
                let grow = Ability::new(
                    vec![YOUR_CREATURE],
                    vec![Effect::Counters { slot: 0, n: 2 }, Effect::Grant { slot: 0, keywords: Keywords::LIFELINK }],
                );
                modes(d, vec![exile, back, grow]);
            },
        ),
        "Groundskeeper" => s(
            &["{1}{G}: Return target basic land card from your graveyard to your hand."],
            |d, _| {
                activated(d, "{1}{G}", false, vec![your_graveyard(W5cAttackOnly::BasicLand)], vec![Effect::Bounce(0)]);
            },
        ),
        "Brotherhood Outcast" => s(
            &[
                "When this creature enters, choose one \u{2014}",
                "\u{2022} Return target Aura or Equipment card with mana value 3 or less from your graveyard to the battlefield.",
                "\u{2022} Put a shield counter on target creature.",
            ],
            |d, _| {
                let k = W5cSmallKinds { subtypes: &["Aura", "Equipment"], ..NO_KINDS };
                let card = Filter { max_mana_value: Some(3), ..your_graveyard(cards(k)) };
                let back = Ability::new(vec![card], vec![attack(W5cAttackEffect::ToBattlefield(0))]);
                let shield = Ability::new(vec![CREATURE], vec![Effect::LaneW3cK(bolt_core::effect::W3cKEffect::ShieldCounterOnSlot(0))]);
                on_modal(d, When::Enters, None, vec![back, shield]);
            },
        ),
        "Kirri, Talented Sprout" => s(
            &[
                "Other Plants and Treefolk you control get +2/+0.",
                "At the beginning of each of your postcombat main phases, return target Plant, Treefolk, or land card from your graveyard to your hand.",
            ],
            |d, _| {
                d.statics.push(Static {
                    subtype: None,
                    lose_abilities: false,
                    base_pt: None,
                    protection: [false; 5],
                    scale: None,
                    scope: Scope::W5cSmallYourEither("Plant", "Treefolk", true),
                    your_turn_only: false,
                    condition: None,
                    power: 2,
                    toughness: 0,
                    keywords: Keywords::NONE,
                    set_colors: None,
                    becomes_land: false,
                });
                let k = W5cSmallKinds { land: true, subtypes: &["Plant", "Treefolk"], ..NO_KINDS };
                on(d, When::PostcombatMainYourTurn, vec![your_graveyard(cards(k))], vec![Effect::Bounce(0)]);
            },
        ),
        // ---- a must pick from your graveyard ----
        "Tomb Fortress" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {B}.",
                "{2}{B}{B}{B}, {T}, Exile this land: Mill four cards, then return a creature card from your graveyard to the battlefield. Activate only as a sorcery.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Black]));
                let effects = vec![
                    Effect::Mill { who: Who::You, n: 4 },
                    attack(W5cAttackEffect::ReturnCreatureToBattlefield),
                ];
                let n = activated(d, "{2}{B}{B}{B}", true, vec![], effects);
                d.activated[n].exile_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        // ---- dealt damage this turn ----
        "Needle Drop" => s(
            &["Needle Drop deals 1 damage to any target that was dealt damage this turn.", "Draw a card."],
            |d, _| {
                let target = Filter { w5c_attack: W5cAttackOnly::DealtDamageThisTurn, ..Filter::ANY };
                spell(d, vec![target], vec![damage(1, Recipient::Target(0)), draw(1)]);
            },
        ),
        "Swift Demise" => s(
            &["Swift Demise deals 1 damage to target creature. Then destroy each creature you don't control that was dealt damage this turn."],
            |d, _| {
                let effects = vec![
                    damage(1, Recipient::Target(0)),
                    attack(W5cAttackEffect::DestroyOpponentsCreaturesDealtDamage),
                ];
                spell(d, vec![CREATURE], effects);
            },
        ),
        // ---- you may sacrifice another creature or artifact ----
        "Namazu Trader" => s(
            &[
                "When this creature enters, you lose 1 life and create a Treasure token.",
                "Whenever this creature attacks, you may sacrifice another creature or artifact. If you do, surveil 2.",
            ],
            |d, t| {
                let enters = vec![
                    Effect::LoseLife { who: Who::You, n: 1 },
                    Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 },
                ];
                on(d, When::Enters, vec![], enters);
                on(d, When::Attacks, vec![], vec![may_sacrifice_another(vec![Effect::Surveil { n: 2 }])]);
            },
        ),
        "Beetle-Headed Merchants" => s(
            &["Whenever this creature attacks, you may sacrifice another creature or artifact. If you do, draw a card and put a +1/+1 counter on this creature."],
            |d, _| {
                let then = vec![draw(1), Effect::CountersSelf { n: 1 }];
                on(d, When::Attacks, vec![], vec![may_sacrifice_another(then)]);
            },
        ),
        "Swarm Culler" => s(
            &[
                "Whenever this creature becomes tapped, you may sacrifice another creature or artifact. If you do, draw a card.",
            ],
            |d, _| on(d, When::BecomesTapped, vec![], vec![may_sacrifice_another(vec![draw(1)])]),
        ),
        "Comet Crawler" => s(
            &[
                "Whenever this creature attacks, you may sacrifice another creature or artifact. If you do, this creature gets +2/+0 until end of turn.",
            ],
            |d, _| {
                let then = vec![Effect::PumpSelf { power: 2, toughness: 0 }];
                on(d, When::Attacks, vec![], vec![may_sacrifice_another(then)]);
            },
        ),
        "Automated Warfare System" => s(
            &[
                "Whenever this creature attacks, you may sacrifice another creature or artifact. If you do, draw a card.",
            ],
            |d, _| on(d, When::Attacks, vec![], vec![may_sacrifice_another(vec![draw(1)])]),
        ),
        // "Pay {2} and sacrifice a token" is one choice: the mana, then the token.
        "Killer Service" => s(
            &[
                "When this enchantment enters, create a number of Food tokens equal to the number of opponents you have.",
                "At the beginning of your end step, you may pay {2} and sacrifice a token. If you do, create a 4/4 green Rhino Warrior creature token.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![run(N::OpponentCount, Do::Tokens { who: W::You, def: t.food })]);
                let rhino = Effect::CreateToken { who: Who::You, def: t.grown("rhino_warrior_4_4_green"), n: 1 };
                let cost = ManaCost::parse("{2}").expect("cost");
                let pay = may_pay(W5cAttackAct::PayAndSacrificeToken(cost), vec![rhino]);
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![pay]);
            },
        ),
        // ---- surveil X ----
        "Cerebral Download" => s(
            &["Surveil X, where X is the number of artifacts you control. Then draw three cards."],
            |d, _| {
                let artifacts = N::Permanents(W::You, What { artifact: true, ..What::ANY });
                spell(d, vec![], vec![surveil(artifacts), draw(3)]);
            },
        ),
        // The lone attacker is the trigger's object; X counts every counter on it as it resolves.
        "Spider-Man Noir" => s(
            &[
                "Whenever a creature you control attacks alone, put a +1/+1 counter on it. Then surveil X, where X is the number of counters on it.",
            ],
            |d, _| {
                let alone = When::W4cP910(bolt_core::W4cP910When::AttacksAlone {
                    what: bolt_core::W4cP910What::Any,
                    or_this: false,
                });
                let effects = vec![run(N::Fixed(1), Do::Counters(On::Extra)), surveil(N::Extra(Stat::AnyCounters))];
                on(d, alone, vec![], effects);
            },
        ),
        // The evasion as Beloved Princess's (core lane small2).
        "Lydia Frye" => s(
            &[
                "Lydia Frye can't be blocked by creatures with power 3 or greater.",
                "At the beginning of your end step, surveil X, where X is the number of tapped Assassins you control.",
            ],
            |d, _| {
                d.lp_pb.w5c_small.unblockable_by_power_at_least = Some(3);
                let assassins = N::Permanents(W::You, What { subtypes: &["Assassin"], tapped: true, ..What::ANY });
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![surveil(assassins)]);
            },
        ),
        // ---- combat ----
        // The delayed trigger (CR 603.7) goes on the stack as the end of combat step begins, through
        // Sosuke's list; "that creature" isn't targeted.
        "Ohran Viper" => s(
            &[
                "Whenever this creature deals combat damage to a creature, destroy that creature at end of combat.",
                "Whenever this creature deals combat damage to a player, you may draw a card.",
            ],
            |d, _| {
                let that = Filter { triggering: true, ..CREATURE };
                on(d, When::Never, vec![that], vec![Effect::Destroy(0)]);
                let trigger = d.triggers.len() - 1;
                let hit = When::LaneW5cAttack(W5cAttackWhen::DealsCombatDamageToCreature);
                on(d, hit, vec![that], vec![attack(W5cAttackEffect::DestroyAtEndOfCombat { slot: 0, trigger })]);
                may(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1)]);
            },
        ),
        // The granted trigger as an Aura's "whenever enchanted creature attacks alone" (core lane
        // small3); "you" is the creature's controller, the active player while it attacks.
        "Idolized" => s(
            &[
                "Enchant creature",
                "Enchanted creature has \"Whenever this creature attacks alone, it gets +X/+X until end of turn, where X is the number of nonland permanents you control.\"",
            ],
            |d, _| {
                enchant_creature(d);
                let nonland = N::Permanents(W::Active, What { nonland: true, ..What::ANY });
                let pump = run(nonland, Do::Pump { on: On::Extra, power: 1, toughness: 1 });
                on(d, When::LaneW5cSmall(W5cSmallWhen::AttachedAttacksAlone), vec![], vec![pump]);
            },
        ),
        _ => None,
    }
}

/// Extort (CR 702.101), as lane AD's: "Whenever you cast a spell, you may pay {W/B}. If you do,
/// each opponent loses 1 life and you gain that much life."
fn extort(d: &mut CardDef) {
    let pay = Effect::MayPay(ManaCost::parse("{W/B}").expect("cost"));
    let drain = vec![
        pay,
        Effect::MpPb(bolt_core::MpPbEffect::ExtortDrain),
        Effect::LoseLife {
            who: Who::EachOpponent,
            n: 1,
        },
        Effect::GainLife { who: Who::You, n: 1 },
    ];
    on(d, When::YouCast, vec![], drain);
}

pub const W5_ATTACK_SCRIPTED: &[&str] = &[
    "Hanna, Ship's Navigator",
    "Argivian Find",
    "White Widow, Free Agent",
    "Cavalier of Dawn",
    "Treasury Thrull",
    "Emergency Weld",
    "Ragamuffin Raptor",
    "Repair and Recharge",
    "Harnessed Snubhorn",
    "Seedship Broodtender",
    "The Eldest Reborn",
    "Archenemy's Charm",
    "Groundskeeper",
    "Brotherhood Outcast",
    "Kirri, Talented Sprout",
    "Tomb Fortress",
    "Needle Drop",
    "Swift Demise",
    "Namazu Trader",
    "Beetle-Headed Merchants",
    "Swarm Culler",
    "Comet Crawler",
    "Automated Warfare System",
    "Killer Service",
    "Cerebral Download",
    "Spider-Man Noir",
    "Lydia Frye",
    "Ohran Viper",
    "Idolized",
];
