//! Cards push 3, desktop lane D10: NL precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_d10.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpHEffect, LpPaEffect, S13Effect};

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
        // Two slots with one filter are never the same object ("another target creature").
        "Clash of Titans" => s(&["Target creature fights another target creature."], |d, _| {
            spell(d, vec![CREATURE, CREATURE], vec![Effect::FightBetween { a: 0, b: 1 }]);
        }),
        // "X target": a slot per possible target, exactly X of them filled (as Entreat the Dead).
        "Distorting Wake" => s(&["Return X target nonland permanents to their owners' hands."], |d, _| {
            let nonland = Filter {
                players: false,
                creatures: false,
                planeswalkers: false,
                nonland_permanents: true,
                controller: Controller::Any,
                ..Filter::ANY
            };
            let mut a = up_to(vec![nonland; 20], (0..20).map(Effect::Bounce).collect());
            a.targets_exactly_x = true;
            d.spell = Some(a);
        }),
        // As Pathrazer of Ulamog and Perennial Behemoth.
        "Hexmark Destroyer" => s(
            &[
                "Multi-threat Eliminator — This creature can't be blocked except by six or more creatures.",
                "Unearth {4}{B}{B}",
            ],
            |d, _| {
                d.mana_ext.min_blockers = 6;
                let n = activated(d, "{4}{B}{B}", false, vec![], vec![Effect::Unearth]);
                d.activated[n].from_graveyard = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Chittering Dispatcher" => s(
            &[
                "Devoid",
                "Myriad",
                "When this creature leaves the battlefield, create a 0/1 colorless Eldrazi Spawn creature token with \"Sacrifice this token: Add {C}.\"",
            ],
            |d, t| {
                d.colors = [false; 5]; // devoid (CR 702.114a)
                d.mana_ext.myriad = 1;
                on(d, When::LeavesBattlefield, vec![], vec![Effect::CreateToken { who: Who::You, def: t.eldrazi_spawn, n: 1 }]);
            },
        ),
        // The cost as The Cabbage Merchant's; no {T}, so summoning sick Kithkin can pay it.
        "Cloudgoat Ranger" => s(
            &[
                "When this creature enters, create three 1/1 white Kithkin Soldier creature tokens.",
                "Tap three untapped Kithkin you control: This creature gets +2/+0 and gains flying until end of turn.",
            ],
            |d, t| {
                let soldiers = Effect::CreateToken { who: Who::You, def: t.grown("kithkin_soldier_1_1_white"), n: 3 };
                on(d, When::Enters, vec![], vec![soldiers]);
                let kithkin = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    any_permanent: true,
                    subtype: Some("Kithkin"),
                    controller: Controller::You,
                    ..Filter::ANY
                };
                let effects = vec![
                    Effect::PumpSelf { power: 2, toughness: 0 },
                    Effect::GrantSelf { keywords: Keywords::FLYING },
                ];
                let n = activated(d, "", false, vec![], effects);
                d.activated[n].tap_named_permanent = Some(kithkin);
                d.activated[n].tap_named_count = 3;
                d.activated[n].tap_named_includes_source = true;
            },
        ),
        // Graft as Plaxcaster Frogling's.
        "Aquastrand Spider" => s(
            &["Graft 2", "{G}: Target creature with a +1/+1 counter on it gains reach until end of turn."],
            |d, _| {
                d.enters_counters = Some((2, Condition::Always));
                let it = Filter { triggering: true, ..CREATURE };
                for when in [When::AnotherCreatureYouControlEnters, When::CreatureOpponentControlsEnters] {
                    let mut a = Ability::new(vec![it], vec![Effect::LaneS13(S13Effect::MoveOnePlusCounterFromSourceTo(0))]).optional();
                    a.condition = Some(Condition::SourceHasCounters);
                    d.triggers.push(Trigger { when, ability: a });
                }
                let with_counter = Filter { plus_counter: true, ..CREATURE };
                activated(d, "{G}", false, vec![with_counter], vec![Effect::Grant { slot: 0, keywords: Keywords::REACH }]);
            },
        ),
        // A Saga creature, as Summon: Bahamut. Two slots with one filter are never the same
        // creature ("each of up to two target creatures").
        "Summon: Ixion" => s(
            &[
                "I — Aerospark — Exile target creature an opponent controls until this Saga leaves the battlefield.",
                "II, III — Put a +1/+1 counter on each of up to two target creatures you control. You gain 2 life.",
            ],
            |d, _| {
                chapter(d, 1, Ability::new(vec![OPP_CREATURE], vec![Effect::ExileUntilSourceLeaves(0)]));
                for n in [2, 3] {
                    let effects = vec![
                        Effect::Counters { slot: 0, n: 1 },
                        Effect::Counters { slot: 1, n: 1 },
                        Effect::GainLife { who: Who::You, n: 2 },
                    ];
                    chapter(d, n, up_to(vec![YOUR_CREATURE; 2], effects));
                }
            },
        ),
        // A Room (CR 709.5), as Secret Arcade // Dusty Parlor.
        "Bottomless Pool // Locker Room" => s(
            &[
                "When you unlock this door, return up to one target creature to its owner's hand.",
                "Split: Whenever one or more creatures you control deal combat damage to a player, draw a card.",
            ],
            |d, _| {
                d.zones.room = true;
                omen(d, Ability::new(vec![], vec![]));
                let bounce = up_to(vec![CREATURE], vec![Effect::Bounce(0)]);
                d.triggers.push(Trigger { when: When::UnlockThisDoor(0), ability: bounce });
                conditional(
                    d,
                    When::YourCreaturesDealCombatDamageToPlayer,
                    Condition::LpBDoorUnlocked(1),
                    vec![],
                    vec![draw(1)],
                );
            },
        ),
        // Oblivion Ring's two linked triggers; the return brings back every card it exiled.
        "Admonition Angel" => s(
            &[
                "Landfall — Whenever a land you control enters, you may exile target nonland permanent other than this creature.",
                "When this creature leaves the battlefield, return all cards exiled with it to the battlefield under their owners' control.",
            ],
            |d, _| {
                let other_nonland = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    nonland_permanents: true,
                    other: true,
                    ..Filter::ANY
                };
                may(d, When::LandYouControlEnters, vec![other_nonland], vec![Effect::LaneLpH(LpHEffect::ORingExile(0))]);
                on(d, When::LeavesBattlefield, vec![], vec![Effect::LaneLpH(LpHEffect::ORingReturn)]);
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
    "Clash of Titans",
    "Distorting Wake",
    "Hexmark Destroyer",
    "Chittering Dispatcher",
    "Cloudgoat Ranger",
    "Aquastrand Spider",
    "Summon: Ixion",
    "Bottomless Pool // Locker Room",
    "Admonition Angel",
];
