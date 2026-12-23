//! Cards push 4 core, lane p1: triggers on a permanent dying or leaving that remember it as it was,
//! and "put into a graveyard this way" (engine: bolt-core/src/game/w4c_p1.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_p1.rs.

use super::*;
use bolt_core::W4cP1Was::*;
use bolt_core::{
    LpPaEffect, LpPdSlot, LpVEffect, MpPcRole, W4cP1Amount, W4cP1Effect, W4cP1Event, W4cP1Group, W4cP1Return,
    W4cP1Was, W4cP1When, W4cP1Who, W4cP1Whose,
};
use W4cP1Who::{Another, Any, Attached, This, ThisOrAnother};
use W4cP1Whose::{Anyone, Opponent, You};

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

const fn dies(who: W4cP1Who, whose: W4cP1Whose, was: &'static [W4cP1Was]) -> W4cP1When {
    W4cP1When::new(W4cP1Event::Dies, who, whose, was)
}

const fn leaves(who: W4cP1Who, whose: W4cP1Whose, was: &'static [W4cP1Was]) -> W4cP1When {
    W4cP1When::new(W4cP1Event::Leaves, who, whose, was)
}

fn when(d: &mut CardDef, w: W4cP1When, targets: Vec<Filter>, effects: Vec<Effect>) {
    on(d, When::LaneW4cP1(w), targets, effects);
}

const fn p1(e: W4cP1Effect) -> Effect {
    Effect::LaneW4cP1(e)
}

fn aura(d: &mut CardDef, what: Filter) {
    d.aura = true;
    d.spell = Some(Ability::new(vec![what], vec![]));
}

fn token(def: usize) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n: 1,
    }
}

fn lose(who: Who, n: i32) -> Effect {
    Effect::LoseLife { who, n }
}

/// The card that died, for a trigger that returns it.
const THAT_CARD: Filter = Filter {
    triggering: true,
    ..graveyard_cards(false, Controller::Any)
};

