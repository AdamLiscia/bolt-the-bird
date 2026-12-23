//! Cards push 4, core lane p910: triggers on discards, sacrifices, targets, activations, crimes, fights
//! and crewing, and attack triggers that test the attackers (bolt-core's game/w4c_p910.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_p910.rs.

use super::*;
use bolt_core::{
    LpPaEffect, LpPbEffect, LpPdEffect, LpUEffect, W3cECards, W3cEEffect, W3cEGrant, W3cEGranted,
    W4cP910At as P9At, W4cP910Condition, W4cP910Effect as P9Effect, W4cP910What as P9What,
    W4cP910When as P9When,
};

const fn p9(when: P9When) -> When {
    When::W4cP910(when)
}

fn lane(e: P9Effect) -> Effect {
    Effect::LaneW4cP910(e)
}

/// "it": the creature the trigger is about.
const IT: Filter = Filter {
    triggering: true,
    ..CREATURE
};

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

/// "Whenever a [what] creature you control attacks".
const fn yours_attack(what: P9What) -> When {
    p9(P9When::Attacks {
        yours: true,
        at: P9At::Anything,
        what,
        another: false,
    })
}

const ATTACKS_ENCHANTED_PLAYER: When = p9(P9When::Attacks {
    yours: false,
    at: P9At::EnchantedPlayer,
    what: P9What::Any,
    another: false,
});

const YOU_SACRIFICE_CREATURE: When = p9(P9When::YouSacrifice {
    creature: true,
    subtypes: &[],
    once_each_turn: false,
});

/// "Repartee — Whenever you cast an instant or sorcery spell that targets a creature".
const REPARTEE: When = p9(P9When::YouCastSpellTargetingCreature);

/// "if you attacked with creatures with total power 6 or greater this combat"
const PACK_TACTICS: Condition = Condition::W4cP910(W4cP910Condition::AttackedWithTotalPowerAtLeast(6));

fn samurai_or_warrior_alone() -> When {
    p9(P9When::AttacksAlone {
        what: P9What::CreatureOf(&["Samurai", "Warrior"]),
        or_this: false,
    })
}

