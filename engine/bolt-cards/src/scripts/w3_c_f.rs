//! Cards push 3, lane C_F: cards unlocked by this lane's keyword-trigger piece (bolt-core
//! game/w3c_f.rs: squad, encore, connive, valiant, ...).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_c_f.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpNsEffect, LpPaEffect, W3cFEffect};

/// One of this lane's effects.
fn w(e: W3cFEffect) -> Effect {
    Effect::LaneW3cF(e)
}

/// "Squad {cost}" (CR 702.157).
fn squad(d: &mut CardDef, cost: &str) {
    d.mana_ext.multikicker = ManaCost::parse(cost);
    d.mana_ext.w3c_f.squad = true;
    on(d, When::W3cFSquadEnters, vec![], vec![w(W3cFEffect::SquadCopies)]);
}

/// "When this creature enters, destroy up to one target ..."
fn enters_destroy_up_to_one(d: &mut CardDef, f: Filter) {
    d.triggers.push(Trigger {
        when: When::Enters,
        ability: up_to(vec![f], vec![Effect::Destroy(0)]),
    });
}

/// A static +P/+T for `scope`, with no condition.
fn buff(d: &mut CardDef, scope: Scope, power: i32, toughness: i32) {
    static_on(d, scope, false, Keywords::NONE);
    let st = d.statics.last_mut().expect("just added");
    (st.power, st.toughness) = (power, toughness);
}

/// Revolt: "At the beginning of your end step, if a permanent left the battlefield under your
/// control this turn, `effect`."
fn revolt(d: &mut CardDef, effect: Effect) {
    on(d, When::EndStep { your_turn_only: true }, vec![], vec![effect]);
    d.triggers.last_mut().expect("just added").ability.condition = Some(Condition::W3cFRevolt);
}

/// "Exploit" (CR 702.110).
fn exploit(d: &mut CardDef) {
    on(d, When::W3cFExploitEnters, vec![], vec![w(W3cFEffect::Exploit)]);
}

/// "Encore {cost}" (CR 702.141).
fn encore(d: &mut CardDef, cost: &str) {
    renew(d, cost, vec![], vec![w(W3cFEffect::Encore)]);
}

/// "Backup N" (CR 702.165), `keywords` those printed below it; its triggered abilities follow.
fn backup(d: &mut CardDef, n: i32, keywords: Keywords) {
    on(
        d,
        When::Enters,
        vec![CREATURE],
        vec![w(W3cFEffect::Backup { slot: 0, n, keywords })],
    );
}

/// "Demonstrate" (CR 702.144).
fn demonstrate(d: &mut CardDef) {
    on(d, When::YouCastThis, vec![], vec![w(W3cFEffect::Demonstrate)]);
}

