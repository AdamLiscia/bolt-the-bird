//! Cards push 5, round 2, lane ctrs: the parked counter cards core lane ctrs' pieces unlock
//! (bolt-core game/w5c_ctrs.rs), with core lane H's counters of every kind (game/w3c_h.rs). Card
//! text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_ctrs.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cHCount, W3cHEffect, W3cHFrom, W3cHKinds, W3cHSet, W3cHWhen};
use bolt_core::{
    LpPaEffect, W4cP910When, W5cCtrsCond, W5cCtrsEffect, W5cCtrsOf, W5cCtrsScope, W5cCtrsStatic, W5cCtrsWhen,
    W5cMeta6Effect,
};

fn lane(e: W5cCtrsEffect) -> Effect {
    Effect::LaneW5cCtrs(e)
}

const fn h(e: W3cHEffect) -> Effect {
    Effect::LaneW3cH(e)
}

/// Lane H's memory of counters as permanents leave the battlefield (and its hooks) on.
fn lane_h(d: &mut CardDef) {
    d.lp_pb.w3c_h.on = true;
}

const DRAW_ONE: Effect = Effect::Draw { who: Who::You, n: 1 };
const TWO_TO_EACH_OPPONENT: Effect = Effect::Damage {
    amount: 2,
    kicked: None,
    to: Recipient::EachOpponent,
};
const REMOVE_OWN: Effect = h(W3cHEffect::RemoveAll {
    from: W3cHFrom::Source,
    kinds: W3cHKinds::OWN,
});
const PUT_OWN: Effect = h(W3cHEffect::Put {
    on: W3cHFrom::Source,
    kind: W3cHKinds::OWN,
    n: 1,
});

/// A permanent (anyone's) or a player.
const PERMANENT_OR_PLAYER: Filter = Filter {
    any_permanent: true,
    ..Filter::ANY
};
const YOUR_PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    controller: Controller::You,
    ..Filter::ANY
};
const YOUR_LAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    lands: true,
    controller: Controller::You,
    ..Filter::ANY
};
const OTHER_YOURS: Filter = Filter {
    other: true,
    ..YOUR_CREATURE
};

/// "Monstrosity N." as `{cost}: Monstrosity N.`
fn monstrosity(d: &mut CardDef, cost: &str, n: u8) {
    activated(d, cost, false, vec![], vec![lane(W5cCtrsEffect::Monstrosity(n))]);
}

/// "When this creature dies, put its counters on [up to one] target creature you control." (or
/// "leaves the battlefield").
fn counters_on_leaving(d: &mut CardDef, when: When, up_to_one: bool) {
    lane_h(d);
    let put = lane(W5cCtrsEffect::PutCountersOf {
        of: W5cCtrsOf::Source,
        on: W5cCtrsOf::Slot(0),
    });
    let mut a = Ability::new(vec![YOUR_CREATURE], vec![put]);
    if up_to_one {
        a.min_targets = Some(0);
    }
    d.triggers.push(Trigger { when, ability: a });
}

/// Return with a finality counter.
fn finality(card: W5cCtrsOf, tapped: bool, attacking: bool, haste_eot: bool) -> Effect {
    lane(W5cCtrsEffect::ReturnFinality {
        card,
        tapped,
        attacking,
        haste_eot,
    })
}