/// An Aura with "Enchant player".
fn curse(d: &mut CardDef) {
    d.aura = true;
    spell(d, vec![Filter::PLAYER], vec![]);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Staff of the Storyteller" => s(
            &[
                "When this artifact enters, create a 1/1 white Spirit creature token with flying.",
                "Whenever you create one or more creature tokens, put a story counter on this artifact.",
                "{W}, {T}, Remove a story counter from this artifact: Draw a card.",
            ],
            |d, t| {
                let spirit = Effect::CreateToken { who: Who::You, def: t.spirit, n: 1 };
                on(d, When::Enters, vec![], vec![spirit]);
                // Story counters are its kind counters (`Object::kind_counters`).
                on(d, p9(P9When::YouCreateCreatureTokens), vec![], vec![Effect::KindCounterSelf(1)]);
                let n = activated(d, "{W}", true, vec![], vec![draw(1)]);
                d.activated[n].remove_kind_counters = 1;
            },
        ),
        "Mardu Ascendancy" => s(
            &[
                "Whenever a nontoken creature you control attacks, create a 1/1 red Goblin creature token that's tapped and attacking.",
                "Sacrifice this enchantment: Creatures you control get +0/+3 until end of turn.",
            ],
            |d, t| {
                let goblin = P9Effect::TokenAttackingYourChoice { def: t.grown("goblin_1_1_red") };
                on(d, yours_attack(P9What::Nontoken), vec![], vec![lane(goblin)]);
                let n = activated(d, "", false, vec![], vec![Effect::PumpAll { who: Who::You, power: 0, toughness: 3 }]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Tectonic Giant" => s(
            &[
                "Whenever this creature attacks or becomes the target of a spell an opponent controls, choose one —",
                "• This creature deals 3 damage to each opponent.",
                "• Exile the top two cards of your library. Choose one of them. Until the end of your next turn, you may play that card.",
            ],
            |d, _| {
                let choices = || {
                    vec![
                        Ability::new(vec![], vec![damage(3, Recipient::EachOpponent)]),
                        Ability::new(vec![], vec![lane(P9Effect::ExileTopChooseOneUntilEndOfYourNextTurn(2))]),
                    ]
                };
                on_modal(d, When::Attacks, None, choices());
                on_modal(d, p9(P9When::ThisTargetedByOpponentsSpell), None, choices());
            },
        ),
        "Ob Nixilis, Captive Kingpin" => s(
            &[
                "Whenever one or more opponents each lose exactly 1 life, put a +1/+1 counter on Ob Nixilis. Exile the top card of your library. Until your next end step, you may play that card.",
            ],
            |d, _| {
                let exile = lane(P9Effect::ExileTopPlayableUntilYourNextEndStep);
                on(d, p9(P9When::OpponentsLoseExactlyOneLife), vec![], vec![Effect::CountersSelf { n: 1 }, exile]);
            },
        ),
        "Patrolling Peacemaker" => s(
            &[
                "This creature enters with two +1/+1 counters on it.",
                "Whenever an opponent commits a crime, proliferate.",
            ],
            |d, _| {
                d.enters_counters = Some((2, Condition::Always));
                on(d, p9(P9When::OpponentCommitsCrime), vec![], vec![Effect::Proliferate]);
            },
        ),
        "Stonehoof Chieftain" => s(
            &[
                "Whenever another creature you control attacks, it gains trample and indestructible until end of turn.",
            ],
            |d, _| {
                let another = P9When::Attacks { yours: true, at: P9At::Anything, what: P9What::Any, another: true };
                let keywords = Keywords::TRAMPLE.with(Keywords::INDESTRUCTIBLE);
                on(d, p9(another), vec![IT], vec![Effect::Grant { slot: 0, keywords }]);
            },
        ),
        "Isolation Cell" => s(
            &[
                "Whenever an opponent casts a creature spell, that player loses 2 life unless they pay {2}.",
            ],
            |d, _| {
                let pay = Effect::LaneLpPb(LpPbEffect::LoseTwoUnlessPayTwo { you: false });
                on(d, p9(P9When::OpponentCastsCreatureSpell), vec![], vec![pay]);
            },
        ),
        "Emberwilde Captain" => s(
            &[
                "When this creature enters, you become the monarch.",
                "Whenever an opponent attacks you while you're the monarch, this creature deals damage to that player equal to the number of cards in their hand.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
                let attacked = p9(P9When::PlayerAttacksYou { while_monarch: true });
                on(d, attacked, vec![], vec![lane(P9Effect::DamageThatPlayerByTheirHand)]);
            },
        ),
        "Harsh Mentor" => s(
            &[
                "Whenever an opponent activates an ability of an artifact, creature, or land on the battlefield, if it isn't a mana ability, this creature deals 2 damage to that player.",
            ],
            |d, _| {
                let when = P9When::OpponentActivates { any_permanent: false, once_each_turn: false };
                on(d, p9(when), vec![], vec![damage(2, Recipient::OpponentThatPlayer)]);
            },
        ),
        "Raid Bombardment" => s(
            &[
                "Whenever a creature you control with power 2 or less attacks, this enchantment deals 1 damage to the player or planeswalker that creature is attacking.",
            ],
            |d, _| {
                let hit = Effect::LaneLpPa(LpPaEffect::DamageWhatExtraAttacks(1));
                on(d, yours_attack(P9What::PowerAtMost(2)), vec![], vec![hit]);
            },
        ),
        "Smothering Abomination" => s(
            &[
                "Devoid",
                "At the beginning of your upkeep, sacrifice a creature.",
                "Whenever you sacrifice a creature, draw a card.",
            ],
            |d, _| {
                d.colors = [false; 5]; // devoid (CR 702.114a)
                let sacrifice = Effect::SacrificeCreatures { who: Who::You, n: 1 };
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![sacrifice]);
                on(d, YOU_SACRIFICE_CREATURE, vec![], vec![draw(1)]);
            },
        ),
        "Raiyuu, Storm's Edge" => s(
            &[
                "Whenever a Samurai or Warrior you control attacks alone, untap it. If it's the first combat phase of the turn, there is an additional combat phase after this phase.",
            ],
            |d, _| {
                let again = lane(P9Effect::AdditionalCombatIfFirst);
                on(d, samurai_or_warrior_alone(), vec![], vec![Effect::UntapExtra, again]);
            },
        ),
        "Selfless Samurai" => s(
            &[
                "Whenever a Samurai or Warrior you control attacks alone, it gains lifelink until end of turn.",
                "Sacrifice this creature: Another target creature you control gains indestructible until end of turn.",
            ],
            |d, _| {
                let lifelink = Effect::Grant { slot: 0, keywords: Keywords::LIFELINK };
                on(d, samurai_or_warrior_alone(), vec![IT], vec![lifelink]);
                let another = Filter { other: true, ..YOUR_CREATURE };
                let save = Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE };
                let n = activated(d, "", false, vec![another], vec![save]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Windreader Sphinx" => s(
            &[
                "Whenever a creature with flying attacks, you may draw a card.",
            ],
            |d, _| {
                let flier = P9When::Attacks { yours: false, at: P9At::Anything, what: P9What::Flying, another: false };
                may(d, p9(flier), vec![], vec![draw(1)]);
            },
        ),
        "Gimli's Reckless Might" => s(
            &[
                "Creatures you control have haste.",
                "Formidable — Whenever you attack, if creatures you control have total power 8 or greater, target attacking creature you control fights up to one target creature you don't control.",
            ],
            |d, _| {
                static_on(d, Scope::YourCreatures, false, Keywords::HASTE);
                let attacker = Filter { attacking: true, ..YOUR_CREATURE };
                let mut fight = Ability::new(vec![attacker, OPP_CREATURE], vec![Effect::FightBetween { a: 0, b: 1 }]);
                fight.min_targets = Some(1);
                fight.condition = Some(Condition::W4cP910(W4cP910Condition::YourTotalPowerAtLeast(8)));
                d.triggers.push(Trigger { when: When::YouAttack, ability: fight });
            },
        ),
        "Mobilizer Mech" => s(
            &[
                "Whenever this Vehicle becomes crewed, up to one other target Vehicle you control becomes an artifact creature until end of turn.",
                "Crew 3",
            ],
            |d, _| {
                let vehicle = Filter { subtype: Some("Vehicle"), other: true, controller: Controller::You, ..PERMANENT };
                let ability = up_to(vec![vehicle], vec![lane(P9Effect::SlotBecomesArtifactCreature(0))]);
                d.triggers.push(Trigger { when: p9(P9When::ThisBecomesCrewed), ability });
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 3;
            },
        ),
        "Minion of the Mighty" => s(
            &[
                "Pack tactics — Whenever this creature attacks, if you attacked with creatures with total power 6 or greater this combat, you may put a Dragon creature card from your hand onto the battlefield tapped and attacking.",
            ],
            |d, _| {
                let dragon = lane(P9Effect::MayPutFromHandAttackingYourChoice(&["Dragon"]));
                conditional(d, When::Attacks, PACK_TACTICS, vec![], vec![dragon]);
            },
        ),
        "Linden, the Steadfast Queen" => s(
            &[
                "Whenever a white creature you control attacks, you gain 1 life.",
            ],
            |d, _| {
                let gain = Effect::GainLife { who: Who::You, n: 1 };
                on(d, yours_attack(P9What::Color(0)), vec![], vec![gain]);
            },
        ),
        "Archnemesis" => s(
            &[
                "Enchant opponent",
                "Whenever you attack enchanted player, that player loses 2 life. You draw a card and gain 2 life.",
                "Whenever a player attacks you, you may attach this Aura to that player.",
            ],
            |d, _| {
                d.aura = true;
                spell(d, vec![Filter::PLAYER.controlled_by(Controller::Opponent)], vec![]);
                let gain = Effect::GainLife { who: Who::You, n: 2 };
                let effects = vec![lane(P9Effect::ThatPlayerLosesLife(2)), draw(1), gain];
                on(d, p9(P9When::YouAttackEnchantedPlayer), vec![], effects);
                let attacked = p9(P9When::PlayerAttacksYou { while_monarch: false });
                may(d, attacked, vec![], vec![lane(P9Effect::AttachThisToThatPlayer)]);
            },
        ),
        "Diffusion Sliver" => s(
            &[
                "Whenever a Sliver creature you control becomes the target of a spell or ability an opponent controls, counter that spell or ability unless its controller pays {2}.",
            ],
            |d, _| {
                let sliver = P9When::YoursTargetedByOpponent(P9What::CreatureOf(&["Sliver"]));
                on(d, p9(sliver), vec![], vec![lane(P9Effect::CounterItUnlessPays(2))]);
            },
        ),
        "Party Dude" => s(
            &[
                "When this Class enters, each player creates a Food token.",
                "{1}{G}: Level 2",
                "Whenever an artifact an opponent controls is put into a graveyard from the battlefield, draw a card.",
                "{4}{G}: Level 3",
                "Whenever one or more of your opponents are attacked, up to one target attacking creature gets +X/+X until end of turn, where X is the number of cards in your hand.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![lane(P9Effect::EachPlayerCreates { def: t.food })]);
                let mut level = |cost: &str, level: u8| {
                    let n = activated(d, cost, false, vec![], vec![Effect::ClassLevelUp(level)]);
                    d.activated[n].sorcery = true;
                    d.activated[n].level_up_to = level;
                };
                level("{1}{G}", 2);
                level("{4}{G}", 3);
                on(d, p9(P9When::OpponentArtifactDies { level: 2 }), vec![], vec![draw(1)]);
                let attacker = Filter { attacking: true, ..CREATURE };
                let ability = up_to(vec![attacker], vec![lane(P9Effect::PumpSlotByYourHand(0))]);
                d.triggers.push(Trigger { when: p9(P9When::OpponentsAttacked { level: 3 }), ability });
            },
        ),
        "Akki Battle Squad" => s(
            &[
                "Whenever one or more modified creatures you control attack, untap all modified creatures you control. After this phase, there is an additional combat phase. This ability triggers only once each turn.",
            ],
            |d, _| {
                let modified = P9When::YouAttackWith { what: P9What::Modified, at_least: 1, once_each_turn: true };
                let untap = lane(P9Effect::UntapYourModifiedCreatures);
                on(d, p9(modified), vec![], vec![untap, Effect::AdditionalCombatAfterThisPhase]);
            },
        ),
        "Kami of Celebration" => s(
            &[
                "Whenever a modified creature you control attacks, exile the top card of your library. You may play that card this turn.",
                "Whenever you cast a spell from exile, put a +1/+1 counter on target creature you control.",
            ],
            |d, _| {
                on(d, yours_attack(P9What::Modified), vec![], vec![Effect::ExileTopToPlayThisTurn(1)]);
                on(d, When::YouCastSpellFromExile, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        "Melancholic Poet" => s(
            &[
                "Repartee — Whenever you cast an instant or sorcery spell that targets a creature, each opponent loses 1 life and you gain 1 life.",
            ],
            |d, _| {
                let gain = Effect::GainLife { who: Who::You, n: 1 };
                on(d, REPARTEE, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, gain]);
            },
        ),
        "Nev, the Practical Dean" => s(
            &[
                "Creatures you control with counters on them have trample.",
                "Whenever you cast your first spell with {X} in its mana cost each turn, put X +1/+1 counters on Nev.",
            ],
            |d, _| {
                static_on(d, Scope::W4cP910YourCreaturesWithAnyCounter, false, Keywords::TRAMPLE);
                on(d, p9(P9When::YouCastFirstXSpellEachTurn), vec![], vec![Effect::CountersSelfAmount]);
            },
        ),
        "Tide Skimmer" => s(
            &[
                "Whenever you attack with two or more creatures with flying, draw a card.",
            ],
            |d, _| {
                let fliers = P9When::YouAttackWith { what: P9What::Flying, at_least: 2, once_each_turn: false };
                on(d, p9(fliers), vec![], vec![draw(1)]);
            },
        ),
        "Foe-Razer Regent" => s(
            &[
                "When this creature enters, you may have it fight target creature you don't control.",
                "Whenever a creature you control fights, put two +1/+1 counters on it at the beginning of the next end step.",
            ],
            |d, _| {
                may(d, When::Enters, vec![OPP_CREATURE], vec![Effect::Fight(0)]);
                let later = lane(P9Effect::AtNextEndStep { trigger: d.triggers.len() as u8 + 1 });
                on(d, p9(P9When::YourCreatureFights), vec![IT], vec![later]);
                on(d, p9(P9When::Delayed), vec![IT], vec![Effect::Counters { slot: 0, n: 2 }]);
            },
        ),
        "Ironsoul Enforcer" => s(
            &[
                "Whenever this creature or a commander you control attacks alone, return target artifact card from your graveyard to the battlefield.",
            ],
            |d, _| {
                let artifact = Filter { artifact_cards: true, ..graveyard_cards(false, Controller::You) };
                let when = P9When::AttacksAlone { what: P9What::Commander, or_this: true };
                on(d, p9(when), vec![artifact], vec![Effect::Reanimate(0)]);
            },
        ),
        "Elite Scaleguard" => s(
            &[
                "When this creature enters, bolster 2.",
                "Whenever a creature you control with a +1/+1 counter on it attacks, tap target creature defending player controls.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::LaneLpU(LpUEffect::Bolster(2))]);
                let theirs = Filter { mp_that_player: true, ..OPP_CREATURE };
                on(d, yours_attack(P9What::PlusCounter), vec![theirs], vec![Effect::Tap(0)]);
            },
        ),
        "Astrid Peth" => s(
            &[
                "Whenever Astrid Peth enters or attacks, create a Food token.",
                "Brand-new Sky — Whenever you sacrifice a Clue or Food, Astrid Peth explores.",
            ],
            |d, t| {
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]);
                }
                let subtypes = &["Clue", "Food"];
                let when = P9When::YouSacrifice { creature: false, subtypes, once_each_turn: false };
                on(d, p9(when), vec![], vec![lane(P9Effect::ThisExplores)]);
            },
        ),
        "Wand of Orcus" => s(
            &[
                "Whenever equipped creature attacks or blocks, it and Zombies you control gain deathtouch until end of turn.",
                "Whenever equipped creature deals combat damage to a player, create that many 2/2 black Zombie creature tokens.",
                "Equip {3}",
            ],
            |d, t| {
                let gain = P9Effect::ItAndYourSubtypeGain { sub: "Zombie", keywords: Keywords::DEATHTOUCH };
                on(d, p9(P9When::EquippedAttacksOrBlocks), vec![], vec![lane(gain)]);
                let zombies = Effect::CreateTokensAmount { def: t.zombie };
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![zombies]);
                equip(d, "{3}");
            },
        ),
        "Battle Cry Goblin" => s(
            &[
                "{1}{R}: Goblins you control get +1/+0 and gain haste until end of turn.",
                "Pack tactics — Whenever this creature attacks, if you attacked with creatures with total power 6 or greater this combat, create a 1/1 red Goblin creature token that's tapped and attacking.",
            ],
            |d, t| {
                let pump = Effect::PumpYourSubtypeEot { sub: "Goblin", power: 1, toughness: 0 };
                // No "it" here: `extra` is empty in an activated ability.
                let haste = lane(P9Effect::ItAndYourSubtypeGain { sub: "Goblin", keywords: Keywords::HASTE });
                activated(d, "{1}{R}", false, vec![], vec![pump, haste]);
                let goblin = lane(P9Effect::TokenAttackingYourChoice { def: t.grown("goblin_1_1_red") });
                conditional(d, When::Attacks, PACK_TACTICS, vec![], vec![goblin]);
            },
        ),
        "Rug of Smothering" => s(
            &[
                "Whenever a player casts a spell, they lose 1 life for each spell they've cast this turn.",
            ],
            |d, _| {
                let lose = lane(P9Effect::ThatPlayerLosesLifePerSpellCast);
                on(d, p9(P9When::PlayerCastsSpell), vec![], vec![lose]);
            },
        ),
        "Brass Infiniscope" => s(
            &[
                "{T}: Add {C}{C}. When you next cast a spell with {X} in its mana cost this turn, you draw a card and gain half X life, rounded down.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.mana_amount = 2;
                let effects = vec![draw(1), lane(P9Effect::GainHalfAmount)];
                on(d, p9(P9When::NextXSpellAfterThisMana), vec![], effects);
            },
        ),
        "Piper Wright, Publick Reporter" => s(
            &[
                "Whenever Piper Wright deals combat damage to a player, investigate that many times.",
                "Whenever you sacrifice a Clue, put a +1/+1 counter on target creature you control.",
            ],
            |d, t| {
                let investigate = lane(P9Effect::InvestigateAmount { def: t.clue });
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![investigate]);
                let counter = Effect::Counters { slot: 0, n: 1 };
                on(d, When::YouSacrificeSubtype("Clue"), vec![YOUR_CREATURE], vec![counter]);
            },
        ),
        "Baloth Prime" => s(
            &[
                "This creature enters tapped with six stun counters on it.",
                "Whenever you sacrifice a land, create a tapped 4/4 green Beast creature token and untap this creature.",
                "{4}, Sacrifice a land: You gain 2 life.",
            ],
            |d, t| {
                d.enters_tapped = true;
                d.mana_ext.w4c_p910.enters_with_stun = 6;
                let beast = lane(P9Effect::CreateTappedToken { def: t.grown("beast_4_4_green") });
                on(d, When::YouSacrificeLand, vec![], vec![beast, Effect::UntapSelf]);
                let n = activated(d, "{4}", false, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
                d.activated[n].sacrifice_land = true;
            },
        ),
        "Lulu, Stern Guardian" => s(
            &[
                "Whenever an opponent attacks you, choose target creature attacking you. Put a stun counter on that creature.",
                "{3}{U}: Proliferate.",
            ],
            |d, _| {
                let attacker = Filter { attacking: true, lpo_attacking_you: true, ..CREATURE };
                let attacked = p9(P9When::PlayerAttacksYou { while_monarch: false });
                on(d, attacked, vec![attacker], vec![lane(P9Effect::StunCounter(0))]);
                activated(d, "{3}{U}", false, vec![], vec![Effect::Proliferate]);
            },
        ),
        "Traxos, Scourge Eternal" => s(
            &[
                "Traxos doesn't untap during your untap step.",
                "Whenever you cast an artifact or creature spell, untap Traxos.",
            ],
            |d, _| {
                d.doesnt_untap = true;
                on(d, p9(P9When::YouCastArtifactOrCreature), vec![], vec![Effect::UntapSelf]);
            },
        ),
        "Aurora Phoenix" => s(
            &[
                "Cascade",
                "Whenever you cast a spell with cascade, return this card from your graveyard to your hand.",
            ],
            |d, _| {
                on(d, When::CastThisSpell, vec![], vec![Effect::Cascade]);
                on(d, p9(P9When::YouCastCascadeFromGraveyard), vec![], vec![Effect::ReturnSelfToHand]);
            },
        ),
        "The Frightful Four" => s(
            &[
                "Whenever an opponent casts their first noncreature spell each turn, that player loses life equal to that spell's mana value.",
            ],
            |d, _| {
                let lose = lane(P9Effect::ThatPlayerLosesAmount);
                on(d, p9(P9When::OpponentCastsFirstNoncreature), vec![], vec![lose]);
            },
        ),
        "Endless Ranks of HYDRA" => s(
            &[
                "For each opponent, you create a 2/1 black Villain creature token with menace.",
                "Whenever your commander enters or attacks, you may pay {1}{B}. If you do, return this card from your graveyard to your hand.",
            ],
            |d, t| {
                let villains = LpPaEffect::CreateTokenPerOpponent(t.grown("villain_2_1_black_menace"));
                spell(d, vec![], vec![Effect::LaneLpPa(villains)]);
                let pay = Effect::MayPay(ManaCost::parse("{1}{B}").expect("cost"));
                let back = vec![pay, Effect::ReturnSelfToHand];
                on(d, p9(P9When::YourCommanderFromGraveyard), vec![], back);
            },
        ),
        "Surly Badgersaur" => s(
            &[
                "Whenever you discard a creature card, put a +1/+1 counter on this creature.",
                "Whenever you discard a land card, create a Treasure token.",
                "Whenever you discard a noncreature, nonland card, this creature fights up to one target creature you don't control.",
            ],
            |d, t| {
                let creature = p9(P9When::YouDiscard { creature: true, land: false });
                on(d, creature, vec![], vec![Effect::CountersSelf { n: 1 }]);
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                on(d, p9(P9When::YouDiscard { creature: false, land: true }), vec![], vec![treasure]);
                let other = p9(P9When::YouDiscard { creature: false, land: false });
                d.triggers.push(Trigger { when: other, ability: up_to(vec![OPP_CREATURE], vec![Effect::Fight(0)]) });
            },
        ),
        "Shang-Chi and the Ten Rings" => s(
            &[
                "Whenever you draw a card, put a +1/+1 counter on Shang-Chi.",
                "When the tenth +1/+1 counter is put on Shang-Chi, you draw five cards and gain 5 life.",
            ],
            |d, _| {
                on(d, When::YouDraw, vec![], vec![Effect::CountersSelf { n: 1 }]);
                let gain = Effect::GainLife { who: Who::You, n: 5 };
                on(d, p9(P9When::PlusCountersReach(10)), vec![], vec![draw(5), gain]);
            },
        ),
        "Fervent Charge" => s(
            &[
                "Whenever a creature you control attacks, it gets +2/+2 until end of turn.",
            ],
            |d, _| {
                let pump = Effect::Pump { slot: 0, power: 2, toughness: 2 };
                on(d, yours_attack(P9What::Any), vec![IT], vec![pump]);
            },
        ),
        "Righteous Cause" => s(
            &[
                "Whenever a creature attacks, you gain 1 life.",
            ],
            |d, _| {
                let any = P9When::Attacks { yours: false, at: P9At::Anything, what: P9What::Any, another: false };
                on(d, p9(any), vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
            },
        ),
        "Calculating Lich" => s(
            &[
                "Whenever a creature attacks one of your opponents, that player loses 1 life.",
            ],
            |d, _| {
                let when = P9When::Attacks { yours: false, at: P9At::YourOpponent, what: P9What::Any, another: false };
                on(d, p9(when), vec![], vec![lane(P9Effect::ThatPlayerLosesLife(1))]);
            },
        ),
        "Curse of Predation" => s(
            &[
                "Enchant player",
                "Whenever a creature attacks enchanted player, put a +1/+1 counter on it.",
            ],
            |d, _| {
                curse(d);
                on(d, ATTACKS_ENCHANTED_PLAYER, vec![IT], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        "Curse of the Forsaken" => s(
            &[
                "Enchant player",
                "Whenever a creature attacks enchanted player, its controller gains 1 life.",
            ],
            |d, _| {
                curse(d);
                on(d, ATTACKS_ENCHANTED_PLAYER, vec![], vec![lane(P9Effect::ItsControllerGainsLife(1))]);
            },
        ),
        "Ruthless Deathfang" => s(
            &[
                "Whenever you sacrifice a creature, target opponent sacrifices a creature of their choice.",
            ],
            |d, _| {
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let sacrifice = Effect::SacrificeCreatures { who: Who::TargetPlayer(0), n: 1 };
                on(d, YOU_SACRIFICE_CREATURE, vec![opponent], vec![sacrifice]);
            },
        ),
        "Finest Hour" => s(
            &[
                "Exalted",
                "Whenever a creature you control attacks alone, if it's the first combat phase of the turn, untap that creature. After this phase, there is an additional combat phase.",
            ],
            |d, _| {
                on(d, When::YouAttack, vec![], vec![Effect::Exalted]); // exalted (CR 702.83)
                let alone = p9(P9When::AttacksAlone { what: P9What::Any, or_this: false });
                let again = vec![Effect::UntapExtra, Effect::AdditionalCombatAfterThisPhase];
                conditional(d, alone, Condition::FirstCombatOfTurn, vec![], again);
            },
        ),
        "HYDRA Infiltration" => s(
            &[
                "When this enchantment enters, target opponent discards two cards.",
                "Whenever a creature you control attacks alone, target opponent loses 1 life and you gain 1 life.",
            ],
            |d, _| {
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let two = Effect::Discard { who: Who::TargetPlayer(0), n: 2 };
                on(d, When::Enters, vec![opponent], vec![two]);
                let alone = p9(P9When::AttacksAlone { what: P9What::Any, or_this: false });
                let lose = Effect::LoseLife { who: Who::TargetPlayer(0), n: 1 };
                on(d, alone, vec![opponent], vec![lose, Effect::GainLife { who: Who::You, n: 1 }]);
            },
        ),
        "Tactical Officer" => s(
            &[
                "Whenever you attack while creatures you control have total power 8 or greater, put a +1/+1 counter on this creature. Untap it.",
            ],
            |d, _| {
                let when = p9(P9When::YouAttackWhileTotalPower(8));
                on(d, when, vec![], vec![Effect::CountersSelf { n: 1 }, Effect::UntapSelf]);
            },
        ),
        "Fey Steed" => s(
            &[
                "Whenever this creature attacks, another target attacking creature you control gains indestructible until end of turn.",
                "Whenever a creature or planeswalker you control becomes the target of a spell or ability an opponent controls, you may draw a card.",
            ],
            |d, _| {
                let another = Filter { attacking: true, other: true, ..YOUR_CREATURE };
                let save = Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE };
                on(d, When::Attacks, vec![another], vec![save]);
                let when = P9When::YoursTargetedByOpponent(P9What::CreatureOrPlaneswalker);
                may(d, p9(when), vec![], vec![draw(1)]);
            },
        ),
        "Graduation Day" => s(
            &[
                "Repartee — Whenever you cast an instant or sorcery spell that targets a creature, put a +1/+1 counter on target creature you control.",
            ],
            |d, _| {
                on(d, REPARTEE, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        "Lecturing Scornmage" => s(
            &[
                "Repartee — Whenever you cast an instant or sorcery spell that targets a creature, put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                on(d, REPARTEE, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Rehearsed Debater" => s(
            &[
                "Repartee — Whenever you cast an instant or sorcery spell that targets a creature, this creature gets +1/+1 until end of turn.",
            ],
            |d, _| {
                on(d, REPARTEE, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
            },
        ),
        "Stirring Hopesinger" => s(
            &[
                "Repartee — Whenever you cast an instant or sorcery spell that targets a creature, put a +1/+1 counter on each creature you control.",
            ],
            |d, _| {
                on(d, REPARTEE, vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }]);
            },
        ),
        "Snooping Page" => s(
            &[
                "Repartee — Whenever you cast an instant or sorcery spell that targets a creature, this creature can't be blocked this turn.",
                "Whenever this creature deals combat damage to a player, you draw a card and lose 1 life.",
            ],
            |d, _| {
                on(d, REPARTEE, vec![], vec![Effect::GrantSelf { keywords: Keywords::UNBLOCKABLE }]);
                let lose = Effect::LoseLife { who: Who::You, n: 1 };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1), lose]);
            },
        ),
        "Inkling Mascot" => s(
            &[
                "Repartee — Whenever you cast an instant or sorcery spell that targets a creature, this creature gains flying until end of turn. Surveil 1.",
            ],
            |d, _| {
                let fly = Effect::GrantSelf { keywords: Keywords::FLYING };
                on(d, REPARTEE, vec![], vec![fly, Effect::Surveil { n: 1 }]);
            },
        ),
        "Inkshape Demonstrator" => s(
            &[
                "Ward {2}",
                "Repartee — Whenever you cast an instant or sorcery spell that targets a creature, this creature gets +1/+0 and gains lifelink until end of turn.",
            ],
            |d, _| {
                d.ward = ManaCost::parse("{2}");
                let lifelink = Effect::GrantSelf { keywords: Keywords::LIFELINK };
                on(d, REPARTEE, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }, lifelink]);
            },
        ),
        "Forum Necroscribe" => s(
            &[
                "Ward—Discard a card.",
                "Repartee — Whenever you cast an instant or sorcery spell that targets a creature, return target creature card from your graveyard to the battlefield.",
            ],
            |d, _| {
                d.ward_discard = true;
                on(d, REPARTEE, vec![graveyard_cards(true, Controller::You)], vec![Effect::Reanimate(0)]);
            },
        ),
        "Frost Titan" => s(
            &[
                "Whenever this creature becomes the target of a spell or ability an opponent controls, counter that spell or ability unless its controller pays {2}.",
                "Whenever this creature enters or attacks, tap target permanent. It doesn't untap during its controller's next untap step.",
            ],
            |d, _| {
                on(d, p9(P9When::ThisTargetedByOpponent), vec![], vec![lane(P9Effect::CounterItUnlessPays(2))]);
                for when in [When::Enters, When::Attacks] {
                    let skip = Effect::LaneLpPd(LpPdEffect::SkipNextUntap(0));
                    on(d, when, vec![PERMANENT], vec![Effect::Tap(0), skip]);
                }
            },
        ),
        "Black Bolt, Inhuman King" => s(
            &[
                "Whenever you cast a noncreature spell, Black Bolt gets +2/+2 until end of turn.",
                "Lethal Voice — Whenever Black Bolt becomes the target of a spell or ability an opponent controls, destroy target nonland permanent that player controls.",
            ],
            |d, _| {
                on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 2, toughness: 2 }]);
                let theirs = Filter { lppa_about_controls: true, ..OPP_NONLAND };
                on(d, p9(P9When::ThisTargetedByOpponent), vec![theirs], vec![Effect::Destroy(0)]);
            },
        ),
        "Skyboon Evangelist" => s(
            &[
                "When this creature enters, support 6.",
                "Whenever a creature with a counter on it attacks one of your opponents, that creature gains flying until end of turn.",
            ],
            |d, _| {
                let other = Filter { other: true, ..CREATURE };
                let support = (0..6).map(|slot| Effect::Counters { slot, n: 1 }).collect();
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![other; 6], support) });
                let countered = P9When::Attacks { yours: false, at: P9At::YourOpponent, what: P9What::AnyCounter, another: false };
                on(d, p9(countered), vec![IT], vec![Effect::Grant { slot: 0, keywords: Keywords::FLYING }]);
            },
        ),
        "Heiko Yamazaki, the General" => s(
            &[
                "Whenever a Samurai or Warrior you control attacks alone, you may cast target artifact card from your graveyard this turn.",
            ],
            |d, _| {
                let artifact = Filter { artifact_cards: true, ..graveyard_cards(false, Controller::You) };
                on(d, samurai_or_warrior_alone(), vec![artifact], vec![lane(P9Effect::MayCastSlotThisTurn(0))]);
            },
        ),
        "Gaea's Blessing" => s(
            &[
                "Target player shuffles up to three target cards from their graveyard into their library.",
                "Draw a card.",
                "When this card is put into your graveyard from your library, shuffle your graveyard into your library.",
            ],
            |d, _| {
                let theirs = Filter { w4c_p910_first_targets_graveyard: true, ..graveyard_cards(false, Controller::Any) };
                let shuffle = lane(P9Effect::ShufflesTargetsIntoLibrary);
                let mut a = Ability::new(vec![Filter::PLAYER, theirs, theirs, theirs], vec![shuffle, draw(1)]);
                a.min_targets = Some(1); // the player
                d.spell = Some(a);
                on(d, p9(P9When::ThisMilled), vec![], vec![Effect::OwnerShufflesGraveyardIntoLibrary]);
            },
        ),
        "Ghost Ark" => s(
            &[
                "Repair Barge — Whenever this Vehicle becomes crewed, each artifact creature card in your graveyard gains unearth {3} until end of turn.",
                "Crew 2",
            ],
            |d, _| {
                let unearth = W3cEGranted::Unearth(ManaCost::parse("{3}").expect("cost"));
                let grant = W3cEEffect::GrantYourGraveyard {
                    cards: W3cECards::ArtifactCreature,
                    grant: W3cEGrant::Ability(unearth),
                };
                on(d, p9(P9When::ThisBecomesCrewed), vec![], vec![Effect::LaneW3cE(grant)]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
            },
        ),
        _ => None,
    }
}

