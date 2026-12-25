//! Cards push 5, lane AE: the next most-used Commander cards (pool round 6), card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_ae.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::W3cIf;
use bolt_core::game::w3c_a::W3cAMana;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::{
    GrowPcEffect, LpFEffect, LpPdEffect, SubsystemEffect, W3cBCond, W3cBEffect, W3cFEffect, W3cHCount,
    W3cHEffect, W3cHKinds, W4cP910What, W4cP910When,
};

/// "[on] get +X*power/+X*toughness until end of turn", X counted on resolution (w3_c_a's).
fn pump(n: N, on: On, power: i32, toughness: i32) -> Effect {
    W3cAEffect::Run(n, Do::Pump { on, power, toughness }).effect()
}

const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Shadow from its oracle keywords; "attacks each combat" as Ulamog's Crusher's.
        "Dauthi Slayer" => s(&["This creature attacks each combat if able."], |d, _| d.must_attack = true),
        // The modes as Sylvan Scavenging's; the card is exactly mana value 1.
        "Abiding Grace" => s(
            &[
                "At the beginning of your end step, choose one —",
                "• You gain 1 life.",
                "• Return target creature card with mana value 1 from your graveyard to the battlefield.",
            ],
            |d, _| {
                let one = Filter { min_mana_value: Some(1), max_mana_value: Some(1), ..graveyard_cards(true, Controller::You) };
                on_modal(
                    d,
                    When::EndStep { your_turn_only: true },
                    None,
                    vec![
                        Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]),
                        Ability::new(vec![one], vec![Effect::Reanimate(0)]),
                    ],
                )
            },
        ),
        "Branchblight Stalker" => s(&["Toxic 2"], |d, _| d.toxic = 2),
        // Fear from its oracle keywords; the casts as Managorger Hydra's, the sacrifice as Daemogoth Titan's.
        "Desecration Elemental" => s(&["Whenever a player casts a spell, sacrifice a creature."], |d, _| {
            for when in [When::YouCast, When::OpponentCasts] {
                on(d, when, vec![], vec![Effect::SacrificeCreatures { who: Who::You, n: 1 }]);
            }
        }),
        // As Ashroot Animist's, any player's attacking creature. Cap (Ashroot's recipe): X is Syr Faren's power as the
        // trigger resolves; if Syr Faren has left the battlefield by then, it isn't its last known power.
        "Syr Faren, the Hengehammer" => s(
            &["Whenever Syr Faren attacks, another target attacking creature gets +X/+X until end of turn, where X is Syr Faren's power."],
            |d, _| {
                let other = Filter { other: true, attacking: true, ..CREATURE };
                on(d, When::Attacks, vec![other], vec![Effect::PumpBySourcePower(0)]);
            },
        ),
        "Jhessian Thief" => s(
            &["Prowess", "Whenever this creature deals combat damage to a player, draw a card."],
            |d, _| {
                on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1)]);
            },
        ),
        // Deathtouch from its oracle keywords; the reduction as Karador's.
        "Writhing Necromass" => s(&["This spell costs {1} less to cast for each creature card in your graveyard."], |d, _| {
            d.reduction = Some(Reduction::PerCreatureCardInYourGraveyard);
        }),
        "Orcish Cannonade" => s(
            &["Orcish Cannonade deals 2 damage to any target and 3 damage to you.", "Draw a card."],
            |d, _| spell(d, vec![Filter::ANY], vec![damage(2, Recipient::Target(0)), damage(3, Recipient::You), draw(1)]),
        ),
        // One counter event for the printed "two counters".
        "Stealth Mission" => s(
            &["Put two +1/+1 counters on target creature you control. That creature can't be blocked this turn."],
            |d, _| {
                let effects = vec![Effect::Counters { slot: 0, n: 2 }, Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }];
                spell(d, vec![YOUR_CREATURE], effects);
            },
        ),
        // The life gained counted after the gain, as Blossoming Bogbeast's.
        "Fortifying Draught" => s(
            &["You gain 2 life. Target creature gets +X/+X until end of turn, where X is the amount of life you gained this turn."],
            |d, _| {
                let effects = vec![Effect::GainLife { who: Who::You, n: 2 }, pump(N::LifeGained(W::You), On::Slot(0), 1, 1)];
                spell(d, vec![CREATURE], effects);
            },
        ),
        // Bushido as its reminder text: blocks or becomes blocked, +2/+2 until end of turn.
        "Jade Avenger" => s(&["Bushido 2"], |d, _| {
            for when in [When::Blocks, When::BecomesBlocked] {
                on(d, when, vec![], vec![Effect::PumpSelf { power: 2, toughness: 2 }]);
            }
        }),
        // Exploit as w3_c_f's (bolt-core's W3cF exploit pieces).
        "Qarsi Sadist" => s(
            &["Exploit", "When this creature exploits a creature, target opponent loses 2 life and you gain 2 life."],
            |d, _| {
                on(d, When::W3cFExploitEnters, vec![], vec![Effect::LaneW3cF(W3cFEffect::Exploit)]);
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                let drain = vec![Effect::LoseLife { who: Who::TargetPlayer(0), n: 2 }, Effect::GainLife { who: Who::You, n: 2 }];
                on(d, When::W3cFExploits, vec![opp], drain);
            },
        ),
        "Cobbled Wings" => s(&["Equipped creature has flying.", "Equip {1}"], |d, _| {
            attached(d, false, 0, 0, Keywords::FLYING);
            equip(d, "{1}");
        }),
        // The return as Aspect of Mongoose's.
        "Sluggishness" => s(
            &[
                "Enchant creature",
                "Enchanted creature can't block.",
                "When this Aura is put into a graveyard from the battlefield, return it to its owner's hand.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 0, 0, Keywords::CANT_BLOCK);
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![Effect::ReturnSelfToHand]);
            },
        ),
        "Torch Fiend" => s(&["{R}, Sacrifice this creature: Destroy target artifact."], |d, _| {
            let n = activated(d, "{R}", false, vec![ARTIFACT], vec![Effect::Destroy(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        // The leyline as Leyline of the Guildpact's.
        "Leyline of Vitality" => s(
            &[
                "If this card is in your opening hand, you may begin the game with it on the battlefield.",
                "Creatures you control get +0/+1.",
                "Whenever a creature you control enters, you may gain 1 life.",
            ],
            |d, _| {
                d.leyline = true;
                static_on(d, Scope::YourCreatures, false, Keywords::NONE);
                d.statics.last_mut().expect("just added").toughness = 1;
                may(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
            },
        ),
        // Flying from its oracle keywords. Bathe in Gold is an Adventure, not an Omen (d.adventure = true), built with
        // the omen helper as Glóin's Adventure is; "Omen:" is only the label lib.rs claims a second half's lines with.
        "Young Red Dragon // Bathe in Gold" => s(&["This creature can't block.", "Omen: Create a Treasure token."], |d, t| {
            d.cant_block = true;
            omen(d, Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]));
            d.adventure = true;
        }),
        // As Halimar Depths's look.
        "Spire Owl" => s(
            &["When this creature enters, look at the top four cards of your library, then put them back in any order."],
            |d, _| on(d, When::Enters, vec![], vec![Effect::LookTopReorder(4)]),
        ),
        "Searing Spear" => s(&["Searing Spear deals 3 damage to any target."], |d, _| {
            spell(d, vec![Filter::ANY], vec![damage(3, Recipient::Target(0))]);
        }),
        // The return as Minion's Return's (the dead card in the trigger's `extra`), to its owner's hand.
        "Demonic Vigor" => s(
            &["Enchant creature", "Enchanted creature gets +1/+1.", "When enchanted creature dies, return that card to its owner's hand."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 1, 1, Keywords::NONE);
                d.lp_pa.ghostform_trigger = Some(d.triggers.len());
                d.lp_pa.ghostform_dies_only = true;
                on(d, When::Never, vec![], vec![Effect::LaneLpF(LpFEffect::ReturnExtraToOwnersHand)]);
            },
        ),
        // Defender from its oracle keywords; the search as Armillary Sphere's (the reveal isn't modelled).
        "Wild-Field Scarecrow" => s(
            &["{2}, Sacrifice this creature: Search your library for up to two basic land cards, reveal them, put them into your hand, then shuffle."],
            |d, _| {
                let two = Effect::Search { what: SearchFor::BasicLand, to: SearchTo::Hand, n: 2, kicked_n: None };
                let n = activated(d, "{2}", false, vec![], vec![two]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // The counter cost as Runaway Steam-Kin's.
        "Workhorse" => s(
            &["This creature enters with four +1/+1 counters on it.", "Remove a +1/+1 counter from this creature: Add {C}."],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                d.enters_counters = Some((4, Condition::Always));
                let n = activated(d, "", false, vec![], vec![Effect::AddColorless(1)]);
                d.activated[n].w3c_h.remove = Some((W3cHKinds::PLUS, 1));
            },
        ),
        "Form a Posse" => s(
            &["Create X 1/1 red Mercenary creature tokens with \"{T}: Target creature you control gets +1/+0 until end of turn. Activate only as a sorcery.\""],
            |d, t| {
                let def = t.grown("mercenary_1_1_red_pump");
                spell(d, vec![], vec![W3cAEffect::Run(N::X, Do::Tokens { who: W::You, def }).effect()]);
            },
        ),
        // Fear from its oracle keywords; affinity as Spire Golem's.
        "Dross Golem" => s(&["Affinity for Swamps"], |d, _| d.reduction = Some(Reduction::PerYouControl("Swamp"))),
        // The tap cost as Baylen's (the player names each Elf); morph as Imperial Hellkite's. Cap (Heritage Druid's):
        // it isn't an auto-pay mana source, so the player activates it before casting rather than while paying.
        "Birchlore Rangers" => s(&["Tap two untapped Elves you control: Add one mana of any color.", "Morph {G}"], |d, _| {
            let elf = Filter { creatures: false, any_permanent: true, subtype: Some("Elf"), ..YOUR_CREATURE };
            let n = activated(d, "", false, vec![], vec![Effect::AddManaAnyColor]);
            d.activated[n].tap_named_permanent = Some(elf);
            d.activated[n].tap_named_count = 2;
            d.activated[n].tap_named_includes_source = true; // it's an Elf too (as Heritage Druid's)
            d.morph = ManaCost::parse("{G}");
        }),
        // Overload as Vandalblast's: an optional {2} on top of {R}, "target" becoming "each".
        "Dynacharge" => s(&["Target creature you control gets +2/+0 until end of turn.", "Overload {2}{R}"], |d, _| {
            spell(d, vec![YOUR_CREATURE], vec![Effect::Pump { slot: 0, power: 2, toughness: 0 }]);
            d.kicker = ManaCost::parse("{2}");
            d.kicked_spell = Some(Ability::new(vec![], vec![Effect::PumpAll { who: Who::You, power: 2, toughness: 0 }]));
        }),
        // As Scour for Scrap's second mode.
        "Ritual of Restoration" => s(&["Return target artifact card from your graveyard to your hand."], |d, _| {
            let card = Filter { artifact_cards: true, ..graveyard_cards(false, Controller::You) };
            spell(d, vec![card], vec![Effect::Bounce(0)]);
        }),
        // As Regrowth's, green cards only.
        "Revive" => s(&["Return target green card from your graveyard to your hand."], |d, _| {
            let card = Filter { color: Some(4), ..graveyard_cards(false, Controller::You) };
            spell(d, vec![card], vec![Effect::Bounce(0)]);
        }),
        "Dire Fleet Hoarder" => s(&["When this creature dies, create a Treasure token."], |d, t| {
            on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
        }),
        // As Auron's Inspiration's.
        "Trumpet Blast" => s(&["Attacking creatures get +2/+0 until end of turn."], |d, _| {
            spell(d, vec![], vec![Effect::LaneLpPd(LpPdEffect::PumpAllAttackers(2))]);
        }),
        // First strike from its oracle keywords; raid as Goblin Boarders'.
        "Rigging Runner" => s(&["Raid — This creature enters with a +1/+1 counter on it if you attacked this turn."], |d, _| {
            d.enters_counters = Some((1, Condition::Attacked));
        }),
        // As Stroke of Midnight's, exiling: the token goes to the exiled permanent's controller.
        "Reduce to Memory" => s(
            &["Exile target nonland permanent. Its controller creates a 3/2 red and white Spirit creature token."],
            |d, t| {
                let f = Filter { controller: Controller::Any, ..OPP_NONLAND };
                let spirit = Effect::CreateToken { who: Who::ControllerOf(0), def: t.grown("spirit_3_2_red_white"), n: 1 };
                spell(d, vec![f], vec![Effect::Exile(0), spirit]);
            },
        ),
        "Bellowing Crier" => s(&["When this creature enters, draw a card, then discard a card."], |d, _| {
            on(d, When::Enters, vec![], vec![draw(1), discard(1)]);
        }),
        // "You may tap or untap" as Elite Interceptor's: the player is asked as it resolves.
        "Puppet Strings" => s(&["{2}, {T}: You may tap or untap target creature."], |d, _| {
            d.gr_pc.round11 = true; // turns on the hook that answers the question
            activated(d, "{2}", true, vec![CREATURE], vec![Effect::GrowPc(GrowPcEffect::MayTapOrUntap(0))]);
        }),
        // Venture as w2_l6's.
        "You Find a Cursed Idol" => s(
            &[
                "Choose one —",
                "• Smash It — Destroy target artifact.",
                "• Lift the Curse — Destroy target enchantment.",
                "• Steal Its Eyes — Create a Treasure token and venture into the dungeon.",
            ],
            |d, t| {
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                modes(
                    d,
                    vec![
                        Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0)]),
                        Ability::new(vec![ENCHANTMENT], vec![Effect::Destroy(0)]),
                        Ability::new(vec![], vec![treasure, Effect::Subsystem(SubsystemEffect::Venture)]),
                    ],
                );
            },
        ),
        // Madness as Anje's Ravager's.
        "Senseless Rage" => s(&["Enchant creature", "Enchanted creature gets +2/+2.", "Madness {1}{R}"], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            attached(d, false, 2, 2, Keywords::NONE);
            d.mana_ext.madness = ManaCost::parse("{1}{R}");
            on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
        }),
        // As Floriferous Vinewall's look (the reveal isn't modelled).
        "Living Phone" => s(
            &["When this creature dies, look at the top five cards of your library. You may reveal a creature card with power 2 or less from among them and put it into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                let look = Effect::LookAtTop { n: 5, pick: Pick::CreaturePowerAtMost(2), chosen_to: LookTo::Hand, rest_to: LookRest::BottomRandom };
                on(d, When::Dies, vec![], vec![look]);
            },
        ),
        // Descend 4 checked as it resolves (Bygone Marvels' count of permanent cards).
        "Join the Dead" => s(
            &[
                "Target creature gets -5/-5 until end of turn.",
                "Descend 4 — That creature gets -10/-10 until end of turn instead if there are four or more permanent cards in your graveyard.",
            ],
            |d, _| {
                let four = W3cBCond::Holds(Condition::W3cC(W3cIf::PermanentCardsInYourGraveyard(4)));
                let ten: &'static [Effect] = vec![Effect::Pump { slot: 0, power: -10, toughness: -10 }].leak();
                let five: &'static [Effect] = vec![Effect::Pump { slot: 0, power: -5, toughness: -5 }].leak();
                let either = W3cBEffect::If { cond: Box::leak(Box::new(four)), then: ten, otherwise: five };
                spell(d, vec![CREATURE], vec![Effect::LaneW3cB(either)]);
            },
        ),
        // The party counted as it resolves (w3_c_a's count).
        "Ardent Electromancer" => s(&["When this creature enters, add {R} for each creature in your party."], |d, _| {
            on(d, When::Enters, vec![], vec![W3cAEffect::Mana(N::Party, W3cAMana::Color(3)).effect()]);
        }),
        // A characteristic-defining count of every creature (w3_c_a's scale).
        "Beast of Burden" => s(
            &["Beast of Burden's power and toughness are each equal to the number of creatures on the battlefield."],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness, st.scale) = (1, 1, Some(N::Permanents(W::Everyone, What::CREATURE).scale()));
            },
        ),
        // Flying from its oracle keywords; the draw as The Immortal Sun's, the discard as Anje's Ravager's.
        "Avaricious Dragon" => s(
            &["At the beginning of your draw step, draw an additional card.", "At the beginning of your end step, discard your hand."],
            |d, _| {
                conditional(d, When::EachDrawStep, Condition::YourTurn, vec![], vec![draw(1)]);
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![Effect::YouDiscardHand]);
            },
        ),
        // As Ayli's first ability, with {T} and a draw.
        "Bushmeat Poacher" => s(
            &["{1}, {T}, Sacrifice another creature: You gain life equal to the sacrificed creature's toughness. Draw a card."],
            |d, _| {
                let n = activated(d, "{1}", true, vec![], vec![Effect::GainLifeAmount, draw(1)]);
                d.activated[n].sacrifice_other_creature = true;
                d.activated[n].amount_from_victim_toughness = true;
            },
        ),
        // As Overpowering Attack's.
        "Brotherhood Ambushers" => s(&["Freerunning {3}{B}"], |d, _| d.mana_ext.freerunning = ManaCost::parse("{3}{B}")),
        // Lifelink from its oracle keywords; modular as Arcbound Ravager's.
        "Arcbound Mouser" => s(&["Modular 1"], |d, _| {
            d.lp_pb.w3c_h.on = true;
            d.enters_counters = Some((1, Condition::Always));
            const SHARE: Effect = Effect::Counters { slot: 0, n: 1 };
            let machine = Filter { artifact_cards: true, ..CREATURE };
            let all = Effect::LaneW3cH(W3cHEffect::With { count: W3cHCount::OnSource(W3cHKinds::PLUS), e: &SHARE });
            may(d, When::Dies, vec![machine], vec![all]);
        }),
        // The mill as Codex Shredder's; the Advisors as Baylen's tokens (the player names each, this one
        // included). The last line is deck construction only.
        "Persistent Petitioners" => s(
            &[
                "{1}, {T}: Target player mills a card.",
                "Tap four untapped Advisors you control: Target player mills twelve cards.",
                "A deck can have any number of cards named Persistent Petitioners.",
            ],
            |d, _| {
                activated(d, "{1}", true, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 1 }]);
                let advisor = Filter { creatures: false, any_permanent: true, subtype: Some("Advisor"), ..YOUR_CREATURE };
                let n = activated(d, "", false, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 12 }]);
                d.activated[n].tap_named_permanent = Some(advisor);
                d.activated[n].tap_named_count = 4;
                d.activated[n].tap_named_includes_source = true;
            },
        ),
        // Flying from its oracle keywords; "that player controls" as Scion of Calamity's.
        "Caustic Wasps" => s(
            &["Whenever this creature deals combat damage to a player, you may destroy target artifact that player controls."],
            |d, _| {
                let f = Filter { controller: Controller::Opponent, mp_that_player: true, ..ARTIFACT };
                may(d, When::DealsCombatDamageToPlayer, vec![f], vec![Effect::Destroy(0)]);
            },
        ),
        // The investigate as Magnifying Glass's.
        "Hall" => s(&["This land enters tapped.", "{T}: Add {R} or {W}.", "{4}, {T}: Investigate."], |d, t| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Red, Color::White]));
            activated(d, "{4}", true, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
        }),
        // The untap as Voyaging Satyr's.
        "Stone-Seeder Hierophant" => s(
            &["Landfall — Whenever a land you control enters, untap this creature.", "{T}: Untap target land."],
            |d, _| {
                on(d, When::LandYouControlEnters, vec![], vec![Effect::UntapSelf]);
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
                activated(d, "", true, vec![land], vec![Effect::UntapTarget(0)]);
            },
        ),
        // As Hungry Ghoul's and Tributary Instructor's.
        "Skyclave Shadowcat" => s(
            &[
                "{1}{B}, Sacrifice another creature: Put a +1/+1 counter on this creature.",
                "Whenever a creature you control with a +1/+1 counter on it dies, draw a card.",
            ],
            |d, _| {
                let n = activated(d, "{1}{B}", false, vec![], vec![Effect::CountersSelf { n: 1 }]);
                d.activated[n].sacrifice_other_creature = true;
                d.lp_pa.counter_creature_dies_trigger = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![draw(1)]);
            },
        ),
        // As Selfless Samurai's.
        "Eiganjo Exemplar" => s(
            &["Whenever a Samurai or Warrior you control attacks alone, it gets +1/+1 until end of turn."],
            |d, _| {
                let alone = When::W4cP910(W4cP910When::AttacksAlone { what: W4cP910What::CreatureOf(&["Samurai", "Warrior"]), or_this: false });
                let it = Filter { triggering: true, ..CREATURE };
                on(d, alone, vec![it], vec![Effect::Pump { slot: 0, power: 1, toughness: 1 }]);
            },
        ),
        // The untap as Rally of Wings'; the Samurai counted as it resolves.
        "Call to Glory" => s(
            &["Untap all creatures you control. Samurai creatures you control get +1/+1 until end of turn."],
            |d, _| {
                let samurai = On::Each(W::You, What { creature: true, ..What::sub(&["Samurai"]) });
                spell(d, vec![], vec![Effect::UntapCreaturesYouControl, pump(N::Fixed(1), samurai, 1, 1)]);
            },
        ),
        // As Pestilence Demon's.
        "Thrashing Wumpus" => s(&["{B}: This creature deals 1 damage to each creature and each player."], |d, _| {
            let each = vec![damage(1, Recipient::EachCreature { without_flying: false }), damage(1, Recipient::EachPlayer)];
            activated(d, "{B}", false, vec![], each);
        }),
        "Elvish Lyrist" => s(&["{G}, {T}, Sacrifice this creature: Destroy target enchantment."], |d, _| {
            let n = activated(d, "{G}", true, vec![ENCHANTMENT], vec![Effect::Destroy(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        // Defender from its oracle keywords; as Geralf's Mindcrusher's and Chrome Companion's.
        "Reito Sentinel" => s(
            &[
                "When this creature enters, target player mills three cards.",
                "{3}: Put target card from a graveyard on the bottom of its owner's library.",
            ],
            |d, _| {
                on(d, When::Enters, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 3 }]);
                activated(d, "{3}", false, vec![graveyard_cards(false, Controller::Any)], vec![Effect::ToLibrary(0, false)]);
            },
        ),
        // Flying from its oracle keywords; as Banshee of the Dread Choir's; unearth as First-Sphere Gargantua's.
        "Sedraxis Specter" => s(
            &["Whenever this creature deals combat damage to a player, that player discards a card.", "Unearth {1}{B}"],
            |d, _| {
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::Discard { who: Who::EachOpponent, n: 1 }]);
                d.mp_pb.that_player = true; // more than two players: the player it hit
                let n = activated(d, "{1}{B}", false, vec![], vec![Effect::Unearth]);
                d.activated[n].from_graveyard = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Immolating Souleater" => s(&["{R/P}: This creature gets +1/+0 until end of turn."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
            d.activated[n].phyrexian = [0, 0, 0, 1, 0]; // {R/P}, as Solphim's
        }),
        "Winter Soldier, Bucky Barnes" => s(&["Winter Soldier enters tapped."], |d, _| d.enters_tapped = true),
        // As D'Vana Tendi's.
        "Unbender Tine" => s(&["{T}: Untap another target permanent."], |d, _| {
            let another = Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, other: true, ..Filter::ANY };
            activated(d, "", true, vec![another], vec![Effect::UntapTarget(0)]);
        }),
        // As Pemmin's Aura's pump and Flickering Ward's return.
        "Crown of Flames" => s(
            &["Enchant creature", "{R}: Enchanted creature gets +1/+0 until end of turn.", "{R}: Return this Aura to its owner's hand."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                activated(d, "{R}", false, vec![], vec![Effect::PumpAttached { power: 1, toughness: 0 }]);
                activated(d, "{R}", false, vec![], vec![Effect::BounceSelf]);
            },
        ),
        // As Access Tunnel's.
        "Goblin Tunneler" => s(&["{T}: Target creature with power 2 or less can't be blocked this turn."], |d, _| {
            let small = Filter { creature_max_power: Some(2), ..CREATURE };
            activated(d, "", true, vec![small], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
        }),
        // As Vigorbloom Charm's mode ("you don't control" is an opponent's).
        "Hunt the Weak" => s(
            &["Put a +1/+1 counter on target creature you control. Then that creature fights target creature you don't control."],
            |d, _| {
                spell(d, vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, Effect::FightBetween { a: 0, b: 1 }]);
            },
        ),
        // As Hidden Strings' taps (the same text): two identical PERMANENT slots, which the engine keeps
        // distinct as one target word ("another target permanent").
        "Toils of Night and Day" => s(
            &["You may tap or untap target permanent, then you may tap or untap another target permanent."],
            |d, _| {
                let effects = vec![Effect::GrowPc(GrowPcEffect::MayTapOrUntap(0)), Effect::GrowPc(GrowPcEffect::MayTapOrUntap(1))];
                spell(d, vec![PERMANENT, PERMANENT], effects);
                d.gr_pc.round11 = true; // turns on the game/gr_pc11.rs hooks (as Hidden Strings)
            },
        ),
        // The flurry as Brimstone's own text; plot as w3_c_a's.
        "Brimstone Roundup" => s(
            &[
                "Whenever you cast your second spell each turn, create a 1/1 red Mercenary creature token with \"{T}: Target creature you control gets +1/+0 until end of turn. Activate only as a sorcery.\"",
                "Plot {2}{R}",
            ],
            |d, t| {
                let def = t.grown("mercenary_1_1_red_pump");
                flurry(d, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 1 }]);
                let n = activated(d, "{2}{R}", false, vec![], vec![]);
                d.activated[n].plot = true;
                d.activated[n].sorcery = true;
            },
        ),
        // Kicker {1}{U}; flying from its oracle keywords; "if it wasn't kicked" checked as it resolves.
        "Sphinx of Lost Truths" => s(
            &["Kicker {1}{U}", "When this creature enters, draw three cards. Then if it wasn't kicked, discard three cards."],
            |d, _| {
                d.kicker = ManaCost::parse("{1}{U}");
                let unkicked = W3cBCond::Not(Box::leak(Box::new(W3cBCond::Holds(Condition::Kicked))));
                let then: &'static [Effect] = vec![discard(3)].leak();
                let rest = W3cBEffect::If { cond: Box::leak(Box::new(unkicked)), then, otherwise: &[] };
                on(d, When::Enters, vec![], vec![draw(3), Effect::LaneW3cB(rest)]);
            },
        ),
        // Myriad as Banshee of the Dread Choir's; the pump counted on resolution.
        "Genasi Enforcers" => s(
            &["Myriad", "{1}{R}: Creatures you control named Genasi Enforcers get +1/+0 until end of turn."],
            |d, _| {
                d.mana_ext.myriad = 1;
                let named = On::Each(W::You, What { creature: true, named: Some("Genasi Enforcers"), ..What::ANY });
                activated(d, "{1}{R}", false, vec![], vec![pump(N::Fixed(1), named, 1, 0)]);
            },
        ),
        // The lifelink counter as the Renew cards'. Cap (the Renew recipe): the +1/+1 counter and the lifelink counter
        // go on as two counter events, not one (only "one or more counters" triggers can tell).
        // Delve as Treasure Cruise's: the player picks the graveyard cards exiled.
        "Become Immense" => s(&["Delve", "Target creature gets +6/+6 until end of turn."], |d, _| {
            d.mana_ext.delve = true;
            spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: 6, toughness: 6 }]);
        }),
        "Unexpected Fangs" => s(&["Put a +1/+1 counter and a lifelink counter on target creature."], |d, _| {
            let effects = vec![Effect::Counters { slot: 0, n: 1 }, Effect::KeywordCounter { slot: 0, keywords: Keywords::LIFELINK }];
            spell(d, vec![CREATURE], effects);
        }),
        // Flying from its oracle keywords; the intervening "if" as the Horse maker's (pg_b).
        "Courier Bat" => s(
            &["When this creature enters, if you gained life this turn, return up to one target creature card from your graveyard to your hand."],
            |d, _| {
                let mut a = up_to(vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]);
                a.condition = Some(Condition::YouGainedLifeThisTurn);
                d.triggers.push(Trigger { when: When::Enters, ability: a });
            },
        ),
        "Liberated Dwarf" => s(
            &["{R}, Sacrifice this creature: Target green creature gets +1/+0 and gains first strike until end of turn."],
            |d, _| {
                let green = Filter { color: Some(4), ..CREATURE };
                let effects = vec![Effect::Pump { slot: 0, power: 1, toughness: 0 }, Effect::Grant { slot: 0, keywords: Keywords::FIRST_STRIKE }];
                let n = activated(d, "{R}", false, vec![green], effects);
                d.activated[n].sacrifice_self = true;
            },
        ),
        _ => None,
    }
}

