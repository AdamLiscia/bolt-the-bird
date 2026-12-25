//! Cards push 5, core lane cond: the cards its pieces unlock (bolt-core game/w5c_cond.rs):
//! target checks, cost reductions by target or by condition, intervening "if" conditions (the
//! monarch, negations, life and creature comparisons), last-known X and "unless they're mana
//! abilities". Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests:
//! tests/w5_cond.rs (cards) and tests/w5_core_cond.rs (the pieces).
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWho as W,
};
use bolt_core::{
    W3cBCond, W3cBEffect, W3cDAmount, W3cDCond, W3cDSpellCost, W3cDSpells, W5cCondCheck, W5cCondCost,
    W5cCondEffect, W5cCondIf,
};

const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

const NONLAND_PERMANENT: Filter = Filter {
    controller: Controller::Any,
    ..OPP_NONLAND
};

/// "target creature with toughness 4 or greater".
const TOUGH_CREATURE: Filter = Filter {
    w5c_cond: W5cCondCheck::ToughnessAtLeast(4),
    ..CREATURE
};

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

fn lane(e: W5cCondEffect) -> Effect {
    Effect::LaneW5cCond(e)
}

fn cond(c: W5cCondIf) -> Condition {
    Condition::W5cCond(c)
}

fn not(c: Condition) -> Condition {
    Condition::W5cCondNot(Box::new(c))
}

/// "This spell costs {n} less to cast if ..." (lane D's reduction with this lane's condition).
fn less_if(d: &mut CardDef, n: u8, c: W5cCondCost) {
    d.mana_ext.w3c_d.reduction = Some(W3cDAmount::If(W3cDCond::W5cCond(c), n));
}

/// "... if it targets [check]".
fn less_if_targets(d: &mut CardDef, n: u8, check: W5cCondCheck) {
    less_if(d, n, W5cCondCost::Targets(check));
}

/// A W3cB branch on a condition: `then` if it holds as this resolves, else `otherwise`.
fn when(c: W3cBCond, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(c)),
        then: then.leak(),
        otherwise: otherwise.leak(),
    })
}