/// "Target Villain you control".
fn your_villain() -> Filter {
    Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        any_permanent: true,
        subtype: Some("Villain"),
        controller: Controller::You,
        ..Filter::ANY
    }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Squad ----
        "Arco-Flagellant" => s(
            &["Squad {2}", "This creature can't block.", "Endurant — Pay 3 life: This creature gains indestructible until end of turn."],
            |d, _| {
                squad(d, "{2}");
                d.cant_block = true;
                let n = activated(d, "", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE }]);
                d.activated[n].life = 3;
            },
        ),
        "Gary Clone" => s(
            &["Squad {2}", "Whenever this creature attacks, each creature you control named Gary Clone gets +1/+0 until end of turn."],
            |d, _| {
                squad(d, "{2}");
                on(d, When::Attacks, vec![], vec![w(W3cFEffect::PumpYoursNamed { name: "Gary Clone", power: 1, toughness: 0 })]);
            },
        ),
        // Battle cry as Hero of Bladehold's.
        "Imperial Hullbreachers" => s(&["Squad {2}", "Battle cry"], |d, _| {
            squad(d, "{2}");
            on(d, When::Attacks, vec![], vec![Effect::LaneLpPa(LpPaEffect::BattleCry)]);
        }),
        "Powder Ganger" => s(&["Squad {2}", "When this creature enters, destroy up to one target artifact."], |d, _| {
            squad(d, "{2}");
            enters_destroy_up_to_one(d, ARTIFACT);
        }),
        "Securitron Squadron" => s(
            &["Squad {3}", "Whenever a creature token you control enters, put a +1/+1 counter on it."],
            |d, _| {
                squad(d, "{3}");
                let that = Filter { triggering: true, ..CREATURE };
                on(d, When::W3cFCreatureTokenYouControlEnters, vec![that], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        "Sicarian Infiltrator" => s(
            &["Squad {2}", "Benediction of the Omnissiah — When this creature enters, draw a card."],
            |d, _| {
                squad(d, "{2}");
                on(d, When::Enters, vec![], vec![draw(1)]);
            },
        ),
        "Space Marine Devastator" => s(
            &["Squad {2}", "Grav-cannon — When this creature enters, destroy up to one target artifact or enchantment."],
            |d, _| {
                squad(d, "{2}");
                enters_destroy_up_to_one(d, ARTIFACT_OR_ENCHANTMENT);
            },
        ),
        "Ultramarines Honour Guard" => s(&["Squad {2}", "Other creatures you control get +1/+1."], |d, _| {
            squad(d, "{2}");
            buff(d, Scope::OtherYourCreatures, 1, 1);
        }),
        "Vanguard Suppressor" => s(
            &["Squad {2}", "Suppressing Fire — Whenever this creature deals combat damage to a player, draw a card."],
            |d, _| {
                squad(d, "{2}");
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1)]);
            },
        ),
        // As Fleshbag Marauder (APNAP).
        "Wasteland Raider" => s(
            &["Squad {2}", "When this creature enters, each player sacrifices a creature of their choice."],
            |d, _| {
                squad(d, "{2}");
                let effects = vec![
                    Effect::SacrificeCreatures { who: Who::ActivePlayer, n: 1 },
                    Effect::SacrificeCreatures { who: Who::NonActivePlayers, n: 1 },
                ];
                on(d, When::Enters, vec![], effects);
            },
        ),
        // The miracle as Reforge the Soul's; the squad cost can be paid with it (CR 118.9d).
        "Zephyrim" => s(&["Squad {2}", "Miracle {1}{W}"], |d, _| {
            squad(d, "{2}");
            d.lp_ns.miracle = ManaCost::parse("{1}{W}");
            on(d, When::LpNsMiracle, vec![], vec![Effect::LaneLpNs(LpNsEffect::MiracleCastWindow)]);
        }),
        // ---- Valiant ----
        // The exile as Stromkirk Occultist's (w2_l4).
        "Emberheart Challenger" => s(
            &["Prowess", "Valiant — Whenever this creature becomes the target of a spell or ability you control for the first time each turn, exile the top card of your library. Until end of turn, you may play that card."],
            |d, _| {
                on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
                on(d, When::W3cFValiant, vec![], vec![Effect::ExileTopChooseOneToPlay { n: 1, this_turn: true }]);
            },
        ),
        "Flowerfoot Swordmaster" => s(
            &["Offspring {2}", "Valiant — Whenever this creature becomes the target of a spell or ability you control for the first time each turn, Mice you control get +1/+0 until end of turn."],
            |d, _| {
                d.offspring = ManaCost::parse("{2}");
                on(d, When::W3cFValiant, vec![], vec![Effect::PumpYourSubtypeEot { sub: "Mouse", power: 1, toughness: 0 }]);
            },
        ),
        "Heartfire Hero" => s(
            &[
                "Valiant — Whenever this creature becomes the target of a spell or ability you control for the first time each turn, put a +1/+1 counter on it.",
                "When this creature dies, it deals damage equal to its power to each opponent.",
            ],
            |d, _| {
                on(d, When::W3cFValiant, vec![], vec![Effect::CountersSelf { n: 1 }]);
                on(d, When::Dies, vec![], vec![w(W3cFEffect::LastPowerToEachOpponent)]);
            },
        ),
        "Nettle Guard" => s(
            &[
                "Valiant — Whenever this creature becomes the target of a spell or ability you control for the first time each turn, it gets +0/+2 until end of turn.",
                "{1}, Sacrifice this creature: Destroy target artifact or enchantment.",
            ],
            |d, _| {
                on(d, When::W3cFValiant, vec![], vec![Effect::PumpSelf { power: 0, toughness: 2 }]);
                let n = activated(d, "{1}", false, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Seedglaive Mentor" => s(
            &["Valiant — Whenever this creature becomes the target of a spell or ability you control for the first time each turn, put a +1/+1 counter on it."],
            |d, _| on(d, When::W3cFValiant, vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Veteran Guardmouse" => s(
            &["Valiant — Whenever this creature becomes the target of a spell or ability you control for the first time each turn, it gets +1/+0 and gains first strike until end of turn. Scry 1."],
            |d, _| {
                let pump = Effect::PumpSelf { power: 1, toughness: 0 };
                let strike = Effect::GrantSelf { keywords: Keywords::FIRST_STRIKE };
                on(d, When::W3cFValiant, vec![], vec![pump, strike, Effect::Scry { n: 1 }]);
            },
        ),
        "Whiskerquill Scribe" => s(
            &["Valiant — Whenever this creature becomes the target of a spell or ability you control for the first time each turn, you may discard a card. If you do, draw a card."],
            |d, _| on(d, When::W3cFValiant, vec![], vec![Effect::MayDiscardToDraw]),
        ),
        "Whiskervale Forerunner" => s(
            &["Valiant — Whenever this creature becomes the target of a spell or ability you control for the first time each turn, look at the top five cards of your library. You may reveal a creature card with mana value 3 or less from among them. You may put it onto the battlefield if it's your turn. If you don't put it onto the battlefield, put it into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| on(d, When::W3cFValiant, vec![], vec![w(W3cFEffect::ForerunnerLook)]),
        ),
        // ---- Celebration ----
        "Armory Mice" => s(
            &["Celebration — This creature gets +0/+2 as long as two or more nonland permanents entered the battlefield under your control this turn."],
            |d, _| {
                buff(d, Scope::This, 0, 2);
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::W3cFCelebration);
            },
        ),
        // The discount as Highspire Bell-Ringer's.
        "Raging Battle Mouse" => s(
            &[
                "The second spell you cast each turn costs {1} less to cast.",
                "Celebration — At the beginning of combat on your turn, if two or more nonland permanents entered the battlefield under your control this turn, target creature you control gets +1/+1 until end of turn.",
            ],
            |d, _| {
                d.second_spell_discount = 1;
                let pump = Effect::Pump { slot: 0, power: 1, toughness: 1 };
                on(d, When::BeginCombatYourTurn, vec![YOUR_CREATURE], vec![pump]);
                d.triggers.last_mut().expect("just added").ability.condition = Some(Condition::W3cFCelebration);
            },
        ),
        // ---- Revolt ----
        "Aid from the Cowl" => s(
            &["Revolt — At the beginning of your end step, if a permanent left the battlefield under your control this turn, reveal the top card of your library. If it's a permanent card, you may put it onto the battlefield. Otherwise, you may put it on the bottom of your library."],
            |d, _| revolt(d, w(W3cFEffect::CowlReveal)),
        ),
        // Unity counters are the enchantment's own kind of counter (`Object::kind_counters`).
        "Call for Unity" => s(
            &[
                "Revolt — At the beginning of your end step, if a permanent left the battlefield under your control this turn, put a unity counter on this enchantment.",
                "Creatures you control get +1/+1 for each unity counter on this enchantment.",
            ],
            |d, _| {
                revolt(d, Effect::KindCounterSelf(1));
                buff(d, Scope::YourCreatures, 1, 1);
                d.statics.last_mut().expect("just added").scale = Some(Scale::PerKindCounter);
            },
        ),
        "Solemn Recruit" => s(
            &["Revolt — At the beginning of your end step, if a permanent left the battlefield under your control this turn, put a +1/+1 counter on this creature."],
            |d, _| revolt(d, Effect::CountersSelf { n: 1 }),
        ),
        // ---- Exploit ----
        "Colonel Autumn" => s(
            &[
                "Exploit",
                "Other legendary creatures you control have exploit.",
                "Whenever a creature you control exploits a creature, put a +1/+1 counter on each creature you control.",
            ],
            |d, _| {
                exploit(d);
                d.mana_ext.w3c_f.legends_exploit = true;
                on(d, When::W3cFYourCreatureExploits, vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }]);
            },
        ),
        "Overcharged Amalgam" => s(
            &["Exploit", "When this creature exploits a creature, counter target spell, activated ability, or triggered ability."],
            |d, _| {
                exploit(d);
                on(d, When::W3cFExploits, vec![Filter { abilities: true, ..SPELL }], vec![Effect::CounterSpellOrAbility(0)]);
            },
        ),
        "Sidisi, Undead Vizier" => s(
            &["Exploit", "When Sidisi exploits a creature, you may search your library for a card, put it into your hand, then shuffle."],
            |d, _| {
                exploit(d);
                may(d, When::W3cFExploits, vec![], vec![search(SearchFor::Any, SearchTo::Hand)]);
            },
        ),
        // ---- Battalion ----
        "Frontline Medic" => s(
            &[
                "Battalion — Whenever this creature and at least two other creatures attack, creatures you control gain indestructible until end of turn.",
                "Sacrifice this creature: Counter target spell with {X} in its mana cost unless its controller pays {3}.",
            ],
            |d, _| {
                on(d, When::W3cFBattalion, vec![], vec![Effect::GrantAll { who: Who::You, keywords: Keywords::INDESTRUCTIBLE }]);
                let x_spell = Filter { lp_pd_check: bolt_core::LpPdCheck::W3cFSpellWithX, ..SPELL };
                let n = activated(d, "", false, vec![x_spell], vec![Effect::CounterUnlessPays(0, 3, 3)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Legion Loyalist" => s(
            &["Battalion — Whenever this creature and at least two other creatures attack, creatures you control gain first strike and trample until end of turn and can't be blocked by creature tokens this turn."],
            |d, _| {
                let k = Keywords::FIRST_STRIKE.with(Keywords::TRAMPLE);
                on(d, When::W3cFBattalion, vec![], vec![Effect::GrantAll { who: Who::You, keywords: k }, w(W3cFEffect::YoursCantBeBlockedByTokens)]);
            },
        ),
        "Paladin Elizabeth Taggerdy" => s(
            &["Battalion — Whenever Paladin Elizabeth Taggerdy and at least two other creatures attack, draw a card, then you may put a creature card with mana value X or less from your hand onto the battlefield tapped and attacking, where X is Paladin Elizabeth Taggerdy's power."],
            |d, _| on(d, When::W3cFBattalion, vec![], vec![draw(1), w(W3cFEffect::CreatureFromHandAttackingMvAtMostPower)]),
        ),
        "Sentinel Sarah Lyons" => s(
            &[
                "As long as an artifact entered the battlefield under your control this turn, creatures you control get +2/+2.",
                "Battalion — Whenever Sentinel Sarah Lyons and at least two other creatures attack, Sentinel Sarah Lyons deals damage equal to the number of artifacts you control to target player.",
            ],
            |d, _| {
                buff(d, Scope::YourCreatures, 2, 2);
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::W3cFArtifactEntered);
                on(d, When::W3cFBattalion, vec![Filter::PLAYER], vec![w(W3cFEffect::DamagePerYourArtifact { slot: 0 })]);
            },
        ),
        "Sontaran General" => s(
            &["Battalion — Whenever this creature and at least two other creatures attack, for each opponent, goad up to one target creature that player controls. Those creatures can't block this turn."],
            |d, _| {
                let each = per_slot(OPP_CREATURE, |slot| w(W3cFEffect::GoadCantBlockThisTurn { slot }));
                let ability = up_to(per_player(OPP_CREATURE, bolt_core::LpPdSlot::EachUpTo), each);
                d.triggers.push(Trigger { when: When::W3cFBattalion, ability });
            },
        ),
        "Tajic, Blade of the Legion" => s(
            &["Battalion — Whenever Tajic and at least two other creatures attack, Tajic gets +5/+5 until end of turn."],
            |d, _| on(d, When::W3cFBattalion, vec![], vec![Effect::PumpSelf { power: 5, toughness: 5 }]),
        ),
        // ---- Encore ----
        "Angel of Indemnity" => s(
            &["When this creature enters, return target permanent card with mana value 4 or less from your graveyard to the battlefield.", "Encore {6}{W}{W}"],
            |d, _| {
                let card = Filter { permanent_cards: true, max_mana_value: Some(4), ..graveyard_cards(false, Controller::You) };
                on(d, When::Enters, vec![card], vec![Effect::Reanimate(0)]);
                encore(d, "{6}{W}{W}");
            },
        ),
        "Coastline Marauders" => s(
            &["Whenever this creature attacks, it gets +1/+0 until end of turn for each land defending player controls.", "Encore {4}{R}{R}"],
            |d, _| {
                on(d, When::Attacks, vec![], vec![w(W3cFEffect::PumpSelfPerDefendersLand)]);
                encore(d, "{4}{R}{R}");
            },
        ),
        "Impulsive Pilferer" => s(&["When this creature dies, create a Treasure token.", "Encore {3}{R}"], |d, t| {
            on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
            encore(d, "{3}{R}");
        }),
        "Impulsivity" => s(
            &[
                "When this creature enters, you may cast target instant or sorcery card from a graveyard without paying its mana cost. If that spell would be put into a graveyard, exile it instead.",
                "Encore {7}{R}{R}",
            ],
            |d, _| {
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::Any) };
                on(d, When::Enters, vec![card], vec![Effect::LaneLpP(bolt_core::LpPEffect::MayCastSlotFreeExiledAfter(0))]);
                encore(d, "{7}{R}{R}");
            },
        ),
        "Jubilation" => s(
            &["When this creature enters, creatures you control get +2/+2 and gain trample until end of turn.", "Encore {7}{G}{G}"],
            |d, _| {
                let pump = Effect::PumpAll { who: Who::You, power: 2, toughness: 2 };
                on(d, When::Enters, vec![], vec![pump, Effect::GrantAll { who: Who::You, keywords: Keywords::TRAMPLE }]);
                encore(d, "{7}{G}{G}");
            },
        ),
        "Kangee's Lieutenant" => s(
            &["Whenever this creature attacks, attacking creatures with flying get +1/+1 until end of turn.", "Encore {5}{W}"],
            |d, _| {
                on(d, When::Attacks, vec![], vec![w(W3cFEffect::PumpAttackersWithFlying)]);
                encore(d, "{5}{W}");
            },
        ),
        "Lamentation" => s(
            &["When this creature enters, destroy target creature an opponent controls. You gain 3 life.", "Encore {6}{B}{B}"],
            |d, _| {
                on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::Destroy(0), Effect::GainLife { who: Who::You, n: 3 }]);
                encore(d, "{6}{B}{B}");
            },
        ),
        "Mist Dancer" => s(&["Other Merfolk you control get +1/+0 and have flying.", "Encore {5}{U}{U}"], |d, _| {
            lord(d, "Merfolk");
            let st = d.statics.last_mut().expect("just added");
            (st.power, st.toughness, st.keywords) = (1, 0, Keywords::FLYING);
            encore(d, "{5}{U}{U}");
        }),
        // "Defending player's graveyard" is the attacked player's (`Filter::mp_that_player`).
        "Rakshasa Debaser" => s(
            &["Whenever this creature attacks, put target creature card from defending player's graveyard onto the battlefield under your control.", "Encore {6}{B}{B}"],
            |d, _| {
                let card = Filter { mp_that_player: true, ..graveyard_cards(true, Controller::Opponent) };
                on(d, When::Attacks, vec![card], vec![Effect::Reanimate(0)]);
                encore(d, "{6}{B}{B}");
            },
        ),
        "Soul of Eternity" => s(
            &["Soul of Eternity's power and toughness are each equal to your life total.", "Encore {7}{W}{W}"],
            |d, _| {
                d.lp_q.pt_controller_life = true;
                encore(d, "{7}{W}{W}");
            },
        ),
        "Subterfuge" => s(
            &["When this creature enters, target creature gains flying and \"Whenever this creature deals combat damage to a player, draw that many cards\" until end of turn.", "Encore {7}{U}{U}"],
            |d, _| {
                let fly = Effect::Grant { slot: 0, keywords: Keywords::FLYING };
                on(d, When::Enters, vec![CREATURE], vec![fly, Effect::GrantCombatDamageTrigger { slot: 0, trigger: 1 }]);
                on(d, When::Never, vec![], vec![Effect::DrawAmount]);
                encore(d, "{7}{U}{U}");
            },
        ),
        "Belonging" => s(
            &["When this creature enters, create three 1/1 colorless Shapeshifter creature tokens with changeling.", "Encore {6}{W}{W}"],
            |d, t| {
                let three = Effect::CreateToken { who: Who::You, def: t.shapeshifter_changeling_1, n: 3 };
                on(d, When::Enters, vec![], vec![three]);
                encore(d, "{6}{W}{W}");
            },
        ),
        "Phyrexian Triniform" => s(
            &["When this creature dies, create three 3/3 colorless Phyrexian Golem artifact creature tokens.", "Encore {12}"],
            |d, t| {
                on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.golem, n: 3 }]);
                encore(d, "{12}");
            },
        ),
        "Broodmate Tyrant" => s(
            &["When this creature enters, create a 5/5 red Dragon creature token with flying.", "Encore {5}{B}{R}{G}"],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.red_dragon_5, n: 1 }]);
                encore(d, "{5}{B}{R}{G}");
            },
        ),
        // ---- Training ----
        "Elder Arthur Maxson" => s(
            &["Creature tokens you control have training.", "Blind Betrayal — Sacrifice another creature: Elder Arthur Maxson gains indestructible until end of turn."],
            |d, _| {
                d.mana_ext.w3c_f.tokens_train = true;
                let n = activated(d, "", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE }]);
                d.activated[n].sacrifice_other_creature = true;
            },
        ),
        "Jenny Flint" => s(
            &[
                "Partner with Madame Vastra",
                "Training",
                "Whenever you sacrifice a Clue or Food, put a +1/+1 counter on another target creature you control.",
            ],
            |d, _| {
                on(d, When::Enters, vec![Filter::PLAYER], vec![w(W3cFEffect::PartnerWith { slot: 0, name: &["Madame Vastra"] })]);
                on(d, When::W3cFTraining, vec![], vec![Effect::CountersSelf { n: 1 }]);
                let another = Filter { other: true, ..YOUR_CREATURE };
                on(d, When::W3cFYouSacrificeClueOrFood, vec![another], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        // ---- Connive ----
        // A.I.M. Scientists: scripted on lane-w3-s1
        "Baron Strucker, HYDRA Overlord" => s(
            &["Villain spells you cast cost {1} less to cast.", "Whenever another Villain you control enters, you may have it connive. Do this only once each turn."],
            |d, _| {
                d.lp_f.spell_discount_subtypes = &["Villain"];
                let that = Filter { triggering: true, any_permanent: true, ..CREATURE };
                let once = w(W3cFEffect::MayConniveOnceEachTurn { slot: 0 });
                on(d, When::W3cFAnotherYouControlEnters("Villain"), vec![that], vec![once]);
            },
        ),
        // Doc Ock's Henchmen: scripted on lane-w3-s14
        "Iron Monger, Sadistic Tycoon" => s(
            &["Whenever a creature you control connives, put a +1/+1 counter on each Villain you control."],
            |d, _| on(d, When::W3cFYourCreatureConnives, vec![], vec![Effect::CountersOnYourSubtype("Villain")]),
        ),
        "Kamiz, Obscura Oculus" => s(
            &["Whenever you attack, target attacking creature can't be blocked this turn. It connives. Then choose another attacking creature with lesser power. That creature gains double strike until end of turn."],
            |d, _| {
                let effects = vec![
                    Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE },
                    w(W3cFEffect::Connive { slot: 0 }),
                    w(W3cFEffect::LesserAttackerDoubleStrike { slot: 0 }),
                ];
                on(d, When::YouAttack, vec![Filter { attacking: true, ..CREATURE }], effects);
            },
        ),
        "Leader, Super-Genius" => s(
            &["If a creature you control would connive, instead you draw a card, then that creature connives.", "At the beginning of combat on your turn, target creature you control connives."],
            |d, _| {
                d.mana_ext.w3c_f.connive_draws = true;
                on(d, When::BeginCombatYourTurn, vec![YOUR_CREATURE], vec![w(W3cFEffect::Connive { slot: 0 })]);
            },
        ),
        // M.O.D.O.K.: scripted on lane-w3-s1
        // Madame Masque: scripted on lane-w3-s2
        "Mask of the Schemer" => s(
            &["Whenever equipped creature deals combat damage to a player, it connives X, where X is the amount of damage it dealt to that player.", "Equip {2}"],
            |d, _| {
                d.mana_ext.w3c_f.hit_connives = bolt_core::HitConnives::ByAmount;
                equip(d, "{2}");
            },
        ),
        // The card first in the text is the optional target, so it's the second slot here.
        "Mechanical Mobster" => s(
            &["When this creature enters, exile up to one target card from a graveyard. Target creature you control connives."],
            |d, _| {
                let card = graveyard_cards(false, Controller::Any);
                let mut a = Ability::new(vec![YOUR_CREATURE, card], vec![Effect::Exile(1), w(W3cFEffect::Connive { slot: 0 })]);
                a.min_targets = Some(1);
                d.triggers.push(Trigger { when: When::Enters, ability: a });
            },
        ),
        "Mob Lookout" => s(&["When this creature enters, target creature you control connives."], |d, _| {
            on(d, When::Enters, vec![YOUR_CREATURE], vec![w(W3cFEffect::Connive { slot: 0 })]);
        }),
        // Red Room Recruit: scripted on lane-w3-s7
        "Scorpion, Seething Striker" => s(
            &["At the beginning of your end step, if a creature died this turn, target creature you control connives."],
            |d, _| {
                let connive = vec![w(W3cFEffect::Connive { slot: 0 })];
                conditional(d, When::EndStep { your_turn_only: true }, Condition::CreatureDiedThisTurn, vec![YOUR_CREATURE], connive);
            },
        ),
        "Security Bypass" => s(
            &[
                "Enchant creature",
                "As long as enchanted creature is attacking alone, it can't be blocked.",
                "Enchanted creature has \"Whenever this creature deals combat damage to a player, it connives.\"",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.mana_ext.w3c_f.attached_unblockable_alone = true;
                d.mana_ext.w3c_f.hit_connives = bolt_core::HitConnives::CreatureHas;
            },
        ),
        "Swordsman, Sharp Scoundrel" => s(
            &["Whenever another Villain you control enters, attach up to one target Equipment you control to target creature you control.", "Whenever an equipped creature you control attacks, it connives."],
            |d, _| {
                let gear = Filter { subtype: Some("Equipment"), controller: Controller::You, ..ARTIFACT };
                let attach = Effect::LaneLpF(bolt_core::LpFEffect::AttachSlotTo { what: 1, to: 0 });
                let mut a = Ability::new(vec![YOUR_CREATURE, gear], vec![attach]);
                a.min_targets = Some(1);
                d.triggers.push(Trigger { when: When::AnotherYouControlEntersWithSubtype("Villain"), ability: a });
                on(d, When::LpFEquippedYouControlAttacks, vec![], vec![w(W3cFEffect::ConniveExtra { by_amount: false })]);
            },
        ),
        "Trickster's Stratagem" => s(
            &["The owner of target creature an opponent controls puts it into their library second from the top or on the bottom. Then up to one target creature you control connives."],
            |d, _| {
                let effects = vec![w(W3cFEffect::OwnerPutsSecondOrBottom { slot: 0 }), w(W3cFEffect::Connive { slot: 1 })];
                spell(d, vec![OPP_CREATURE, YOUR_CREATURE], effects);
                d.spell.as_mut().expect("just set").min_targets = Some(1);
            },
        ),
        "Unstable Experiment" => s(
            &["Target player draws a card, then up to one target creature you control connives."],
            |d, _| {
                let effects = vec![Effect::Draw { who: Who::TargetPlayer(0), n: 1 }, w(W3cFEffect::Connive { slot: 1 })];
                spell(d, vec![Filter::PLAYER, YOUR_CREATURE], effects);
                d.spell.as_mut().expect("just set").min_targets = Some(1);
            },
        ),
        // ---- Offering ----
        "Blast-Furnace Hellkite" => s(&["Artifact offering", "Creatures attacking your opponents have double strike."], |d, _| {
            d.mana_ext.w3c_f.offering = Some(bolt_core::Offering::Artifact);
            d.mana_ext.w3c_f.attackers_double_strike = true;
        }),
        "Patron of the Nezumi" => s(
            &["Rat offering", "Whenever a permanent is put into an opponent's graveyard, that player loses 1 life."],
            |d, _| {
                d.mana_ext.w3c_f.offering = Some(bolt_core::Offering::Subtype("Rat"));
                on(d, When::W3cFPermanentToOpponentsGraveyard, vec![], vec![Effect::LoseLife { who: Who::ThatPlayer, n: 1 }]);
            },
        ),
        // ---- Backup ----
        "Bright-Palm, Soul Awakener" => s(
            &["Backup 1", "Whenever this creature attacks, double the number of +1/+1 counters on target creature. That creature can't be blocked by creatures with power 2 or less this turn."],
            |d, _| {
                backup(d, 1, Keywords::NONE);
                let effects = vec![Effect::DoubleCounters(0), w(W3cFEffect::CantBeBlockedByPowerAtMost { slot: 0, power: 2 })];
                on(d, When::Attacks, vec![CREATURE], effects);
            },
        ),
        "Conclave Sledge-Captain" => s(
            &["Backup 1, backup 1, backup 1", "Whenever this creature deals combat damage to a player, put that many +1/+1 counters on it."],
            |d, _| {
                for _ in 0..3 {
                    backup(d, 1, Keywords::TRAMPLE);
                }
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::CountersSelfAmount]);
            },
        ),
        "Death-Greeter's Champion" => s(&["Dash {3}{R}", "Backup 1"], |d, _| {
            d.alt_cost = Some((ManaCost::parse("{3}{R}").expect("cost"), 0));
            d.mana_ext.dash = true;
            backup(d, 1, Keywords::DOUBLE_STRIKE);
        }),
        "Emergent Woodwurm" => s(
            &["Backup 3", "Whenever this creature attacks, look at the top X cards of your library, where X is its power. You may put a permanent card with mana value X or less from among them onto the battlefield. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                backup(d, 3, Keywords::NONE);
                on(d, When::Attacks, vec![], vec![w(W3cFEffect::TopPowerPutPermanent)]);
            },
        ),
        "Guardian Scalelord" => s(
            &["Backup 1", "Whenever this creature attacks, return target nonland permanent card with mana value X or less from your graveyard to the battlefield, where X is this creature's power."],
            |d, _| {
                backup(d, 1, Keywords::FLYING);
                let card = Filter {
                    permanent_cards: true,
                    nonland_cards: true,
                    mana_value_at_most_source_power: true,
                    ..graveyard_cards(false, Controller::You)
                };
                on(d, When::Attacks, vec![card], vec![Effect::Reanimate(0)]);
            },
        ),
        "Mirror-Style Master" => s(
            &["Backup 1", "Whenever this creature attacks, for each attacking modified creature you control, create a tapped and attacking token that's a copy of that creature. Exile those tokens at end of combat."],
            |d, _| {
                backup(d, 1, Keywords::NONE);
                on(d, When::Attacks, vec![], vec![w(W3cFEffect::CopyAttackingModified)]);
            },
        ),
        // ---- Demonstrate ----
        "Creative Technique" => s(
            &["Demonstrate", "Shuffle your library, then reveal cards from the top of it until you reveal a nonland card. Exile that card and put the rest on the bottom of your library in a random order. You may cast the exiled card without paying its mana cost."],
            |d, _| {
                demonstrate(d);
                spell(d, vec![], vec![w(W3cFEffect::ShuffleRevealNonlandCastFree)]);
            },
        ),
        "Excavation Technique" => s(
            &["Demonstrate", "Destroy target nonland permanent. Its controller creates two Treasure tokens."],
            |d, t| {
                demonstrate(d);
                let treasures = Effect::CreateToken { who: Who::ControllerOf(0), def: t.treasure, n: 2 };
                spell(d, vec![Filter { controller: Controller::Any, ..OPP_NONLAND }], vec![Effect::Destroy(0), treasures]);
            },
        ),
        "Healing Technique" => s(
            &["Demonstrate", "Return target card from your graveyard to your hand. You gain life equal to that card's mana value. Exile Healing Technique."],
            |d, _| {
                demonstrate(d);
                spell(d, vec![graveyard_cards(false, Controller::You)], vec![w(W3cFEffect::ReturnGainManaValueExileThis { slot: 0 })]);
            },
        ),
        "Incarnation Technique" => s(
            &["Demonstrate", "Mill five cards, then return a creature card from your graveyard to the battlefield."],
            |d, _| {
                demonstrate(d);
                spell(d, vec![], vec![Effect::Mill { who: Who::You, n: 5 }, w(W3cFEffect::ReturnACreatureCard)]);
            },
        ),
        "Replication Technique" => s(
            &["Demonstrate", "Create a token that's a copy of target permanent you control."],
            |d, _| {
                demonstrate(d);
                let yours = Filter { any_permanent: true, controller: Controller::You, ..CREATURE };
                spell(d, vec![yours], vec![Effect::TokenCopyOfSlot { slot: 0, subtype: None, nonlegendary: false }]);
            },
        ),
        "Silverquill Lecturer" => s(&["Creature spells you cast have demonstrate."], |d, _| {
            d.mana_ext.w3c_f.creatures_demonstrate = true;
        }),
        "The Twelfth Doctor" => s(
            &["The first spell you cast from anywhere other than your hand each turn has demonstrate.", "Whenever you copy a spell, put a +1/+1 counter on The Twelfth Doctor."],
            |d, _| {
                d.mana_ext.w3c_f.first_elsewhere_demonstrates = true;
                on(d, When::W3cFYouCopySpell, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Transforming Flourish" => s(
            &["Demonstrate", "Destroy target artifact or creature you don't control. If that permanent is destroyed this way, its controller exiles cards from the top of their library until they exile a nonland card, then they may cast that card without paying its mana cost."],
            |d, _| {
                demonstrate(d);
                let f = Filter { artifacts: true, ..OPP_CREATURE };
                spell(d, vec![f], vec![w(W3cFEffect::DestroyControllerCastsFree { slot: 0 })]);
            },
        ),
        // ---- Connive, the rest ----
        "Change of Plans" => s(
            &["Each of X target creatures you control connive. You may have any number of them phase out."],
            |d, _| {
                let effects = vec![w(W3cFEffect::ConniveTargets), w(W3cFEffect::MayPhaseOutTargets)];
                let mut a = Ability::new(vec![YOUR_CREATURE; 20], effects);
                a.targets_exactly_x = true;
                d.spell = Some(a);
            },
        ),
        "Doctor Doom, King of Latveria" => s(
            &["Whenever you discard one or more land cards, each opponent loses 2 life.", "At the beginning of combat on your turn, target Villain you control gains menace until end of turn. It connives."],
            |d, _| {
                on(d, When::W3cFYouDiscardOneOrMoreLands, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 2 }]);
                let effects = vec![Effect::Grant { slot: 0, keywords: Keywords::MENACE }, w(W3cFEffect::Connive { slot: 0 })];
                on(d, When::BeginCombatYourTurn, vec![your_villain()], effects);
            },
        ),
        // Plan counters are its own kind (`kind_counters`).
        "Glorious Purpose" => s(
            &[
                "Whenever a creature you control connives, put a +1/+1 counter on that creature and a plan counter on this enchantment.",
                "When the sixth plan counter is put on this enchantment, sacrifice it. If you do, exile the top four cards of your library. You may cast any number of spells from among them without paying their mana costs. Put the rest into your hand.",
            ],
            |d, _| {
                let that = Filter { triggering: true, ..CREATURE };
                on(d, When::W3cFYourCreatureConnives, vec![that], vec![Effect::Counters { slot: 0, n: 1 }, Effect::KindCounterSelf(1)]);
                on(d, When::KindCountersReachOnThis(6), vec![], vec![w(W3cFEffect::SacrificeThenCastFromTop { n: 4 })]);
            },
        ),
        "Lethal Scheme" => s(
            &["Convoke", "Destroy target creature or planeswalker. Each creature that convoked this spell connives."],
            |d, _| {
                d.mana_ext.convoke = true;
                d.gr_pc.remembers_convokers = true;
                spell(d, vec![CREATURE_OR_PLANESWALKER], vec![Effect::Destroy(0), w(W3cFEffect::ConniveConvokers)]);
            },
        ),
        "Obscura Confluence" => s(
            &[
                "Choose three. You may choose the same mode more than once.",
                "\u{2022} Until end of turn, target creature loses all abilities and has base power and toughness 1/1.",
                "\u{2022} Target creature connives.",
                "\u{2022} Target player returns a creature card from their graveyard to their hand.",
            ],
            |d, _| {
                // As Wretched Confluence: every multiset of three modes is one mode, and
                // neighbouring slots alternate `other` so that each is its own "target" word.
                let part = |i: usize, slot: u8| -> (Filter, Effect) {
                    let other = slot % 2 == 1;
                    match i {
                        0 => (
                            Filter { other, ..CREATURE },
                            w(W3cFEffect::LoseAbilitiesBasePtEot { slot, power: 1, toughness: 1 }),
                        ),
                        1 => (Filter { other, ..CREATURE }, w(W3cFEffect::Connive { slot })),
                        _ => (Filter { other, ..Filter::PLAYER }, w(W3cFEffect::PlayerReturnsCreatureCard { slot })),
                    }
                };
                let mut sets = Vec::new();
                for a in 0..3 {
                    for b in a..3 {
                        for c in b..3 {
                            let parts = [part(a, 0), part(b, 1), part(c, 2)];
                            sets.push(Ability::new(
                                parts.iter().map(|p| p.0).collect(),
                                parts.iter().map(|p| p.1).collect(),
                            ));
                        }
                    }
                }
                modes(d, sets);
            },
        ),
        "Villainous Hideout" => s(
            &[
                "{T}: Add {C}.",
                "{T}: Add one mana of any color. Spend this mana only to cast a Villain spell or to activate an ability of a Villain source.",
                "{3}, {T}: Target Villain you control connives. Activate only as a sorcery.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.lp_pb.any_color_for_subtype = Some("Villain"); // as Primal Beyond
                let n = activated(d, "{3}", true, vec![your_villain()], vec![w(W3cFEffect::Connive { slot: 0 })]);
                d.activated[n].sorcery = true;
            },
        ),
        // ---- Encore, the rest ----
        "Eumidian Wastewaker" => s(
            &["Whenever this creature attacks, you and defending player each discard a card or sacrifice a permanent. You draw a card for each land card put into a graveyard this way.", "Encore {6}{B}{B}"],
            |d, _| {
                on(d, When::Attacks, vec![], vec![w(W3cFEffect::DiscardOrSacrificeEach)]);
                encore(d, "{6}{B}{B}");
            },
        ),
        "Spellbinding Soprano" => s(
            &["Whenever this creature attacks, instant and sorcery spells you cast this turn cost {1} less to cast.", "Encore {3}{R}"],
            |d, _| {
                on(d, When::Attacks, vec![], vec![w(W3cFEffect::SpellsCostLessThisTurn)]);
                encore(d, "{3}{R}");
            },
        ),
        "Graywater's Fixer" => s(
            &["Each outlaw creature card in your graveyard has encore {X}, where X is its mana value."],
            |d, _| d.mana_ext.w3c_f.grants_encore = Some(bolt_core::EncoreGrant::Outlaws),
        ),
        "Sliver Gravemother" => s(
            &[
                "The \"legend rule\" doesn't apply to Slivers you control.",
                "Each Sliver creature card in your graveyard has encore {X}, where X is its mana value.",
                "Encore {5}",
            ],
            |d, _| {
                d.mana_ext.w3c_f.sliver_legends = true;
                d.mana_ext.w3c_f.grants_encore = Some(bolt_core::EncoreGrant::Slivers);
                encore(d, "{5}");
            },
        ),
        "Wire Surgeons" => s(
            &["Each artifact creature card in your graveyard has encore. Its encore cost is equal to its mana cost."],
            |d, _| d.mana_ext.w3c_f.grants_encore = Some(bolt_core::EncoreGrant::Artifacts),
        ),
        _ => None,
    }
}

