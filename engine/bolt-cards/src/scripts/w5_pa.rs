//! Cards push 5, lane PA: Commander precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_pa.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cBCond, W3cBEffect, W3cWhen, W3cWhich};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::W4cP910Effect;
use bolt_core::{LpNsEffect, LpPbEffect, W3cDAmount, W3cDCount};
use bolt_core::{W3cHEffect, W3cHFrom, W3cHKinds};
use bolt_core::{W4cP2Gives, W4cP2Who};
use bolt_core::{W4cP3Effect, W4cP3From, W4cP3Pick, W4cP3Then, W4cP3What, W4cP3Who};
use std::sync::Arc;

/// Artifact creatures you control.
const ARTIFACT_CREATURES: W4cP2Who = W4cP2Who {
    artifact: true,
    ..W4cP2Who::YOUR_CREATURES
};

/// "Artifact creatures you control have \"Whenever this creature deals combat damage to a player,
/// [effect].\"", as Organic Avulsion Unit's group and Markov Blademaster's trigger.
fn artifact_creatures_on_hit(d: &mut CardDef, effect: Effect) {
    let g = W4cP2Gives::trigger(When::DealsCombatDamageToPlayer, vec![], vec![effect]);
    d.mana_ext.w4c_p2.grant(ARTIFACT_CREATURES, g);
}