/// A static with this scope, condition and pump.
fn static_with(
    d: &mut CardDef,
    scope: Scope,
    condition: Option<StaticCondition>,
    power: i32,
    keywords: Keywords,
) {
    static_on(d, scope, false, keywords);
    let s = d.statics.last_mut().expect("just added");
    (s.condition, s.power) = (condition, power);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- monstrosity N ----
        "Stoneshock Giant" => s(
            &[
                "{6}{R}{R}: Monstrosity 3.",
                "When this creature becomes monstrous, creatures without flying your opponents control can't block this turn.",
            ],
            |d, _| {
                monstrosity(d, "{6}{R}{R}", 3);
                let e = lane(W5cCtrsEffect::OpponentsNonFliersCantBlockThisTurn);
                on(d, When::LpHBecomesMonstrous, vec![], vec![e]);
            },
        ),
        // ---- counters that lane meta6's sunburst and the existing costs already cover ----
        "Etched Oracle" => s(
            &[
                "Sunburst",
                "{1}, Remove four +1/+1 counters from this creature: Target player draws three cards.",
            ],
            |d, _| {
                d.lp_pb.w5c_meta6.sunburst = true;
                let draw3 = Effect::Draw {
                    who: Who::TargetPlayer(0),
                    n: 3,
                };
                let n = activated(d, "{1}", false, vec![Filter::PLAYER], vec![draw3]);
                d.activated[n].remove_plus_counters = 4;
            },
        ),
        // As Druids' Repository's counter mana; the charge counters are its own kind.
        "Pentad Prism" => s(
            &["Sunburst", "Remove a charge counter from this artifact: Add one mana of any color."],
            |d, _| {
                d.lp_pb.w5c_meta6.sunburst = true;
                lane_h(d); // they cease to exist as it leaves (CR 122.2)
                d.mana = Some(ManaSource::of(&Color::ALL));
                d.mana_ext.mana_per_kind_counter = true;
                d.mana_ext.counter_mana_no_tap = true;
            },
        ),
        "Beckett Mariner, Impetuous Ensign" => s(
            &["Reckless Behavior — Whenever Beckett Mariner becomes tapped, put a promotion counter on her. Then if there are three or more promotion counters on her, remove those counters and she deals 2 damage to each opponent."],
            |d, _| {
                lane_h(d); // promotion counters are her own kind, gone as she leaves
                d.keywords = d.keywords.with(Keywords::FIRST_STRIKE);
                let then = h(W3cHEffect::If {
                    count: W3cHCount::OnSource(W3cHKinds::OWN),
                    at_least: 3,
                    then: &[REMOVE_OWN, TWO_TO_EACH_OPPONENT],
                    otherwise: &[],
                });
                on(d, When::BecomesTapped, vec![], vec![PUT_OWN, then]);
            },
        ),
        "Dual-Sun Technique" => s(
            &["Target creature you control gains double strike until end of turn. If it has a +1/+1 counter on it, draw a card."],
            |d, _| {
                let strike = Effect::Grant {
                    slot: 0,
                    keywords: Keywords::DOUBLE_STRIKE,
                };
                let draw = h(W3cHEffect::If {
                    count: W3cHCount::OnSlot(0, W3cHKinds::PLUS),
                    at_least: 1,
                    then: &[DRAW_ONE],
                    otherwise: &[],
                });
                spell(d, vec![YOUR_CREATURE], vec![strike, draw]);
            },
        ),
        "Rayblade Trooper" => s(
            &[
                "When this creature enters, put a +1/+1 counter on target creature you control.",
                "Whenever a nontoken creature you control with a +1/+1 counter on it dies, create a 1/1 white Human Soldier creature token.",
                "Warp {1}{W}",
            ],
            |d, t| {
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                let dies = When::W3cH(W3cHWhen::CreatureDiesWith {
                    whose: Controller::You,
                    nontoken: true,
                    kinds: W3cHKinds::PLUS,
                });
                let soldier = Effect::CreateToken {
                    who: Who::You,
                    def: t.human_soldier,
                    n: 1,
                };
                on(d, dies, vec![], vec![soldier]);
                d.warp = ManaCost::parse("{1}{W}");
            },
        ),
        // As Bristlebane Battler.
        "Reluctant Dounguard" => s(
            &[
                "This creature enters with two -1/-1 counters on it.",
                "Whenever another creature you control enters while this creature has a -1/-1 counter on it, remove a -1/-1 counter from this creature.",
            ],
            |d, _| {
                d.mana_ext.enters_with_minus_counters = 2;
                lane_h(d);
                let has = Condition::W3cHAtLeast(W3cHCount::OnSource(W3cHKinds::MINUS), 1);
                let remove = h(W3cHEffect::Remove {
                    from: W3cHFrom::Source,
                    kinds: W3cHKinds::MINUS,
                    n: 1,
                    up_to: false,
                });
                conditional(d, When::AnotherCreatureYouControlEnters, has, vec![], vec![remove]);
            },
        ),
        "Summon: Knights of Round" => s(
            &[
                "I, II, III, IV — Create three 2/2 white Knight creature tokens.",
                "V — Ultimate End — Other creatures you control get +2/+2 until end of turn. Put an indestructible counter on each of them.",
            ],
            |d, t| {
                d.keywords = d.keywords.with(Keywords::INDESTRUCTIBLE);
                let knights = Effect::CreateToken {
                    who: Who::You,
                    def: t.grown("knight_2_2_white"),
                    n: 3,
                };
                for n in 1..=4 {
                    chapter(d, n, Ability::new(vec![], vec![knights]));
                }
                const OTHERS: W3cHSet = W3cHSet::Filter(&OTHER_YOURS);
                let pump = h(W3cHEffect::PumpEach {
                    set: OTHERS,
                    power: 2,
                    toughness: 2,
                    keywords: Keywords::NONE,
                });
                let counter = h(W3cHEffect::Put {
                    on: W3cHFrom::Among(OTHERS),
                    kind: W3cHKinds::Keyword(Keywords::INDESTRUCTIBLE),
                    n: 1,
                });
                chapter(d, 5, Ability::new(vec![], vec![pump, counter]));
            },
        ),
        // ---- "put its counters on" ----
        "Graft Surgeon" => s(
            &[
                "This creature enters with a +1/+1 counter on it.",
                "When this creature dies, put its counters on up to one target creature you control.",
            ],
            |d, _| {
                d.enters_counters = Some((1, Condition::Always));
                counters_on_leaving(d, When::Dies, true);
            },
        ),
        "Dockworker Drone" => s(
            &[
                "This creature enters with a +1/+1 counter on it.",
                "When this creature dies, put its counters on target creature you control.",
            ],
            |d, _| {
                d.enters_counters = Some((1, Condition::Always));
                counters_on_leaving(d, When::Dies, false);
            },
        ),
        "Scolding Administrator" => s(
            &[
                "Repartee — Whenever you cast an instant or sorcery spell that targets a creature, put a +1/+1 counter on this creature.",
                "When this creature dies, if it had counters on it, put those counters on up to one target creature.",
            ],
            |d, _| {
                lane_h(d);
                d.keywords = d.keywords.with(Keywords::MENACE);
                let repartee = When::W4cP910(W4cP910When::YouCastSpellTargetingCreature);
                on(d, repartee, vec![], vec![Effect::CountersSelf { n: 1 }]);
                let put = lane(W5cCtrsEffect::PutCountersOf {
                    of: W5cCtrsOf::Event,
                    on: W5cCtrsOf::Slot(0),
                });
                let when = When::LaneW5cCtrs(W5cCtrsWhen::ThisDiesWithCounters);
                d.triggers.push(Trigger {
                    when,
                    ability: up_to(vec![CREATURE], vec![put]),
                });
            },
        ),
        // Lane meta6's "you may sacrifice another creature or artifact. If you do," (`No`: the rest
        // of the ability doesn't happen).
        "Hei Bai, Spirit of Balance" => s(
            &[
                "Whenever Hei Bai enters or attacks, you may sacrifice another creature or artifact. If you do, put two +1/+1 counters on Hei Bai.",
                "When Hei Bai leaves the battlefield, put its counters on target creature you control.",
            ],
            |d, _| {
                let sac = Effect::LaneW5cMeta6(W5cMeta6Effect::MaySacrificeAnotherArtifactOrCreature);
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![], vec![sac, Effect::CountersSelf { n: 2 }]);
                }
                counters_on_leaving(d, When::LeavesBattlefield, false);
            },
        ),
        "Felisa, Fang of Silverquill" => s(
            &[
                "Mentor",
                "Whenever a nontoken creature you control dies, if it had counters on it, create X tapped 2/1 white and black Inkling creature tokens with flying, where X is the number of counters it had on it.",
            ],
            |d, t| {
                d.keywords = d.keywords.with(Keywords::FLYING);
                let lesser = Filter {
                    attacking: true,
                    power_less_than_source: true,
                    ..CREATURE
                };
                on(d, When::Attacks, vec![lesser], vec![Effect::Counters { slot: 0, n: 1 }]);
                let dies = When::W3cH(W3cHWhen::CreatureDiesWith {
                    whose: Controller::You,
                    nontoken: true,
                    kinds: W3cHKinds::Any,
                });
                let inklings = lane(W5cCtrsEffect::TappedTokensPerAmount { def: t.inkling });
                on(d, dies, vec![], vec![inklings]);
            },
        ),
        // ---- small counter effects ----
        "Teyo, Lightshield Expert" => s(
            &["When Teyo enters, target permanent you control gains hexproof until end of turn. Put a +1/+1 counter on it if it's a creature. Put a loyalty counter on it if it's a planeswalker."],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::FLASH);
                let hexproof = Effect::Grant {
                    slot: 0,
                    keywords: Keywords::HEXPROOF,
                };
                let counter = lane(W5cCtrsEffect::PlusOrLoyaltyBySlotType(0));
                on(d, When::Enters, vec![YOUR_PERMANENT], vec![hexproof, counter]);
            },
        ),
        "The Doctor, EMH" => s(
            &["When The Doctor enters, put a +1/+1 counter on target creature. Then put a +1/+1 counter on each creature you control with a counter on it."],
            |d, _| {
                let each = lane(W5cCtrsEffect::PlusOnEachYourCreatureWithCounter);
                on(d, When::Enters, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, each]);
            },
        ),
        "Powerful Broker" => s(
            &["{T}: For each kind of counter on target permanent or player, give that permanent or player another counter of that kind. Activate only as a sorcery."],
            |d, _| {
                let e = lane(W5cCtrsEffect::AnotherOfEachKind(0));
                let n = activated(d, "", true, vec![PERMANENT_OR_PLAYER], vec![e]);
                d.activated[n].sorcery = true;
            },
        ),
        "Skyship Plunderer" => s(
            &["Whenever this creature deals combat damage to a player, for each kind of counter on target permanent or player, give that permanent or player another counter of that kind."],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::FLYING);
                let e = lane(W5cCtrsEffect::AnotherOfEachKind(0));
                on(d, When::DealsCombatDamageToPlayer, vec![PERMANENT_OR_PLAYER], vec![e]);
            },
        ),
        "Procrastinate" => s(
            &["Tap target creature. Put twice X stun counters on it."],
            |d, _| {
                let stun = lane(W5cCtrsEffect::PutTwiceX { slot: 0, kind: 2 });
                spell(d, vec![CREATURE], vec![Effect::Tap(0), stun]);
            },
        ),
        // ---- own kinds of counters ----
        "Crescendo of War" => s(
            &[
                "At the beginning of each upkeep, put a strife counter on this enchantment.",
                "Attacking creatures get +1/+0 for each strife counter on this enchantment.",
                "Blocking creatures you control get +1/+0 for each strife counter on this enchantment.",
            ],
            |d, _| {
                lane_h(d);
                on(d, When::Upkeep { your_turn_only: false }, vec![], vec![PUT_OWN]);
                for scope in [W5cCtrsScope::AttackingCreatures, W5cCtrsScope::YourBlockingCreatures] {
                    static_with(d, Scope::W5cCtrs(scope), None, 1, Keywords::NONE);
                    d.statics.last_mut().expect("just added").scale = Some(Scale::W3cHPerCounterOnSource(W3cHKinds::OWN));
                }
            },
        ),
        "Charging Cinderhorn" => s(
            &["At the beginning of each player's end step, if no creatures attacked this turn, put a fury counter on this creature. Then this creature deals damage equal to the number of fury counters on it to that player."],
            |d, _| {
                lane_h(d);
                d.keywords = d.keywords.with(Keywords::HASTE);
                let quiet = Condition::W5cCtrs(W5cCtrsCond::NoCreaturesAttackedThisTurn);
                let burn = lane(W5cCtrsEffect::DamageActivePlayerByOwnCounters);
                conditional(d, When::EndStep { your_turn_only: false }, quiet, vec![], vec![PUT_OWN, burn]);
            },
        ),
        // ---- "you put +1/+1 counters" ----
        "Earth Kingdom General" => s(
            &[
                "When this creature enters, earthbend 2.",
                "Whenever you put one or more +1/+1 counters on a creature, you may gain that much life. Do this only once each turn.",
            ],
            |d, _| {
                let bend = Effect::LaneLpPa(LpPaEffect::Earthbend { slot: 0, n: 2 });
                on(d, When::Enters, vec![YOUR_LAND], vec![bend]);
                let when = When::LaneW5cCtrs(W5cCtrsWhen::YouPutPlus {
                    another: false,
                    once: false,
                });
                may(d, when, vec![], vec![lane(W5cCtrsEffect::GainAmountOnceEachTurn)]);
            },
        ),
        "Knight of Wundagore" => s(
            &["Whenever you put a +1/+1 counter on another creature, put a +1/+1 counter on this creature. This ability triggers only once each turn."],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::TRAMPLE);
                let when = When::LaneW5cCtrs(W5cCtrsWhen::YouPutPlus {
                    another: true,
                    once: true,
                });
                on(d, when, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Beast, Erudite Aerialist" => s(
            &[
                "As long as you've put one or more +1/+1 counters on Beast this turn, he has flying.",
                "Whenever Beast deals combat damage to a player, draw a card.",
            ],
            |d, _| {
                let put = StaticCondition::W5cCtrs(W5cCtrsStatic::YouPutPlusOnThisThisTurn);
                static_with(d, Scope::This, Some(put), 0, Keywords::FLYING);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1)]);
            },
        ),
        "Kid Loki" => s(
            &[
                "Each creature you control that you've put one or more +1/+1 counters on this turn has hexproof.",
                "Whenever you draw your second card each turn, put a +1/+1 counter on Kid Loki.",
            ],
            |d, _| {
                let scope = Scope::W5cCtrs(W5cCtrsScope::YourCreaturesYouPutPlusOnThisTurn);
                static_with(d, scope, None, 0, Keywords::HEXPROOF);
                on(d, When::YouDrawSecond, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        // ---- replacements ----
        "Oath of Gideon" => s(
            &[
                "When Oath of Gideon enters, create two 1/1 white Kor Ally creature tokens.",
                "Each planeswalker you control enters with an additional loyalty counter on it.",
            ],
            |d, t| {
                let allies = Effect::CreateToken {
                    who: Who::You,
                    def: t.grown("kor_ally_1_1_white"),
                    n: 2,
                };
                on(d, When::Enters, vec![], vec![allies]);
                d.lp_pb.w5c_ctrs.walkers_enter_with_one_more = true;
            },
        ),
        "Caradora, Heart of Alacria" => s(
            &[
                "When Caradora enters, you may search your library for a Mount or Vehicle card, reveal it, put it into your hand, then shuffle.",
                "If one or more +1/+1 counters would be put on a creature or Vehicle you control, that many plus one +1/+1 counters are put on it instead.",
            ],
            |d, _| {
                let find = search(SearchFor::AnySubtype(&["Mount", "Vehicle"]), SearchTo::Hand);
                may(d, When::Enters, vec![], vec![find]);
                d.lp_pb.w5c_ctrs.plus_one_on_creature_or_vehicle = true;
            },
        ),
        // ---- return with a finality counter ----
        "Relentless X-ATM092" => s(
            &[
                "This creature can't be blocked except by three or more creatures.",
                "{8}: Return this card from your graveyard to the battlefield tapped with a finality counter on it.",
            ],
            |d, _| {
                d.mana_ext.min_blockers = 3;
                let back = finality(W5cCtrsOf::Source, true, false, false);
                let n = activated(d, "{8}", false, vec![], vec![back]);
                d.activated[n].from_graveyard = true;
            },
        ),
        "Grim Reaper, Lethal Legionnaire" => s(
            &["Whenever Grim Reaper attacks, you may pay {3}{B}. When you do, return target creature card from your graveyard to the battlefield tapped and attacking with a finality counter on it."],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{3}{B}").expect("cost"));
                on(d, When::Attacks, vec![], vec![pay, Effect::Reflexive(1)]);
                let back = finality(W5cCtrsOf::Slot(0), true, true, false);
                on(d, When::Never, vec![graveyard_cards(true, Controller::You)], vec![back]); // trigger 1: "when you do"
            },
        ),
        // Rally counters are its own kind.
        "Aligned Heart" => s(
            &["Flurry — Whenever you cast your second spell each turn, put a rally counter on this enchantment. Then create a 1/1 white Monk creature token with prowess for each rally counter on it."],
            |d, t| {
                lane_h(d);
                let monks = h(W3cHEffect::Tokens {
                    count: W3cHCount::OnSource(W3cHKinds::OWN),
                    def: t.monk,
                    attacking: false,
                });
                flurry(d, vec![], vec![PUT_OWN, monks]);
            },
        ),
        "Slumbering Walker" => s(
            &[
                "This creature enters with two -1/-1 counters on it.",
                "At the beginning of your end step, you may remove a counter from this creature. When you do, return target creature card with power 2 or less from your graveyard to the battlefield.",
            ],
            |d, _| {
                lane_h(d);
                d.mana_ext.enters_with_minus_counters = 2;
                let remove = h(W3cHEffect::Remove {
                    from: W3cHFrom::Source,
                    kinds: W3cHKinds::Any,
                    n: 1,
                    up_to: true,
                });
                let when_you_do = h(W3cHEffect::If {
                    count: W3cHCount::Removed,
                    at_least: 1,
                    then: &[Effect::Reflexive(1)],
                    otherwise: &[],
                });
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![remove, when_you_do]);
                let small = Filter {
                    creature_max_power: Some(2),
                    ..graveyard_cards(true, Controller::You)
                };
                on(d, When::Never, vec![small], vec![Effect::Reanimate(0)]); // trigger 1: "when you do"
            },
        ),
        "Buzzard-Wasp Colony" => s(
            &[
                "When this creature enters, you may sacrifice an artifact or creature. If you do, draw a card.",
                "Whenever another creature you control dies, if it had counters on it, put its counters on this creature.",
            ],
            |d, _| {
                lane_h(d);
                d.keywords = d.keywords.with(Keywords::FLYING);
                on(d, When::Enters, vec![], vec![Effect::MaySacrificeArtifactOrCreature, DRAW_ONE]);
                let when = When::LaneW5cCtrs(W5cCtrsWhen::AnotherCreatureYouControlDiesWithCounters);
                let put = lane(W5cCtrsEffect::PutCountersOf {
                    of: W5cCtrsOf::Event,
                    on: W5cCtrsOf::Source,
                });
                on(d, when, vec![], vec![put]);
            },
        ),
        // As Fleetwheel Cruiser, with Relentless X-ATM092's return.
        "Gastal Thrillroller" => s(
            &[
                "When this Vehicle enters, it becomes an artifact creature until end of turn.",
                "Crew 2",
                "{2}{R}, Discard a card: Return this card from your graveyard to the battlefield with a finality counter on it. Activate only as a sorcery.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::TRAMPLE).with(Keywords::HASTE);
                on(d, When::Enters, vec![], vec![Effect::CrewedSelf]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
                let back = finality(W5cCtrsOf::Source, false, false, false);
                let n = activated(d, "{2}{R}", false, vec![], vec![back]);
                d.activated[n].from_graveyard = true;
                d.activated[n].discard_cost = true;
                d.activated[n].sorcery = true;
            },
        ),
        _ => None,
    }
}

pub const W5_CTRS_SCRIPTED: &[&str] = &[
    "Stoneshock Giant",
    "Etched Oracle",
    "Pentad Prism",
    "Beckett Mariner, Impetuous Ensign",
    "Dual-Sun Technique",
    "Rayblade Trooper",
    "Reluctant Dounguard",
    "Summon: Knights of Round",
    "Graft Surgeon",
    "Dockworker Drone",
    "Scolding Administrator",
    "Hei Bai, Spirit of Balance",
    "Felisa, Fang of Silverquill",
    "Teyo, Lightshield Expert",
    "The Doctor, EMH",
    "Powerful Broker",
    "Skyship Plunderer",
    "Procrastinate",
    "Crescendo of War",
    "Charging Cinderhorn",
    "Earth Kingdom General",
    "Knight of Wundagore",
    "Beast, Erudite Aerialist",
    "Kid Loki",
    "Oath of Gideon",
    "Caradora, Heart of Alacria",
    "Relentless X-ATM092",
    "Grim Reaper, Lethal Legionnaire",
    "Aligned Heart",
    "Slumbering Walker",
    "Buzzard-Wasp Colony",
    "Gastal Thrillroller",
];