pub const W3_C_F_SCRIPTED: &[&str] = &[
    // Squad
    "Arco-Flagellant",
    "Gary Clone",
    "Imperial Hullbreachers",
    "Powder Ganger",
    "Securitron Squadron",
    "Sicarian Infiltrator",
    "Space Marine Devastator",
    "Ultramarines Honour Guard",
    "Vanguard Suppressor",
    "Wasteland Raider",
    "Zephyrim",
    "Emberheart Challenger",
    "Flowerfoot Swordmaster",
    "Heartfire Hero",
    "Nettle Guard",
    "Seedglaive Mentor",
    "Veteran Guardmouse",
    "Whiskerquill Scribe",
    "Whiskervale Forerunner",
    "Armory Mice",
    "Raging Battle Mouse",
    "Aid from the Cowl",
    "Call for Unity",
    "Solemn Recruit",
    "Colonel Autumn",
    "Overcharged Amalgam",
    "Sidisi, Undead Vizier",
    "Frontline Medic",
    "Legion Loyalist",
    "Paladin Elizabeth Taggerdy",
    "Sentinel Sarah Lyons",
    "Sontaran General",
    "Tajic, Blade of the Legion",
    "Angel of Indemnity",
    "Coastline Marauders",
    "Impulsive Pilferer",
    "Impulsivity",
    "Jubilation",
    "Kangee's Lieutenant",
    "Lamentation",
    "Mist Dancer",
    "Rakshasa Debaser",
    "Soul of Eternity",
    "Subterfuge",
    "Belonging",
    "Phyrexian Triniform",
    "Broodmate Tyrant",
    "Elder Arthur Maxson",
    "Jenny Flint",
    "Baron Strucker, HYDRA Overlord",
    "Iron Monger, Sadistic Tycoon",
    "Kamiz, Obscura Oculus",
    "Leader, Super-Genius",
    "Mask of the Schemer",
    "Mechanical Mobster",
    "Mob Lookout",
    "Scorpion, Seething Striker",
    "Security Bypass",
    "Swordsman, Sharp Scoundrel",
    "Trickster's Stratagem",
    "Unstable Experiment",
    "Blast-Furnace Hellkite",
    "Patron of the Nezumi",
    "Bright-Palm, Soul Awakener",
    "Conclave Sledge-Captain",
    "Death-Greeter's Champion",
    "Emergent Woodwurm",
    "Guardian Scalelord",
    "Mirror-Style Master",
    "Creative Technique",
    "Excavation Technique",
    "Healing Technique",
    "Incarnation Technique",
    "Replication Technique",
    "Silverquill Lecturer",
    "The Twelfth Doctor",
    "Transforming Flourish",
    "Change of Plans",
    "Doctor Doom, King of Latveria",
    "Glorious Purpose",
    "Lethal Scheme",
    "Obscura Confluence",
    "Villainous Hideout",
    "Eumidian Wastewaker",
    "Spellbinding Soprano",
    "Graywater's Fixer",
    "Sliver Gravemother",
    "Wire Surgeons",
];