/// Melee (CR 702.121a), as Adriana, Captain of the Guard's.
fn melee() -> Arc<W4cP2Gives> {
    W4cP2Gives::trigger(
        When::Attacks,
        vec![],
        vec![Effect::LaneLpPb(LpPbEffect::GrowMelee)],
    )
}

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// "Miracle {cost}" (CR 702.94), as Reforge the Soul and Terminus.
fn miracle(d: &mut CardDef, cost: &str) {
    d.lp_ns.miracle = ManaCost::parse(cost);
    on(
        d,
        When::LpNsMiracle,
        vec![],
        vec![Effect::LaneLpNs(LpNsEffect::MiracleCastWindow)],
    );
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Threshold is read as it resolves (the spell itself is on the stack, not in the graveyard).
        "Stitch Together" => s(
            &[
                "Return target creature card from your graveyard to your hand.",
                "Threshold — Return that card from your graveyard to the battlefield instead if there are seven or more cards in your graveyard.",
            ],
            |d, _| {
                let branch = Effect::LaneW3cB(W3cBEffect::If {
                    cond: &W3cBCond::Holds(Condition::Threshold),
                    then: &[Effect::Reanimate(0)],
                    otherwise: &[Effect::Bounce(0)],
                });
                spell(d, vec![graveyard_cards(true, Controller::You)], vec![branch]);
            },
        ),
        // The dies trigger as Theoretical Duplication's "nontoken creature an opponent controls";
        // the tapped Zombie as Xathrid Necromancer's.
        "Overseer of the Damned" => s(
            &[
                "When this creature enters, you may destroy target creature.",
                "Whenever a nontoken creature an opponent controls dies, create a tapped 2/2 black Zombie creature token.",
            ],
            |d, t| {
                may(d, When::Enters, vec![CREATURE], vec![Effect::Destroy(0)]);
                let theirs = W3cWhich { nontoken: true, yours: Some(false), ..W3cWhich::CREATURE };
                let zombie = Effect::CreateTokensTapped { def: t.zombie, n: 1 };
                on(d, When::W3cC(W3cWhen::Dies(theirs)), vec![], vec![zombie]);
            },
        ),
        // As Coastal Breach's bounce, with the miracle as Terminus's.
        "Devastation Tide" => s(
            &[
                "Return all nonland permanents to their owners' hands.",
                "Miracle {1}{U}",
            ],
            |d, _| {
                spell(d, vec![], vec![Effect::BounceAllExceptLandsAndSubtypes(&[])]);
                miracle(d, "{1}{U}");
            },
        ),
        // Tiered as Thunder Magic's. Blade Beam's "with different controllers" as Mass Mutiny's
        // per-player slots (every chosen target has a different controller, any number of them).
        // Omnislash as Sunblast Angel's "destroy all tapped creatures".
        "Cloud's Limit Break" => s(
            &[
                "Tiered",
                "• Cross-Slash — {0} — Destroy target tapped creature.",
                "• Blade Beam — {1} — Destroy any number of target tapped creatures with different controllers.",
                "• Omnislash — {3}{W} — Destroy all tapped creatures.",
            ],
            |d, _| {
                let tapped = Filter { tapped_only: true, ..CREATURE };
                let cross = Ability::new(vec![tapped], vec![Effect::Destroy(0)]);
                let beam = up_to(
                    per_player(tapped, bolt_core::LpPdSlot::EachUpTo),
                    per_slot(tapped, Effect::Destroy),
                );
                let omni = Ability::new(vec![], vec![Effect::LaneLpPb(LpPbEffect::GrowDestroyAllTappedCreatures)]);
                modes(d, vec![cross, beam, omni]);
                d.mode_costs = ["{0}", "{1}", "{3}{W}"]
                    .map(|c| ManaCost::parse(c).expect("a mana cost"))
                    .to_vec();
            },
        ),
        // The prevention as Phantom Nishoba's (lane H's `phantom`).
        "Phantom Nantuko" => s(
            &[
                "This creature enters with two +1/+1 counters on it.",
                "If damage would be dealt to this creature, prevent that damage. Remove a +1/+1 counter from this creature.",
                "{T}: Put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                d.lp_pb.w3c_h.phantom = true;
                d.enters_counters = Some((2, Condition::Always));
                activated(d, "", true, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        // ---- Round 2 ----
        // The pumps as Monoist Circuit-Feeder's (lane A), with X the ability's X.
        "Drana, Kalastria Bloodchief" => s(
            &["{X}{B}{B}: Target creature gets -0/-X until end of turn and Drana gets +X/+0 until end of turn."],
            |d, _| {
                let fx = vec![
                    run(N::X, Do::Pump { on: On::Slot(0), power: 0, toughness: -1 }),
                    run(N::X, Do::Pump { on: On::Source, power: 1, toughness: 0 }),
                ];
                activated(d, "{X}{B}{B}", false, vec![CREATURE], fx);
            },
        ),
        // Devour as Mycoloth's; the others' counters as lane A's `others_enter_counters`.
        "Bloodspore Thrinax" => s(
            &[
                "Devour 1",
                "Each other creature you control enters with an additional X +1/+1 counters on it, where X is the number of +1/+1 counters on this creature.",
            ],
            |d, _| {
                d.mana_ext.devour = 1;
                let creature = What { creature: true, ..What::ANY };
                d.subsystems.w3c_a.others_enter_counters = Some((creature, N::Source(Stat::PlusCounters)));
            },
        ),
        "Kaseto, Orochi Archmage" => s(
            &["{G}{U}: Target creature can't be blocked this turn. If that creature is a Snake, it gets +2/+2 until end of turn."],
            |d, _| {
                let snake = Effect::LaneW3cB(W3cBEffect::If {
                    cond: &W3cBCond::SlotHasSubtype { slot: 0, sub: "Snake" },
                    then: &[Effect::Pump { slot: 0, power: 2, toughness: 2 }],
                    otherwise: &[],
                });
                let fx = vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }, snake];
                activated(d, "{G}{U}", false, vec![CREATURE], fx);
            },
        ),
        // Every creature that entered this turn, anyone's.
        "Novijen, Heart of Progress" => s(
            &["{T}: Add {C}.", "{G}{U}, {T}: Put a +1/+1 counter on each creature that entered this turn."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let new = What { creature: true, entered_this_turn: true, ..What::ANY };
                let fx = vec![run(N::Fixed(1), Do::Counters(On::Each(W::Everyone, new)))];
                activated(d, "{G}{U}", true, vec![], fx);
            },
        ),
        // Gaea's Blessing's player-then-their-cards slots; "any number" capped at 20 cards (the
        // X-target cap of Dregs of Sorrow).
        "Loaming Shaman" => s(
            &["When this creature enters, target player shuffles any number of target cards from their graveyard into their library."],
            |d, _| {
                let theirs = Filter { w4c_p910_first_targets_graveyard: true, ..graveyard_cards(false, Controller::Any) };
                let mut targets = vec![Filter::PLAYER];
                targets.extend([theirs; 20]);
                let mut a = Ability::new(targets, vec![Effect::LaneW4cP910(W4cP910Effect::ShufflesTargetsIntoLibrary)]);
                a.min_targets = Some(1);
                d.triggers.push(Trigger { when: When::Enters, ability: a });
            },
        ),
        // Every attacking creature (only the active player attacks).
        "Victory's Herald" => s(
            &["Whenever this creature attacks, attacking creatures gain flying and lifelink until end of turn."],
            |d, _| {
                let attackers = What { creature: true, attacking: true, ..What::ANY };
                let grant = W3cAEffect::Grant(On::Each(W::Everyone, attackers), Keywords::FLYING.with(Keywords::LIFELINK));
                on(d, When::Attacks, vec![], vec![grant.effect()]);
            },
        ),
        // The entering creature is the trigger's object; its power as it resolves (last known if gone).
        "Hamletback Goliath" => s(
            &["Whenever another creature enters, you may put X +1/+1 counters on this creature, where X is that creature's power."],
            |d, _| {
                let other = W3cWhich { other: true, ..W3cWhich::CREATURE };
                let grow = run(N::Extra(Stat::Power), Do::Counters(On::Source));
                may(d, When::W3cC(W3cWhen::Enters(other)), vec![], vec![grow]);
            },
        ),
        // Undaunted as Coastal Breach's.
        "Sublime Exhalation" => s(&["Undaunted", "Destroy all creatures."], |d, _| {
            d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(W3cDCount::Opponents, 1));
            spell(d, vec![], vec![Effect::DestroyAllCreatures]);
        }),
        // Every nonempty set of the three modes as Kill! Maim! Burn! (one creature with flying, one
        // without, so the two creature slots can't be the same creature).
        "Clan Defiance" => s(
            &[
                "Choose one or more —",
                "• Clan Defiance deals X damage to target creature with flying.",
                "• Clan Defiance deals X damage to target creature without flying.",
                "• Clan Defiance deals X damage to target player or planeswalker.",
            ],
            |d, _| {
                let flier = Filter { creature_needs_flying: true, ..CREATURE };
                let ground = Filter { creature_without_flying: true, ..CREATURE };
                let face = Filter { creatures: false, ..Filter::ANY };
                let kinds = [flier, ground, face];
                let sets = (1u32..8).map(|m| {
                    let chosen: Vec<usize> = (0..3).filter(|i| m & (1 << i) != 0).collect();
                    let effects = (0..chosen.len()).map(|k| run(N::X, Do::Damage(To::Slot(k as u8)))).collect();
                    Ability::new(chosen.iter().map(|&i| kinds[i]).collect(), effects)
                });
                modes(d, sets.collect());
            },
        ),
        // The counter cost as lane H's; the search's "reveal" isn't modelled.
        "Realm Seekers" => s(
            &[
                "This creature enters with X +1/+1 counters on it, where X is the total number of cards in all players' hands.",
                "{2}{G}, Remove a +1/+1 counter from this creature: Search your library for a land card, reveal it, put it into your hand, then shuffle.",
            ],
            |d, _| {
                d.subsystems.w3c_a.enters_counters = Some(N::Hand(W::Everyone));
                d.lp_pb.w3c_h.on = true;
                let n = activated(d, "{2}{G}", false, vec![], vec![search(SearchFor::Land, SearchTo::Hand)]);
                d.activated[n].w3c_h.remove = Some((bolt_core::effect::W3cHKinds::PLUS, 1));
            },
        ),
        // Tribute to Hunger's sacrifice, at any target player; rebound as Nomads' Assembly's.
        "Consuming Vapors" => s(
            &[
                "Target player sacrifices a creature of their choice. You gain life equal to that creature's toughness.",
                "Rebound",
            ],
            |d, _| {
                let take = W4cP3Pick {
                    who: W4cP3Who::Slot(0),
                    by_you: false,
                    from: W4cP3From::Controls(W4cP3What::Creature),
                    may: false,
                    distinct: false,
                    then: W4cP3Then::SacrificeForToughness,
                };
                spell(d, vec![Filter::PLAYER], vec![Effect::LaneW4cP3(W4cP3Effect::Pick(take)), Effect::Rebound]);
            },
        ),
        // "X target": 20 slots, exactly X filled, as Dregs of Sorrow.
        "Heliod's Intervention" => s(
            &[
                "Choose one —",
                "• Destroy X target artifacts and/or enchantments.",
                "• Target player gains twice X life.",
            ],
            |d, _| {
                let mut destroy = Ability::new(vec![ARTIFACT_OR_ENCHANTMENT; 20], (0..20).map(Effect::Destroy).collect());
                destroy.min_targets = Some(0);
                destroy.targets_exactly_x = true;
                let gain = run(N::Times(2, &N::X), Do::GainLife(W::Slot(0)));
                modes(d, vec![destroy, Ability::new(vec![Filter::PLAYER], vec![gain])]);
            },
        ),
        // ---- Round 3 ----
        // Arvad's "other legendary creatures you control": the source is an enchantment, so "other"
        // leaves nothing out unless something animates it.
        // CAP: an animated, legendary Day of Destiny doesn't pump itself (the scope says "other").
        "Day of Destiny" => s(&["Legendary creatures you control get +2/+2."], |d, _| {
            static_on(d, Scope::W4cReady5OtherYourLegendaryCreatures, false, Keywords::NONE);
            let st = d.statics.last_mut().expect("just added");
            (st.power, st.toughness) = (2, 2);
        }),
        // Another Zombie, anyone's, by lane C's dies trigger; itself by its own dies trigger (one
        // ability: never both for the same death, since lane C's is "another").
        "Vengeful Dead" => s(&["Whenever this creature or another Zombie dies, each opponent loses 1 life."], |d, _| {
            let drain = Effect::LoseLife { who: Who::EachOpponent, n: 1 };
            let zombie = W3cWhich { other: true, subtype: Some("Zombie"), ..W3cWhich::CREATURE };
            on(d, When::W3cC(W3cWhen::Dies(zombie)), vec![], vec![drain]);
            on(d, When::Dies, vec![], vec![drain]);
        }),
        // The discard cost as Mindbreak Trap's; the counter cost as Experiment One's.
        "Mindless Automaton" => s(
            &[
                "This creature enters with two +1/+1 counters on it.",
                "{1}, Discard a card: Put a +1/+1 counter on this creature.",
                "Remove two +1/+1 counters from this creature: Draw a card.",
            ],
            |d, _| {
                d.enters_counters = Some((2, Condition::Always));
                let n = activated(d, "{1}", false, vec![], vec![Effect::CountersSelf { n: 1 }]);
                d.activated[n].discard_any_card = true;
                let n = activated(d, "", false, vec![], vec![draw(1)]);
                d.activated[n].remove_plus_counters = 2;
            },
        ),
        "Thunderwolf Cavalry" => s(
            &["Crushing Teeth — Whenever this creature deals combat damage to a player, put a +1/+1 counter on each other creature you control."],
            |d, _| {
                let others = What { creature: true, other: true, ..What::ANY };
                let grow = run(N::Fixed(1), Do::Counters(On::Each(W::You, others)));
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![grow]);
            },
        ),
        // The land return as Titania, Voice of Gaea's.
        "World Shaper" => s(
            &[
                "Whenever this creature attacks, you may mill three cards.",
                "When this creature dies, return all land cards from your graveyard to the battlefield tapped.",
            ],
            |d, _| {
                may(d, When::Attacks, vec![], vec![Effect::Mill { who: Who::You, n: 3 }]);
                on(d, When::Dies, vec![], vec![Effect::ReturnLandsFromGraveyardTapped]);
            },
        ),
        // ---- Round 4 ----
        // Crew as Ribskiff's; the look as Monumental Henge's.
        "Weatherlight" => s(
            &[
                "Whenever Weatherlight deals combat damage to a player, look at the top five cards of your library. You may reveal a historic card from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
                "Crew 3",
            ],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 5,
                    pick: Pick::LpPbHistoric,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomRandom,
                };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![look]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 3;
            },
        ),
        // "Create that many" as The Reaver Cleaver's Treasures, with the green and white Citizen.
        "Scepter of Celebration" => s(
            &[
                "Equipped creature gets +2/+0 and has trample.",
                "Whenever equipped creature deals combat damage to a player, create that many 1/1 green and white Citizen creature tokens.",
                "Equip {3}",
            ],
            |d, t| {
                attached(d, false, 2, 0, Keywords::TRAMPLE);
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![Effect::CreateTokensAmount { def: t.citizen }]);
                equip(d, "{3}");
            },
        ),
        // Its extra creature types are part of the card in every zone; the party as Malakir
        // Blood-Priest's. "Choose a Background" is deck building.
        "Burakos, Party Leader" => s(
            &[
                "Burakos is also a Cleric, Rogue, Warrior, and Wizard.",
                "Whenever Burakos attacks, defending player loses X life and you create X Treasure tokens, where X is the number of creatures in your party.",
                "Choose a Background",
            ],
            |d, t| {
                d.subtypes.extend(["Cleric", "Rogue", "Warrior", "Wizard"].map(String::from));
                let fx = vec![
                    run(N::Party, Do::LoseLife(W::About)),
                    run(N::Party, Do::Tokens { who: W::You, def: t.treasure }),
                ];
                on(d, When::Attacks, vec![], fx);
            },
        ),
        // The flying counter as Hexavus's (lane H's keyword counter).
        "Wingspan Mentor" => s(
            &[
                "When this creature enters, put a flying counter on target non-Human creature you control.",
                "{2}{U}, {T}: Put a +1/+1 counter on each creature you control with flying.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                let non_human = Filter { not_subtype: Some("Human"), ..YOUR_CREATURE };
                let fly = Effect::LaneW3cH(W3cHEffect::Put {
                    on: W3cHFrom::Slot(0),
                    kind: W3cHKinds::Keyword(Keywords::FLYING),
                    n: 1,
                });
                on(d, When::Enters, vec![non_human], vec![fly]);
                let fliers = What { creature: true, keywords: Some(Keywords::FLYING), ..What::ANY };
                activated(d, "{2}{U}", true, vec![], vec![run(N::Fixed(1), Do::Counters(On::Each(W::You, fliers)))]);
            },
        ),
        // Chapter I as Sheoldred's Edict's first mode; II counts opponents; III's count reads what
        // the exile moved, by owner.
        "Sins of the Father" => s(
            &[
                "I — Each opponent sacrifices a nontoken creature of their choice.",
                "II — For each opponent, you create a 2/1 red Klingon Warrior creature token with haste.",
                "III — Exile target player's graveyard. Each opponent loses life equal to the number of creature cards exiled this way.",
            ],
            |d, t| {
                let klingon = t.grown("klingon_warrior_2_1_red_haste");
                chapter(d, 1, Ability::new(vec![], vec![Effect::OpponentSacrificesOfKind(0)]));
                let tokens = run(N::OpponentCount, Do::Tokens { who: W::You, def: klingon });
                chapter(d, 2, Ability::new(vec![], vec![tokens]));
                let exile = W3cAEffect::ExileCards(W::Slot(0), What::ANY).effect();
                let creatures = N::ThisWay(W::Everyone, What { creature: true, ..What::ANY });
                let drain = run(creatures, Do::LoseLife(W::Opponents));
                chapter(d, 3, Ability::new(vec![Filter::PLAYER], vec![exile, drain]));
            },
        ),
        "Glory to the Empire!" => s(
            &[
                "When this enchantment enters, create a number of 2/1 red Klingon Warrior creature tokens with haste equal to the number of opponents you have.",
                "Creatures you control have melee.",
            ],
            |d, t| {
                let klingon = t.grown("klingon_warrior_2_1_red_haste");
                on(d, When::Enters, vec![], vec![run(N::OpponentCount, Do::Tokens { who: W::You, def: klingon })]);
                d.mana_ext.w4c_p2.grant(W4cP2Who::YOUR_CREATURES, melee());
            },
        ),
        // X: the exiled permanent's mana value, as it last existed.
        "Deliver from Chaos" => s(
            &["Exile target artifact or creature. Create X 1/1 colorless Borg artifact creature tokens, where X is that permanent's mana value."],
            |d, t| {
                let borg = t.grown("borg_1_1_artifact");
                let target = Filter { players: false, planeswalkers: false, artifacts: true, ..Filter::ANY };
                let tokens = run(N::Slot(0, Stat::ManaValue), Do::Tokens { who: W::You, def: borg });
                spell(d, vec![target], vec![Effect::Exile(0), tokens]);
            },
        ),
        "Co-Option Adjutant" => s(
            &["Artifact creatures you control have \"Whenever this creature deals combat damage to a player, draw a card.\""],
            |d, _| artifact_creatures_on_hit(d, draw(1)),
        ),
        "Supplementation Node" => s(
            &["Artifact creatures you control have \"Whenever this creature deals combat damage to a player, put a +1/+1 counter on it.\""],
            |d, _| artifact_creatures_on_hit(d, Effect::CountersSelf { n: 1 }),
        ),
        "Locutus of Borg" => s(
            &["Artifact creatures you control have \"Whenever this creature deals combat damage to a player, create a 1/1 colorless Borg artifact creature token.\""],
            |d, t| {
                let borg = Effect::CreateToken { who: Who::You, def: t.grown("borg_1_1_artifact"), n: 1 };
                artifact_creatures_on_hit(d, borg);
            },
        ),
        "Noxious Ghoul" => s(
            &["Whenever this creature or another Zombie enters, all non-Zombie creatures get -1/-1 until end of turn."],
            |d, _| {
                let others = What { creature: true, not_subtypes: &["Zombie"], ..What::ANY };
                let shrink = run(N::Fixed(1), Do::Pump { on: On::Each(W::Everyone, others), power: -1, toughness: -1 });
                let zombie = W3cWhich { other: true, creature: false, subtype: Some("Zombie"), ..W3cWhich::CREATURE };
                on(d, When::W3cC(W3cWhen::Enters(zombie)), vec![], vec![shrink]);
                on(d, When::Enters, vec![], vec![shrink]);
            },
        ),
        "Headless Rider" => s(
            &["Whenever this creature or another nontoken Zombie you control dies, create a 2/2 black Zombie creature token."],
            |d, t| {
                let token = Effect::CreateToken { who: Who::You, def: t.zombie, n: 1 };
                let zombie = W3cWhich { subtype: Some("Zombie"), ..W3cWhich::YOUR_OTHER_NONTOKEN_CREATURE };
                on(d, When::W3cC(W3cWhen::Dies(zombie)), vec![], vec![token]);
                on(d, When::Dies, vec![], vec![token]);
            },
        ),
        "McCoy, Not a Bricklayer" => s(
            &[
                "Whenever McCoy or another Doctor you control enters, put a +1/+1 counter on each creature you control.",
                "Creatures you control with counters on them have lifelink.",
            ],
            |d, _| {
                let grow = run(N::Fixed(1), Do::Counters(On::Each(W::You, What { creature: true, ..What::ANY })));
                let doctor = W3cWhich { other: true, creature: false, yours: Some(true), subtype: Some("Doctor"), ..W3cWhich::CREATURE };
                on(d, When::W3cC(W3cWhen::Enters(doctor)), vec![], vec![grow]);
                on(d, When::Enters, vec![], vec![grow]);
                static_on(d, Scope::W4cP910YourCreaturesWithAnyCounter, false, Keywords::LIFELINK);
            },
        ),
        // Any Goblin permanent put into a graveyard from the battlefield (lane C's "dies" with no
        // creature requirement).
        "Boggart Shenanigans" => s(
            &["Whenever another Goblin you control is put into a graveyard from the battlefield, you may have this enchantment deal 1 damage to target player or planeswalker."],
            |d, _| {
                let goblin = W3cWhich { other: true, creature: false, yours: Some(true), subtype: Some("Goblin"), ..W3cWhich::CREATURE };
                let face = Filter { creatures: false, ..Filter::ANY };
                may(d, When::W3cC(W3cWhen::Dies(goblin)), vec![face], vec![damage(1, Recipient::Target(0))]);
            },
        ),
        // The reflexive return as The Balrog of Moria's (trigger 2 is the When::Never one).
        "Undead Butler" => s(
            &[
                "When this creature enters, mill three cards.",
                "When this creature dies, you may exile it. When you do, return target creature card from your graveyard to your hand.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 3 }]);
                may(d, When::Dies, vec![], vec![Effect::ExileSourceFromGraveyardOrStop, Effect::Reflexive(2)]);
                on(d, When::Never, vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]);
            },
        ),
        // As Goatnap's control change; storm as Mind's Desire's.
        "Spreading Insurrection" => s(
            &[
                "Gain control of target creature you don't control until end of turn. Untap that creature. It gains haste until end of turn.",
                "Storm",
            ],
            |d, _| {
                let effects = vec![
                    Effect::GainControlUntilEot(0),
                    Effect::UntapTarget(0),
                    Effect::Grant { slot: 0, keywords: Keywords::HASTE },
                ];
                spell(d, vec![Filter::CREATURE.controlled_by(Controller::Opponent)], effects);
                on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpell { storm: true }]);
            },
        ),
        _ => None,
    }
}