pub const W4_C_P910_SCRIPTED: &[&str] = &[
    "Staff of the Storyteller",
    "Mardu Ascendancy",
    "Tectonic Giant",
    "Ob Nixilis, Captive Kingpin",
    "Patrolling Peacemaker",
    "Stonehoof Chieftain",
    "Isolation Cell",
    "Emberwilde Captain",
    "Harsh Mentor",
    "Raid Bombardment",
    "Smothering Abomination",
    "Raiyuu, Storm's Edge",
    "Selfless Samurai",
    "Windreader Sphinx",
    "Gimli's Reckless Might",
    "Mobilizer Mech",
    "Minion of the Mighty",
    "Linden, the Steadfast Queen",
    "Archnemesis",
    "Diffusion Sliver",
    "Party Dude",
    "Akki Battle Squad",
    "Kami of Celebration",
    "Melancholic Poet",
    "Nev, the Practical Dean",
    "Tide Skimmer",
    "Foe-Razer Regent",
    "Ironsoul Enforcer",
    "Elite Scaleguard",
    "Astrid Peth",
    "Wand of Orcus",
    "Battle Cry Goblin",
    "Rug of Smothering",
    "Brass Infiniscope",
    "Piper Wright, Publick Reporter",
    "Baloth Prime",
    "Lulu, Stern Guardian",
    "Traxos, Scourge Eternal",
    "Aurora Phoenix",
    "The Frightful Four",
    "Endless Ranks of HYDRA",
    "Surly Badgersaur",
    "Shang-Chi and the Ten Rings",
    "Fervent Charge",
    "Righteous Cause",
    "Calculating Lich",
    "Curse of Predation",
    "Curse of the Forsaken",
    "Ruthless Deathfang",
    "Finest Hour",
    "HYDRA Infiltration",
    "Tactical Officer",
    "Fey Steed",
    "Graduation Day",
    "Lecturing Scornmage",
    "Rehearsed Debater",
    "Stirring Hopesinger",
    "Snooping Page",
    "Inkling Mascot",
    "Inkshape Demonstrator",
    "Forum Necroscribe",
    "Frost Titan",
    "Black Bolt, Inhuman King",
    "Skyboon Evangelist",
    "Heiko Yamazaki, the General",
    "Gaea's Blessing",
    "Ghost Ark",
];