/// "Cycling {cost}" (as pg_d1's).
fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- "target creature with toughness 4 or greater" (Filter::w5c_cond) ----
        "Valorous Stance" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Target creature gains indestructible until end of turn.",
                "\u{2022} Destroy target creature with toughness 4 or greater.",
            ],
            |d, _| {
                let indestructible = Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE };
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE], vec![indestructible]),
                        Ability::new(vec![TOUGH_CREATURE], vec![Effect::Destroy(0)]),
                    ],
                );
            },
        ),
        "Destroy Evil" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Destroy target creature with toughness 4 or greater.",
                "\u{2022} Destroy target enchantment.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![TOUGH_CREATURE], vec![Effect::Destroy(0)]),
                        Ability::new(vec![ENCHANTMENT], vec![Effect::Destroy(0)]),
                    ],
                );
            },
        ),
        "Surgical Precision" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Destroy target creature with toughness 4 or greater. You gain 1 life.",
                "\u{2022} You draw a card and gain 2 life.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![TOUGH_CREATURE], vec![Effect::Destroy(0), gain(1)]),
                        Ability::new(vec![], vec![draw(1), gain(2)]),
                    ],
                );
            },
        ),
        // Cycling as Moaning Wall's.
        "Gallant Strike" => s(
            &["Destroy target creature with toughness 4 or greater.", "Cycling {2}"],
            |d, _| {
                spell(d, vec![TOUGH_CREATURE], vec![Effect::Destroy(0)]);
                cycling(d, "{2}");
            },
        ),
        // "Activate only if" as Rivendell's (`lpa_only_if`); the four mana as Cascading Cataracts'
        // five (a mana ability activated at priority, each mana of any color as it's spent).
        "Baxter Building" => s(
            &[
                "{T}: Add {C}.",
                "{4}, {T}: Add four mana in any combination of colors.",
                "{4}, {T}: Draw a card. Activate only if you control a creature with toughness 4 or greater.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                activated(d, "{4}", true, vec![], vec![Effect::AddManaAnyColor; 4]);
                let n = activated(d, "{4}", true, vec![], vec![draw(1)]);
                d.activated[n].lpa_only_if = Some(cond(W5cCondIf::ControlCreatureToughnessAtLeast(4)));
            },
        ),
        // ---- "target spell that targets you or a permanent you control" ----
        "Hindering Light" => s(
            &["Counter target spell that targets you or a permanent you control.", "Draw a card."],
            |d, _| {
                let f = Filter { w5c_cond: W5cCondCheck::TargetsYouOrYourPermanent, ..SPELL };
                spell(d, vec![f], vec![Effect::Counter(0), draw(1)]);
            },
        ),
        // ---- the monarch as an intervening "if" (CR 603.4) ----
        // The return as Courier Bat's; the drain as Cauldron of Essence's.
        "Grave Venerations" => s(
            &[
                "When this enchantment enters, you become the monarch.",
                "At the beginning of your end step, if you're the monarch, return up to one target creature card from your graveyard to your hand.",
                "Whenever a creature you control dies, each opponent loses 1 life and you gain 1 life.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
                let mut a = up_to(vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]);
                a.condition = Some(cond(W5cCondIf::YouAreMonarch));
                d.triggers.push(Trigger { when: When::EndStep { your_turn_only: true }, ability: a });
                let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, gain(1)];
                on(d, When::CreatureYouControlDies, vec![], drain);
            },
        ),
        // Flying from its oracle keywords; the Dragon as Kiora's (red 5/5 flier).
        "Skyline Despot" => s(
            &[
                "When this creature enters, you become the monarch.",
                "At the beginning of your upkeep, if you're the monarch, create a 5/5 red Dragon creature token with flying.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
                let dragon = Effect::CreateToken { who: Who::You, def: t.red_dragon_5, n: 1 };
                let monarch = cond(W5cCondIf::YouAreMonarch);
                conditional(d, When::Upkeep { your_turn_only: true }, monarch, vec![], vec![dragon]);
            },
        ),
        // Not an intervening "if": the target is chosen either way and the monarch decides where it
        // goes as it resolves (W3cB's resolution check).
        "Court of Ardenvale" => s(
            &[
                "When this enchantment enters, you become the monarch.",
                "At the beginning of your upkeep, return target permanent card with mana value 3 or less from your graveyard to your hand. If you're the monarch, return that permanent card to the battlefield instead.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
                let card = Filter {
                    permanent_cards: true,
                    max_mana_value: Some(3),
                    ..graveyard_cards(false, Controller::You)
                };
                let back = when(W3cBCond::YouAreMonarch, vec![Effect::Reanimate(0)], vec![Effect::Bounce(0)]);
                on(d, When::Upkeep { your_turn_only: true }, vec![card], vec![back]);
            },
        ),
        // ---- negated conditions ----
        // "That player" is the active player (lane A's `W3cAWho::Active`): each end step, the
        // player whose turn it is, its controller included.
        "Titan Hunter" => s(
            &[
                "At the beginning of each player's end step, if no creatures died this turn, this creature deals 4 damage to that player.",
                "{1}{B}, Sacrifice a creature: You gain 4 life.",
            ],
            |d, _| {
                let hit = run(N::Fixed(4), Do::Damage(To::Players(W::Active)));
                let none_died = not(Condition::CreatureDiedThisTurn);
                conditional(d, When::EndStep { your_turn_only: false }, none_died, vec![], vec![hit]);
                let n = activated(d, "{1}{B}", false, vec![], vec![gain(4)]);
                d.activated[n].sacrifice_creature = true;
            },
        ),
        // The Pest as Beledros Witherbloom's; "plus 1" as Cleric Class's.
        "Pest Rescuer" => s(
            &[
                "At the beginning of each upkeep, if you don't control a Pest creature token, create a 1/1 black and green Pest creature token with \"When this token dies, you gain 1 life.\"",
                "If you would gain life, you gain that much life plus 1 instead.",
            ],
            |d, t| {
                let none = not(cond(W5cCondIf::ControlCreatureTokenWithSubtype("Pest")));
                let pest = Effect::CreateToken { who: Who::You, def: t.pest, n: 1 };
                conditional(d, When::Upkeep { your_turn_only: false }, none, vec![], vec![pest]);
                d.lp_a.life_gain_plus_one = true;
            },
        ),
        // ---- life and creature comparisons with other players ----
        // "Then if": a resolution branch (W3cB) after the life gain; rebound as Fantastic
        // Elasticity's, last.
        "Survival Cache" => s(
            &[
                "You gain 2 life. Then if you have more life than an opponent, draw a card.",
                "Rebound",
            ],
            |d, _| {
                let more = W3cBCond::Holds(cond(W5cCondIf::MoreLifeThanAnOpponent));
                spell(d, vec![], vec![gain(2), when(more, vec![draw(1)], vec![]), Effect::Rebound]);
            },
        ),
        // Flying from its oracle keywords; the Angel is the 3/3 white flier (The Book of Exalted
        // Deeds').
        "Linvala, the Preserver" => s(
            &[
                "When Linvala enters, if an opponent has more life than you, you gain 5 life.",
                "When Linvala enters, if an opponent controls more creatures than you, create a 3/3 white Angel creature token with flying.",
            ],
            |d, t| {
                on_if(d, cond(W5cCondIf::OpponentHasMoreLife), vec![], vec![gain(5)]);
                let angel = Effect::CreateToken { who: Who::You, def: t.angel_3, n: 1 };
                on_if(d, cond(W5cCondIf::OpponentControlsMoreCreatures), vec![], vec![angel]);
            },
        ),
        // ---- "costs {N} less to cast if it targets ..." (lane D, by target) ----
        "Price of Fame" => s(
            &[
                "This spell costs {2} less to cast if it targets a legendary creature.",
                "Destroy target creature.",
                "Surveil 2.",
            ],
            |d, _| {
                less_if_targets(d, 2, W5cCondCheck::LegendaryCreature);
                spell(d, vec![CREATURE], vec![Effect::Destroy(0), Effect::Surveil { n: 2 }]);
            },
        ),
        // The counter and fight as Hunt the Weak's.
        "Savage Stomp" => s(
            &[
                "This spell costs {2} less to cast if it targets a Dinosaur you control.",
                "Put a +1/+1 counter on target creature you control. Then that creature fights target creature you don't control.",
            ],
            |d, _| {
                less_if_targets(d, 2, W5cCondCheck::YourAnyOf(&["Dinosaur"]));
                let effects = vec![Effect::Counters { slot: 0, n: 1 }, Effect::FightBetween { a: 0, b: 1 }];
                spell(d, vec![YOUR_CREATURE, OPP_CREATURE], effects);
            },
        ),
        // Twice its power as lane A's count of the creature dealing the damage (Fall of the
        // Hammer's `DamageBy`).
        "Animist's Might" => s(
            &[
                "This spell costs {2} less to cast if it targets a legendary creature you control.",
                "Target creature you control deals damage equal to twice its power to target creature or planeswalker you don't control.",
            ],
            |d, _| {
                less_if_targets(d, 2, W5cCondCheck::YourLegendaryCreature);
                let victim = Filter { planeswalkers: true, ..OPP_CREATURE };
                let hit = run(N::Times(2, &N::It(Stat::Power)), Do::DamageBy(On::Slot(0), To::Slot(1)));
                spell(d, vec![YOUR_CREATURE, victim], vec![hit]);
            },
        ),
        // The fight as Khalni Ambush's.
        "Titanic Brawl" => s(
            &[
                "This spell costs {1} less to cast if it targets a creature you control with a +1/+1 counter on it.",
                "Target creature you control fights target creature you don't control.",
            ],
            |d, _| {
                less_if_targets(d, 1, W5cCondCheck::YourCreatureWithPlusCounter);
                spell(d, vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::FightBetween { a: 0, b: 1 }]);
            },
        ),
        // The bite as Tenderize's.
        "Run Over" => s(
            &[
                "This spell costs {1} less to cast if it targets a Mount or Vehicle you control.",
                "Target creature you control deals damage equal to its power to target creature an opponent controls.",
            ],
            |d, _| {
                less_if_targets(d, 1, W5cCondCheck::YourAnyOf(&["Mount", "Vehicle"]));
                spell(d, vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::Bite { from: 0, to: 1 }]);
            },
        ),
        "Ephara's Dispersal" => s(
            &[
                "This spell costs {2} less to cast if it targets an attacking creature.",
                "Return target creature to its owner's hand. Surveil 2.",
            ],
            |d, _| {
                less_if_targets(d, 2, W5cCondCheck::AttackingCreature);
                spell(d, vec![CREATURE], vec![Effect::Bounce(0), Effect::Surveil { n: 2 }]);
            },
        ),
        // The -4/-0 as Chilling Trap's.
        "Depower" => s(
            &[
                "This spell costs {2} less to cast if it targets an attacking creature.",
                "Target creature gets -4/-0 until end of turn.",
                "Draw a card.",
            ],
            |d, _| {
                less_if_targets(d, 2, W5cCondCheck::AttackingCreature);
                spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: -4, toughness: 0 }, draw(1)]);
            },
        ),
        // The owner's choice as Unlucky Drop's (`Effect::Tuck`).
        "Run Behind" => s(
            &[
                "This spell costs {1} less to cast if it targets an attacking creature.",
                "Target creature's owner puts it on their choice of the top or bottom of their library.",
            ],
            |d, _| {
                less_if_targets(d, 1, W5cCondCheck::AttackingCreature);
                spell(d, vec![CREATURE], vec![Effect::Tuck(0)]);
            },
        ),
        "Uneasy Partings" => s(
            &[
                "This spell costs {1} less to cast if it targets an attacking nontoken creature.",
                "Target creature's owner puts it on their choice of the top or bottom of their library.",
            ],
            |d, _| {
                less_if_targets(d, 1, W5cCondCheck::AttackingNontokenCreature);
                spell(d, vec![CREATURE], vec![Effect::Tuck(0)]);
            },
        ),
        "Out of Air" => s(
            &["This spell costs {2} less to cast if it targets a creature spell.", "Counter target spell."],
            |d, _| {
                less_if_targets(d, 2, W5cCondCheck::CreatureSpell);
                spell(d, vec![SPELL], vec![Effect::Counter(0)]);
            },
        ),
        // The pump and indestructible as Unlikely Aid's.
        "Dark Endurance" => s(
            &[
                "This spell costs {1} less to cast if it targets a blocking creature.",
                "Target creature gets +2/+0 and gains indestructible until end of turn.",
            ],
            |d, _| {
                less_if_targets(d, 1, W5cCondCheck::BlockingCreature);
                let effects = vec![
                    Effect::Pump { slot: 0, power: 2, toughness: 0 },
                    Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE },
                ];
                spell(d, vec![CREATURE], effects);
            },
        ),
        // "Creature or Vehicle" as the pool-grow round 6 target (an uncrewed Vehicle is a tapped
        // permanent too).
        "Ride's End" => s(
            &[
                "This spell costs {3} less to cast if it targets a tapped permanent.",
                "Exile target creature or Vehicle.",
            ],
            |d, _| {
                less_if_targets(d, 3, W5cCondCheck::TappedPermanent);
                let target = Filter { artifacts: true, grpc_creature_or_vehicle: true, ..CREATURE };
                spell(d, vec![target], vec![Effect::Exile(0)]);
            },
        ),
        // Two identical slots: one "up to two target" word, two different permanents.
        "This Town Ain't Big Enough" => s(
            &[
                "This spell costs {3} less to cast if it targets a permanent you control.",
                "Return up to two target nonland permanents to their owners' hands.",
            ],
            |d, _| {
                less_if_targets(d, 3, W5cCondCheck::YourPermanent);
                d.spell = Some(up_to(
                    vec![NONLAND_PERMANENT, NONLAND_PERMANENT],
                    vec![Effect::Bounce(0), Effect::Bounce(1)],
                ));
            },
        ),
        // ---- "costs {N} less to cast if [condition]" ----
        "Mortality Spear" => s(
            &[
                "This spell costs {2} less to cast if you gained life this turn.",
                "Destroy target nonland permanent.",
            ],
            |d, _| {
                less_if(d, 2, W5cCondCost::YouGainedLifeThisTurn);
                spell(d, vec![NONLAND_PERMANENT], vec![Effect::Destroy(0)]);
            },
        ),
        // Devoid as Drowner of Hope's.
        "Ghostfire Slice" => s(
            &[
                "Devoid",
                "This spell costs {2} less to cast if an opponent controls a multicolored permanent.",
                "Ghostfire Slice deals 4 damage to any target.",
            ],
            |d, _| {
                d.colors = [false; 5]; // Devoid (CR 702.114a)
                less_if(d, 2, W5cCondCost::OpponentControlsMulticolored);
                spell(d, vec![Filter::ANY], vec![damage(4, Recipient::Target(0))]);
            },
        ),
        // Flying and vigilance from its oracle keywords; the Birds as Ratadrabik's Zombies (a lord
        // that grants only the keyword).
        "Gwaihir the Windlord" => s(
            &[
                "This spell costs {2} less to cast as long as you've drawn two or more cards this turn.",
                "Other Birds you control have vigilance.",
            ],
            |d, _| {
                less_if(d, 2, W5cCondCost::YouDrewAtLeast(2));
                lord(d, "Bird");
                let birds = d.statics.last_mut().expect("the Bird static");
                (birds.power, birds.toughness, birds.keywords) = (0, 0, Keywords::VIGILANCE);
            },
        ),
        // Lifelink and menace from its oracle keywords; the discount as Elderwood Scion's, for
        // spells that target a creature.
        "Killian, Ink Duelist" => s(
            &["Spells you cast that target a creature cost {2} less to cast."],
            |d, _| {
                let spells = W3cDSpells::W5cTargets(W5cCondCheck::Creature);
                d.mana_ext.w3c_d.spell_costs.push(W3cDSpellCost::less(spells, W3cDAmount::Flat(2)));
            },
        ),
        // ---- last-known X on an enters trigger ----
        // The activated X pays no victim (exiling the source itself), with "Activate only if" as
        // Thran Quarry's condition and only during your turn.
        "Defenders of Humanity" => s(
            &[
                "When this enchantment enters, create X 2/2 white Astartes Warrior creature tokens with vigilance.",
                "{X}{2}{W}, Exile this enchantment: Create X 2/2 white Astartes Warrior creature tokens with vigilance. Activate only if you control no creatures and only during your turn.",
            ],
            |d, t| {
                let def = t.grown("astartes_warrior_2_2_white_vigilance");
                d.lp_pb.w5c_cond.enters_x_last_known = true;
                on(d, When::Enters, vec![], vec![lane(W5cCondEffect::CreateTokensTriggerX(def))]);
                let make = run(N::X, Do::Tokens { who: W::You, def });
                let n = activated(d, "{X}{2}{W}", false, vec![], vec![make]);
                d.activated[n].exile_self = true;
                d.activated[n].your_turn_only = true;
                d.activated[n].lpa_only_if = Some(Condition::LpPaControlNoCreatures);
            },
        ),
        // ---- a kicked / not-kicked branch on an enters trigger ----
        // One trigger; whether it was kicked decides as it resolves (W3cB's branch).
        "Desolation Giant" => s(
            &[
                "Kicker {W}{W}",
                "When this creature enters, destroy all other creatures you control. If it was kicked, destroy all other creatures instead.",
            ],
            |d, _| {
                d.kicker = ManaCost::parse("{W}{W}");
                let all = lane(W5cCondEffect::DestroyOtherCreatures { yours: false });
                let yours = lane(W5cCondEffect::DestroyOtherCreatures { yours: true });
                on(d, When::Enters, vec![], vec![when(W3cBCond::Holds(Condition::Kicked), vec![all], vec![yours])]);
            },
        ),
        // ---- "unless they're mana abilities" ----
        // As Petrify, with mana abilities still allowed.
        "Realmbreaker's Grasp" => s(
            &[
                "Enchant artifact or creature",
                "Enchanted permanent can't attack or block, and its activated abilities can't be activated unless they're mana abilities.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![Filter { artifacts: true, ..CREATURE }], vec![]));
                d.zones.enchanted_cant_attack_or_block = true;
                attached(d, false, 0, 0, Keywords::NONE); // an empty static: the flag is read from static sources
                d.lp_pb.w5c_cond.enchanted_stops_nonmana_activations = true;
            },
        ),
        _ => None,
    }
}

pub const W5_COND_SCRIPTED: &[&str] = &[
    "Valorous Stance",
    "Destroy Evil",
    "Surgical Precision",
    "Gallant Strike",
    "Baxter Building",
    "Hindering Light",
    "Grave Venerations",
    "Skyline Despot",
    "Court of Ardenvale",
    "Titan Hunter",
    "Pest Rescuer",
    "Survival Cache",
    "Linvala, the Preserver",
    "Price of Fame",
    "Savage Stomp",
    "Animist's Might",
    "Titanic Brawl",
    "Run Over",
    "Ephara's Dispersal",
    "Depower",
    "Run Behind",
    "Uneasy Partings",
    "Out of Air",
    "Dark Endurance",
    "Ride's End",
    "This Town Ain't Big Enough",
    "Mortality Spear",
    "Ghostfire Slice",
    "Gwaihir the Windlord",
    "Killian, Ink Duelist",
    "Defenders of Humanity",
    "Desolation Giant",
    "Realmbreaker's Grasp",
];