pub const W5_PA_SCRIPTED: &[&str] = &[
    "Stitch Together",
    "Overseer of the Damned",
    "Devastation Tide",
    "Cloud's Limit Break",
    "Phantom Nantuko",
    "Drana, Kalastria Bloodchief",
    "Bloodspore Thrinax",
    "Kaseto, Orochi Archmage",
    "Novijen, Heart of Progress",
    "Loaming Shaman",
    "Victory's Herald",
    "Hamletback Goliath",
    "Sublime Exhalation",
    "Clan Defiance",
    "Realm Seekers",
    "Consuming Vapors",
    "Heliod's Intervention",
    "Day of Destiny",
    "Vengeful Dead",
    "Mindless Automaton",
    "Thunderwolf Cavalry",
    "World Shaper",
    "Weatherlight",
    "Scepter of Celebration",
    "Burakos, Party Leader",
    "Wingspan Mentor",
    "Sins of the Father",
    "Glory to the Empire!",
    "Deliver from Chaos",
    "Co-Option Adjutant",
    "Supplementation Node",
    "Locutus of Borg",
    "Noxious Ghoul",
    "Headless Rider",
    "McCoy, Not a Bricklayer",
    "Boggart Shenanigans",
    "Undead Butler",
    "Spreading Insurrection",
];