pub const W5_AE_SCRIPTED: &[&str] = &[
    "Dauthi Slayer",
    "Abiding Grace",
    "Branchblight Stalker",
    "Desecration Elemental",
    "Syr Faren, the Hengehammer",
    "Jhessian Thief",
    "Writhing Necromass",
    "Orcish Cannonade",
    "Stealth Mission",
    "Fortifying Draught",
    "Jade Avenger",
    "Qarsi Sadist",
    "Cobbled Wings",
    "Sluggishness",
    "Torch Fiend",
    "Leyline of Vitality",
    "Young Red Dragon // Bathe in Gold",
    "Spire Owl",
    "Searing Spear",
    "Demonic Vigor",
    "Wild-Field Scarecrow",
    "Workhorse",
    "Form a Posse",
    "Dross Golem",
    "Birchlore Rangers",
    "Dynacharge",
    "Ritual of Restoration",
    "Revive",
    "Dire Fleet Hoarder",
    "Trumpet Blast",
    "Rigging Runner",
    "Reduce to Memory",
    "Bellowing Crier",
    "Puppet Strings",
    "You Find a Cursed Idol",
    "Senseless Rage",
    "Living Phone",
    "Join the Dead",
    "Ardent Electromancer",
    "Beast of Burden",
    "Avaricious Dragon",
    "Bushmeat Poacher",
    "Brotherhood Ambushers",
    "Arcbound Mouser",
    "Persistent Petitioners",
    "Caustic Wasps",
    "Hall",
    "Stone-Seeder Hierophant",
    "Skyclave Shadowcat",
    "Eiganjo Exemplar",
    "Call to Glory",
    "Thrashing Wumpus",
    "Elvish Lyrist",
    "Reito Sentinel",
    "Sedraxis Specter",
    "Immolating Souleater",
    "Winter Soldier, Bucky Barnes",
    "Unbender Tine",
    "Crown of Flames",
    "Goblin Tunneler",
    "Hunt the Weak",
    "Toils of Night and Day",
    "Brimstone Roundup",
    "Sphinx of Lost Truths",
    "Genasi Enforcers",
    "Become Immense",
    "Unexpected Fangs",
    "Courier Bat",
    "Liberated Dwarf",
];