/// "return a creature card put into a graveyard this way to the battlefield under your control"
const RETURN_ONE: Effect = p1(W4cP1Effect::ReturnOneThisWay {
    your_graveyard: false,
    how: W4cP1Return::YOURS,
});

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Starfield Mystic" => s(
            &[
                "Enchantment spells you cast cost {1} less to cast.",
                "Whenever an enchantment you control is put into a graveyard from the battlefield, put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                d.mana_ext.enchantment_spell_discount = 1;
                when(d, dies(Any, You, &[Enchantment]), vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        // "If it was attacking ... Otherwise ...": two triggers, exactly one of which triggers.
        "Garna, Bloodfist of Keld" => s(
            &["Whenever another creature you control dies, draw a card if it was attacking. Otherwise, Garna deals 1 damage to each opponent."],
            |d, _| {
                when(d, dies(Another, You, &[Creature, Attacking]), vec![], vec![draw(1)]);
                let ping = damage(1, Recipient::EachOpponent);
                when(d, dies(Another, You, &[Creature, NotAttacking]), vec![], vec![ping]);
            },
        ),
        // The replacement as Hardened Scales'.
        "Conclave Mentor" => s(
            &[
                "If one or more +1/+1 counters would be put on a creature you control, that many plus one +1/+1 counters are put on that creature instead.",
                "When this creature dies, you gain life equal to its power.",
            ],
            |d, _| {
                d.counters_plus_one = true;
                let w = dies(This, Anyone, &[]).amount(W4cP1Amount::Power);
                when(d, w, vec![], vec![Effect::GainLifeAmount]);
            },
        ),
        // The gift as Peerless Recycling's.
        "Starfall Invocation" => s(
            &[
                "Gift a card",
                "Destroy all creatures. If the gift was promised, return a creature card put into your graveyard this way to the battlefield under your control.",
            ],
            |d, _| {
                d.mp_pc.role = MpPcRole::GiftOpponent;
                d.kicker = ManaCost::parse("{0}");
                let destroy = p1(W4cP1Effect::DestroyEach(W4cP1Group::Creatures));
                let back = p1(W4cP1Effect::ReturnOneThisWay { your_graveyard: true, how: W4cP1Return::YOURS });
                spell(d, vec![], vec![destroy]);
                d.kicked_spell = Some(Ability::new(vec![], vec![Effect::GiftCard, destroy, back]));
            },
        ),
        "Headless Rider" => s(
            &["Whenever this creature or another nontoken Zombie you control dies, create a 2/2 black Zombie creature token."],
            |d, t| when(d, dies(ThisOrAnother, You, &[Nontoken, Subtype("Zombie")]), vec![], vec![token(t.zombie)]),
        ),
        "Vengeful Dead" => s(&["Whenever this creature or another Zombie dies, each opponent loses 1 life."], |d, _| {
            when(d, dies(ThisOrAnother, Anyone, &[Subtype("Zombie")]), vec![], vec![lose(Who::EachOpponent, 1)]);
        }),
        "Wilhelt, the Rotcleaver" => s(
            &[
                "Whenever another Zombie you control dies, if it didn't have decayed, create a 2/2 black Zombie creature token with decayed.",
                "At the beginning of your end step, you may sacrifice a Zombie. If you do, draw a card.",
            ],
            |d, t| {
                let w = dies(Another, You, &[Subtype("Zombie"), NotDecayed]);
                when(d, w, vec![], vec![token(t.zombie_decayed)]);
                const DRAW: &[Effect] = &[Effect::Draw { who: Who::You, n: 1 }];
                let feed = p1(W4cP1Effect::MaySacrificeSubtype("Zombie", DRAW));
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![feed]);
            },
        ),
        "Overseer of the Damned" => s(
            &[
                "When this creature enters, you may destroy target creature.",
                "Whenever a nontoken creature an opponent controls dies, create a tapped 2/2 black Zombie creature token.",
            ],
            |d, t| {
                may(d, When::Enters, vec![CREATURE], vec![Effect::Destroy(0)]);
                let zombie = Effect::LaneLpPa(LpPaEffect::TokenTapped(t.zombie));
                when(d, dies(Any, Opponent, &[Creature, Nontoken]), vec![], vec![zombie]);
            },
        ),
        "Curator's Ward" => s(
            &[
                "Enchant permanent",
                "Enchanted permanent has hexproof.",
                "When enchanted permanent leaves the battlefield, if it was historic, draw two cards.",
            ],
            |d, _| {
                aura(d, PERMANENT);
                attached(d, false, 0, 0, Keywords::HEXPROOF);
                when(d, leaves(Attached, Anyone, &[Historic]), vec![], vec![draw(2)]);
            },
        ),
        "Zurgo Stormrender" => s(
            &[
                "Mobilize 1",
                "Whenever a creature token you control leaves the battlefield, draw a card if it was attacking. Otherwise, each opponent loses 1 life.",
            ],
            |d, t| {
                mobilize(d, t, Some(1));
                when(d, leaves(Any, You, &[Creature, Token, Attacking]), vec![], vec![draw(1)]);
                let drain = lose(Who::EachOpponent, 1);
                when(d, leaves(Any, You, &[Creature, Token, NotAttacking]), vec![], vec![drain]);
            },
        ),
        "Ordeal of Nylea" => s(
            &[
                "Enchant creature",
                "Whenever enchanted creature attacks, put a +1/+1 counter on it. Then if it has three or more +1/+1 counters on it, sacrifice this Aura.",
                "When you sacrifice this Aura, search your library for up to two basic land cards, put them onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                aura(d, CREATURE);
                let done = p1(W4cP1Effect::SacrificeSourceIfAttackerHasPlus(3));
                on(d, When::EnchantedAttacks, vec![], vec![p1(W4cP1Effect::CountersOnAttacker(1)), done]);
                let two = Effect::Search {
                    what: SearchFor::BasicLand,
                    to: SearchTo::Battlefield { tapped: true },
                    n: 2,
                    kicked_n: None,
                };
                when(d, W4cP1When::new(W4cP1Event::Sacrificed, This, You, &[]), vec![], vec![two]);
            },
        ),
        "Prowess of the Fair" => s(
            &["Whenever another nontoken Elf is put into your graveyard from the battlefield, you may create a 1/1 green Elf Warrior creature token."],
            |d, t| {
                let w = dies(Another, W4cP1Whose::YourGraveyard, &[Nontoken, Subtype("Elf")]);
                may(d, When::LaneW4cP1(w), vec![], vec![token(t.elf_warrior)]);
            },
        ),
        "Death's Presence" => s(
            &["Whenever a creature you control dies, put X +1/+1 counters on target creature you control, where X is the power of the creature that died."],
            |d, _| {
                let w = dies(Any, You, &[Creature]).amount(W4cP1Amount::Power);
                when(d, w, vec![YOUR_CREATURE], vec![Effect::CountersAmount(0)]);
            },
        ),
        // Affinity as Reduction::PerArtifactYouControl's other cards; crew as Aethersphere Harvester's.
        "Demonic Junker" => s(
            &[
                "Affinity for artifacts",
                "When this Vehicle enters, for each player, destroy up to one target creature that player controls. If a creature you controlled was destroyed this way, put two +1/+1 counters on this Vehicle.",
                "Crew 2",
            ],
            |d, _| {
                d.reduction = Some(Reduction::PerArtifactYouControl);
                const TWO: &[Effect] = &[Effect::CountersSelf { n: 2 }];
                let effects = vec![p1(W4cP1Effect::DestroyTargets), p1(W4cP1Effect::IfYourCreatureDestroyedThisWay(TWO))];
                let ability = up_to(per_player(CREATURE, LpPdSlot::EachUpTo), effects);
                d.triggers.push(Trigger { when: When::Enters, ability });
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
            },
        ),
        "Vincent Valentine // Galian Beast" => s(
            &[
                "Whenever a creature an opponent controls dies, put a number of +1/+1 counters on Vincent Valentine equal to that creature's power.",
                "Whenever Vincent Valentine attacks, you may transform it.",
                "Back: When Galian Beast dies, return it to the battlefield tapped .",
            ],
            |d, _| {
                let w = dies(Any, Opponent, &[Creature]).amount(W4cP1Amount::Power);
                when(d, w, vec![], vec![Effect::CountersSelfAmount]);
                may(d, When::Attacks, vec![], vec![Effect::TransformSelf]);
                let b = d.back.as_mut().expect("Galian Beast");
                let back = W4cP1Return { tapped: true, ..W4cP1Return::YOURS };
                when(b, dies(This, Anyone, &[]), vec![], vec![p1(W4cP1Effect::ReturnIt(back))]);
            },
        ),
        "Hateful Eidolon" => s(
            &["Whenever an enchanted creature dies, draw a card for each Aura you controlled that was attached to it."],
            |d, _| {
                let w = dies(Any, Anyone, &[Creature, Enchanted]).amount(W4cP1Amount::YourAurasOnIt);
                when(d, w, vec![], vec![Effect::DrawAmount]);
            },
        ),
        "Mask of Griselbrand" => s(
            &[
                "Equipped creature has flying and lifelink.",
                "Whenever equipped creature dies, you may pay X life, where X is its power. If you do, draw X cards.",
                "Equip {3}",
            ],
            |d, _| {
                attached(d, false, 0, 0, Keywords::FLYING.with(Keywords::LIFELINK));
                let w = dies(Attached, Anyone, &[Creature]).amount(W4cP1Amount::Power);
                when(d, w, vec![], vec![Effect::MayPayLifeAmount, Effect::DrawAmount]);
                equip(d, "{3}");
            },
        ),
        "Scrap Trawler" => s(
            &["Whenever this creature dies or another artifact you control is put into a graveyard from the battlefield, return to your hand target artifact card in your graveyard with lesser mana value."],
            |d, _| {
                let w = dies(ThisOrAnother, You, &[Artifact]).amount(W4cP1Amount::XBelowManaValue);
                let lesser = Filter {
                    artifact_cards: true,
                    mana_value_at_most_x: true,
                    ..graveyard_cards(false, Controller::You)
                };
                when(d, w, vec![lesser], vec![Effect::Bounce(0)]);
            },
        ),
        "Necromantic Selection" => s(
            &["Destroy all creatures, then return a creature card put into a graveyard this way to the battlefield under your control. It's a black Zombie in addition to its other colors and types. Exile Necromantic Selection."],
            |d, _| {
                let how = W4cP1Return { subtypes: &["Zombie"], black: true, ..W4cP1Return::YOURS };
                let destroy = p1(W4cP1Effect::DestroyEach(W4cP1Group::Creatures));
                let back = p1(W4cP1Effect::ReturnOneThisWay { your_graveyard: false, how });
                spell(d, vec![], vec![destroy, back, Effect::ExileSourceSpell]);
            },
        ),
        "Rampant Rejuvenator" => s(
            &[
                "This creature enters with two +1/+1 counters on it.",
                "When this creature dies, search your library for up to X basic land cards, where X is this creature's power, put them onto the battlefield, then shuffle.",
            ],
            |d, _| {
                d.enters_counters = Some((2, Condition::Always));
                let w = dies(This, Anyone, &[]).amount(W4cP1Amount::Power);
                let to = SearchTo::Battlefield { tapped: false };
                let lands = p1(W4cP1Effect::SearchUpToAmount { what: SearchFor::BasicLand, to });
                when(d, w, vec![], vec![lands]);
            },
        ),
        "Suki, Courageous Rescuer" => s(
            &[
                "Other creatures you control get +1/+0.",
                "Whenever another permanent you control leaves the battlefield during your turn, create a 1/1 white Ally creature token. This ability triggers only once each turn.",
            ],
            |d, t| {
                static_on(d, Scope::OtherYourCreatures, false, Keywords::NONE);
                d.statics.last_mut().expect("just added").power = 1;
                let w = leaves(Another, You, &[]).your_turn().once_each_turn();
                when(d, w, vec![], vec![token(t.grown("ally_1_1_white"))]);
            },
        ),
        // The Adventure as Embereth Shieldbreaker's.
        "Murderous Rider // Swift End" => s(
            &[
                "When this creature dies, put it on the bottom of its owner's library.",
                "Omen: Destroy target creature or planeswalker. You lose 2 life.",
            ],
            |d, _| {
                when(d, dies(This, Anyone, &[]), vec![], vec![p1(W4cP1Effect::SourceToLibraryBottom)]);
                omen(d, Ability::new(vec![CREATURE_OR_PLANESWALKER], vec![Effect::Destroy(0), lose(Who::You, 2)]));
                d.adventure = true;
            },
        ),
        "Arnyn, Deathbloom Botanist" => s(
            &["Whenever a creature you control with power or toughness 1 or less dies, target opponent loses 2 life and you gain 2 life."],
            |d, _| {
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let drain = vec![lose(Who::TargetPlayer(0), 2), Effect::GainLife { who: Who::You, n: 2 }];
                when(d, dies(Any, You, &[Creature, PowerOrToughnessAtMost(1)]), vec![opponent], drain);
            },
        ),
        "Costume Closet" => s(
            &[
                "This artifact enters with two +1/+1 counters on it.",
                "{T}: Move a +1/+1 counter from this artifact onto target creature you control. Activate only as a sorcery.",
                "Whenever a modified creature you control leaves the battlefield, put a +1/+1 counter on this artifact.",
            ],
            |d, _| {
                d.enters_counters = Some((2, Condition::Always));
                let n = activated(d, "", true, vec![YOUR_CREATURE], vec![p1(W4cP1Effect::MoveCounterFromSource(0))]);
                d.activated[n].sorcery = true;
                when(d, leaves(Any, You, &[Creature, Modified]), vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        // The granted trigger is this card's trigger 0; being about "this creature", it can only
        // ever trigger for the creature that gained it.
        "Galuf's Final Act" => s(
            &["Until end of turn, target creature gets +1/+0 and gains \"When this creature dies, put a number of +1/+1 counters equal to its power on up to one target creature.\""],
            |d, _| {
                let grant = p1(W4cP1Effect::GrantTrigger { slot: 0, trigger: 0 });
                spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: 1, toughness: 0 }, grant]);
                let w = dies(This, Anyone, &[]).amount(W4cP1Amount::Power);
                let ability = up_to(vec![CREATURE], vec![Effect::CountersAmount(0)]);
                d.triggers.push(Trigger { when: When::LaneW4cP1(w), ability });
            },
        ),
        "Jenova, Ancient Calamity" => s(
            &[
                "At the beginning of combat on your turn, put a number of +1/+1 counters equal to Jenova's power on up to one other target creature. That creature becomes a Mutant in addition to its other types.",
                "Whenever a Mutant you control dies during your turn, you draw cards equal to its power.",
            ],
            |d, _| {
                let other = Filter { other: true, ..CREATURE };
                let effects = vec![
                    p1(W4cP1Effect::CountersFromSourcePower(0)),
                    Effect::LaneLpV(LpVEffect::SlotBecomesSubtypes(0, &["Mutant"])),
                ];
                d.triggers.push(Trigger { when: When::BeginCombatYourTurn, ability: up_to(vec![other], effects) });
                let w = dies(Any, You, &[Subtype("Mutant")]).your_turn().amount(W4cP1Amount::Power);
                when(d, w, vec![], vec![Effect::DrawAmount]);
            },
        ),
        "Kraven the Hunter" => s(
            &["Whenever a creature an opponent controls with the greatest power among creatures that player controls dies, draw a card and put a +1/+1 counter on Kraven the Hunter."],
            |d, _| {
                let w = dies(Any, Opponent, &[Creature, GreatestPowerOfItsControllers]);
                when(d, w, vec![], vec![draw(1), Effect::CountersSelf { n: 1 }]);
            },
        ),
        // "Any number of targets" as Sweet-Gum Recluse's (12 slots); the granted trigger as Galuf's.
        "Rabid Attack" => s(
            &["Until end of turn, any number of target creatures you control each get +1/+0 and gain \"When this creature dies, draw a card.\""],
            |d, _| {
                const UP_TO: u8 = 12;
                let each = |slot| [Effect::Pump { slot, power: 1, toughness: 0 }, p1(W4cP1Effect::GrantTrigger { slot, trigger: 0 })];
                d.spell = Some(up_to(vec![YOUR_CREATURE; UP_TO as usize], (0..UP_TO).flat_map(each).collect()));
                when(d, dies(This, Anyone, &[]), vec![], vec![draw(1)]);
            },
        ),
        "Sidequest: Hunt the Mark // Yiazmat, Ultimate Mark" => s(
            &[
                "When this enchantment enters, destroy up to one target creature.",
                "At the beginning of your end step, if a creature died under an opponent's control this turn, create a Treasure token. Then if you control three or more Treasures, transform this enchantment.",
                "Back: {1}{B}, Sacrifice another creature or artifact: Yiazmat gains indestructible until end of turn. Tap it.",
            ],
            |d, t| {
                let ability = up_to(vec![CREATURE], vec![Effect::Destroy(0)]);
                d.triggers.push(Trigger { when: When::Enters, ability });
                let end = When::EndStep { your_turn_only: true };
                let hunt = vec![token(t.treasure), p1(W4cP1Effect::TransformSourceIfYouControl("Treasure", 3))];
                conditional(d, end, Condition::W4cP1CreatureDiedUnderOpponent, vec![], hunt);
                let b = d.back.as_mut().expect("Yiazmat, Ultimate Mark");
                let effects = vec![Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE }, Effect::TapSelf];
                let n = activated(b, "{1}{B}", false, vec![], effects);
                b.activated[n].sacrifice_artifact_or_creature = true;
                b.activated[n].sacrifice_another = true;
            },
        ),
        "Thunderbolts Conspiracy" => s(
            &["Whenever a Villain you control dies, return it to the battlefield under its owner's control with a finality counter on it. That creature is a Hero in addition to its other types."],
            |d, _| {
                let how = W4cP1Return { finality: true, subtypes: &["Hero"], ..W4cP1Return::OWNERS };
                let back = p1(W4cP1Effect::ReturnIt(how));
                when(d, dies(Any, You, &[Subtype("Villain")]), vec![THAT_CARD], vec![back]);
            },
        ),
        "Tom, Bert, and William" => s(
            &[
                "{1}, Sacrifice another creature: Draw cards equal to the sacrificed creature's power, then discard a card.",
                "When Tom, Bert, and William die, if they were a creature, return them to the battlefield. They're an artifact.",
            ],
            |d, _| {
                let n = activated(d, "{1}", false, vec![], vec![Effect::DrawAmount, discard(1)]);
                d.activated[n].sacrifice_other_creature = true;
                d.activated[n].amount_from_victim_power = true;
                let how = W4cP1Return { only_artifact: true, ..W4cP1Return::YOURS };
                when(d, dies(This, Anyone, &[Creature]), vec![], vec![p1(W4cP1Effect::ReturnIt(how))]);
            },
        ),
        "Zero Point Ballad" => s(
            &["Destroy all creatures with toughness X or less. You lose X life. If X is 6 or more, return a creature card put into a graveyard this way to the battlefield under your control."],
            |d, _| {
                const BACK: &[Effect] = &[RETURN_ONE];
                let effects = vec![
                    p1(W4cP1Effect::DestroyEach(W4cP1Group::CreaturesToughnessAtMostX)),
                    p1(W4cP1Effect::YouLoseXLife),
                    p1(W4cP1Effect::IfXAtLeast(6, BACK)),
                ];
                spell(d, vec![], effects);
            },
        ),
        // Goaded as Martial Impetus. The return is a delayed trigger: the Aura's trigger 1.
        "Ghoulish Impetus" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +1/+1, has deathtouch, and is goaded.",
                "When enchanted creature dies, return this card to the battlefield at the beginning of the next end step.",
            ],
            |d, _| {
                aura(d, CREATURE);
                attached(d, false, 1, 1, Keywords::DEATHTOUCH);
                d.goads_enchanted = true;
                when(d, dies(Attached, Anyone, &[Creature]), vec![], vec![p1(W4cP1Effect::AtNextEndStep(1))]);
                on(d, When::Never, vec![], vec![p1(W4cP1Effect::ReturnSourceAura)]);
            },
        ),
        // Extort as lane WA's.
        "Life Insurance" => s(
            &["Extort", "Whenever a nontoken creature dies, you lose 1 life and create a Treasure token."],
            |d, t| {
                let pay = Effect::MayPay(ManaCost::parse("{W/B}").expect("cost"));
                let drain = Effect::MpPb(bolt_core::MpPbEffect::ExtortDrain);
                let gain = Effect::GainLife { who: Who::You, n: 1 };
                on(d, When::YouCast, vec![], vec![pay, drain, lose(Who::EachOpponent, 1), gain]);
                when(d, dies(Any, Anyone, &[Creature, Nontoken]), vec![], vec![lose(Who::You, 1), token(t.treasure)]);
            },
        ),
        "Boggart Shenanigans" => s(
            &["Whenever another Goblin you control is put into a graveyard from the battlefield, you may have this enchantment deal 1 damage to target player or planeswalker."],
            |d, _| {
                let target = Filter { players: true, planeswalkers: true, creatures: false, ..Filter::ANY };
                let w = When::LaneW4cP1(dies(Another, You, &[Subtype("Goblin")]));
                may(d, w, vec![target], vec![damage(1, Recipient::Target(0))]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_P1_SCRIPTED: &[&str] = &[
    "Starfield Mystic",
    "Garna, Bloodfist of Keld",
    "Conclave Mentor",
    "Starfall Invocation",
    "Headless Rider",
    "Vengeful Dead",
    "Wilhelt, the Rotcleaver",
    "Overseer of the Damned",
    "Curator's Ward",
    "Zurgo Stormrender",
    "Ordeal of Nylea",
    "Prowess of the Fair",
    "Death's Presence",
    "Demonic Junker",
    "Vincent Valentine // Galian Beast",
    "Hateful Eidolon",
    "Mask of Griselbrand",
    "Scrap Trawler",
    "Necromantic Selection",
    "Rampant Rejuvenator",
    "Suki, Courageous Rescuer",
    "Murderous Rider // Swift End",
    "Arnyn, Deathbloom Botanist",
    "Costume Closet",
    "Galuf's Final Act",
    "Jenova, Ancient Calamity",
    "Kraven the Hunter",
    "Rabid Attack",
    "Sidequest: Hunt the Mark // Yiazmat, Ultimate Mark",
    "Thunderbolts Conspiracy",
    "Tom, Bert, and William",
    "Zero Point Ballad",
    "Ghoulish Impetus",
    "Life Insurance",
    "Boggart Shenanigans",
];
