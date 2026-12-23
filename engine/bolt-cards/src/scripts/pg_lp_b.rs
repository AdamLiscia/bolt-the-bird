//! Playgroup decks, Mac lane B: DonSpider's Sythis (NL 2293), Y'shtola (NL 1367) and Baylen
//! (NL 427). Conventions: docs/lane-brief.md. Card text: assets/CMD_oracle.json. Tests:
//! tests/pg_lp_b.rs. Engine pieces: bolt-core/src/game/lp_b.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpBEffect;

fn lane(e: LpBEffect) -> Effect {
    Effect::LaneLpB(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Sythis, Harvest's Hand (NL 2293) ----
        "Bilbo's Gambit" => s(
            &[
                "Gift a Treasure",
                "Return target spell to its owner's hand. If the gift was promised, players can't cast spells this turn.",
            ],
            |d, t| {
                // The gift is promised by casting it "kicked" for no extra cost.
                d.kicker = Some(ManaCost::default());
                spell(d, vec![SPELL], vec![Effect::BounceSpellOrPermanent(0)]);
                d.kicked_spell = Some(Ability::new(
                    vec![SPELL],
                    vec![
                        lane(LpBEffect::GiftToken(t.treasure)),
                        Effect::BounceSpellOrPermanent(0),
                        lane(LpBEffect::NoSpellsThisTurn),
                    ],
                ));
            },
        ),
        "Bruna, the Fading Light" => s(
            &["When you cast this spell, you may return target Angel or Human creature card from your graveyard to the battlefield."],
            |d, _| {
                // Meld (with Gisela) is reminder text here: the pair isn't melded by this script.
                let angel_or_human = Filter { subtypes_any: &["Angel", "Human"], ..graveyard_cards(true, Controller::You) };
                may(d, When::CastThisSpell, vec![angel_or_human], vec![Effect::Reanimate(0)]);
            },
        ),
        "Champions from Beyond" => s(
            &[
                "When this enchantment enters, create X 1/1 colorless Hero creature tokens.",
                "Light Party \u{2014} Whenever you attack with four or more creatures, scry 2, then draw a card.",
                "Full Party \u{2014} Whenever you attack with eight or more creatures, those creatures get +4/+4 until end of turn.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![lane(LpBEffect::CreateTokensSourceX(t.hero))]);
                on(d, When::YouAttackWithAtLeast(4), vec![], vec![Effect::Scry { n: 2 }, draw(1)]);
                let pump = lane(LpBEffect::PumpAttackers { power: 4, toughness: 4 });
                on(d, When::YouAttackWithAtLeast(8), vec![], vec![pump]);
            },
        ),
        "Containment Priest" => s(
            &["If a nontoken creature would enter and it wasn't cast, exile it instead."],
            |d, _| d.lp_b.exiles_uncast_creatures = true,
        ),
        "Gauntlets of Light" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +0/+2 and assigns combat damage equal to its toughness rather than its power.",
                "Enchanted creature has \"{2}{W}: Untap this creature.\"",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 0, 2, Keywords::NONE);
                d.lp_b.enchanted_assigns_by_toughness = true;
                let n = activated(d, "{2}{W}", false, vec![], vec![Effect::UntapExtra]);
                d.activated[n].granted_to_attached = true;
            },
        ),
        "Linvala, Keeper of Silence" => s(
            &["Activated abilities of creatures your opponents control can't be activated."],
            |d, _| d.lp_b.opponents_creature_abilities_stopped = true,
        ),
        "Seal of Cleansing" => s(&["Sacrifice this enchantment: Destroy target artifact or enchantment."], |d, _| {
            let n = activated(d, "", false, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Secret Arcade // Dusty Parlor" => s(
            &[
                "Nonland permanents you control and permanent spells you control are enchantments in addition to their other types.",
                "Split: Whenever you cast an enchantment spell, put a number of +1/+1 counters equal to that spell's mana value on up to one target creature.",
            ],
            |d, _| {
                // A Room (CR 709.5): each door's ability works only while that door is unlocked.
                d.zones.room = true;
                d.lp_b.your_permanents_are_enchantments = true;
                omen(d, Ability::new(vec![], vec![]));
                let mut parlor = up_to(vec![CREATURE], vec![lane(LpBEffect::CountersSlotSpellManaValue(0))]);
                parlor.condition = Some(Condition::LpBDoorUnlocked(1));
                d.triggers.push(Trigger { when: When::YouCastEnchantment, ability: parlor });
            },
        ),
        // ---- Y'shtola, Night's Blessed (NL 1367) ----
        "Brainsurge" => s(
            &["Draw four cards, then put two cards from your hand on top of your library in any order."],
            |d, _| spell(d, vec![], vec![Effect::DrawThenPutBack { draw: 4, back: 2 }]),
        ),
        "Read the Bones" => s(&["Scry 2, then draw two cards. You lose 2 life."], |d, _| {
            spell(d, vec![], vec![Effect::Scry { n: 2 }, draw(2), Effect::LoseLife { who: Who::You, n: 2 }])
        }),
        "Black Mage's Rod" => s(
            &[
                "Job select",
                "Equipped creature gets +1/+0, has \"Whenever you cast a noncreature spell, this creature deals 1 damage to each opponent,\" and is a Wizard in addition to its other types.",
                "Equip {3}",
            ],
            |d, t| {
                d.mana_ext.w4c_bugs4.creature_has_triggers = true;
                on(d, When::Enters, vec![], vec![lane(LpBEffect::CreateTokenAttachSource(t.hero))]);
                attached(d, false, 1, 0, Keywords::NONE);
                // The equipped creature's granted trigger, kept on the Equipment (as The Reaver
                // Cleaver's): the creature deals the damage.
                let ping = lane(LpBEffect::AttachedDealsDamageEachOpponent(1));
                on(d, When::YouCastNoncreature, vec![], vec![ping]);
                d.lp_b.equipped_subtype = Some("Wizard");
                equip(d, "{3}");
            },
        ),
        "Chrome Host Seedshark" => s(
            &["Whenever you cast a noncreature spell, incubate X, where X is that spell's mana value."],
            |d, t| {
                // "At least 0": every noncreature spell, with that spell as the trigger's `extra`.
                let incubate = lane(LpBEffect::IncubateSpellManaValue(t.incubator));
                on(d, When::YouCastNoncreatureMvAtLeast(0), vec![], vec![incubate]);
            },
        ),
        "Circle of Power" => s(
            &[
                "You draw two cards and you lose 2 life. Create a 0/1 black Wizard creature token with \"Whenever you cast a noncreature spell, this token deals 1 damage to each opponent.\"",
                "Wizards you control get +1/+0 and gain lifelink until end of turn.",
            ],
            |d, t| {
                let pump = LpBEffect::PumpSubtypeGrant { sub: "Wizard", power: 1, toughness: 0, keywords: Keywords::LIFELINK };
                let effects = vec![
                    draw(2),
                    Effect::LoseLife { who: Who::You, n: 2 },
                    Effect::CreateToken { who: Who::You, def: t.wizard_ping, n: 1 },
                    lane(pump),
                ];
                spell(d, vec![], effects);
            },
        ),
        "Cornered by Black Mages" => s(
            &[
                "Target opponent sacrifices a creature of their choice.",
                "Create a 0/1 black Wizard creature token with \"Whenever you cast a noncreature spell, this token deals 1 damage to each opponent.\"",
            ],
            |d, t| {
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                let effects = vec![
                    Effect::SacrificeCreatures { who: Who::TargetPlayer(0), n: 1 },
                    Effect::CreateToken { who: Who::You, def: t.wizard_ping, n: 1 },
                ];
                spell(d, vec![opp], effects);
            },
        ),
        "The Destined Black Mage" => s(
            &[
                "{B}, {T}: Another target creature you control gains deathtouch until end of turn.",
                "Whenever you cast a noncreature spell, The Destined Black Mage deals 1 damage to each opponent. If you have a full party, it deals 3 damage to each opponent instead.",
            ],
            |d, _| {
                let another = Filter { other: true, ..YOUR_CREATURE };
                activated(d, "{B}", true, vec![another], vec![Effect::Grant { slot: 0, keywords: Keywords::DEATHTOUCH }]);
                let ping = lane(LpBEffect::DamageEachOpponentFullParty { n: 1, full: 3 });
                on(d, When::YouCastNoncreature, vec![], vec![ping]);
            },
        ),
        "Transpose" => s(
            &[
                "Draw a card, then discard a card. You lose 1 life. If this spell was cast from your hand, create a 0/1 black Wizard creature token with \"Whenever you cast a noncreature spell, this token deals 1 damage to each opponent.\"",
                "Rebound",
            ],
            |d, t| {
                let effects = vec![
                    draw(1),
                    discard(1),
                    Effect::LoseLife { who: Who::You, n: 1 },
                    lane(LpBEffect::CreateTokenIfCastFromHand(t.wizard_ping)),
                    Effect::Rebound,
                ];
                spell(d, vec![], effects);
            },
        ),
        "Y'shtola Rhul" => s(
            &["At the beginning of your end step, exile target creature you control, then return it to the battlefield under its owner's control. Then if it's the first end step of the turn, there is an additional end step after this step."],
            |d, _| {
                let effects = vec![Effect::BlinkSlotToOwner(0), lane(LpBEffect::ExtraEndStepIfFirst)];
                on(d, When::EndStep { your_turn_only: true }, vec![YOUR_CREATURE], effects);
            },
        ),
        // ---- Baylen, the Haymaker (NL 427) ----
        "Artifact Mutation" => s(
            &["Destroy target artifact. It can't be regenerated. Create X 1/1 green Saproling creature tokens, where X is that artifact's mana value."],
            |d, t| {
                let destroy = LpBEffect::DestroyNoRegenTokensPerManaValue { slot: 0, def: t.saproling };
                spell(d, vec![ARTIFACT], vec![lane(destroy)]);
            },
        ),
        "Baylen, the Haymaker" => s(
            &[
                "Tap two untapped tokens you control: Add one mana of any color.",
                "Tap three untapped tokens you control: Draw a card.",
                "Tap four untapped tokens you control: Put three +1/+1 counters on Baylen. It gains trample until end of turn.",
            ],
            |d, _| {
                let your_token = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    any_permanent: true,
                    tokens_only: true,
                    controller: Controller::You,
                    ..Filter::ANY
                };
                let abilities = [
                    (2, vec![Effect::AddManaAnyColor]),
                    (3, vec![draw(1)]),
                    (4, vec![Effect::CountersSelf { n: 3 }, Effect::GrantSelf { keywords: Keywords::TRAMPLE }]),
                ];
                for (count, effects) in abilities {
                    // The player names each token (`ActivateWith`, then `Decision::TapNamedForCost`).
                    let n = activated(d, "", false, vec![], effects);
                    d.activated[n].tap_named_permanent = Some(your_token);
                    d.activated[n].tap_named_count = count;
                }
            },
        ),
        "Farmer Cotton" => s(
            &["When this creature enters, create X 1/1 white Halfling creature tokens and X Food tokens."],
            |d, t| {
                let effects = vec![
                    lane(LpBEffect::CreateTokensSourceX(t.halfling)),
                    lane(LpBEffect::CreateTokensSourceX(t.food)),
                ];
                on(d, When::Enters, vec![], effects);
            },
        ),
        "Jolene, the Plunder Queen" => s(
            &[
                "Whenever a player attacks one or more of your opponents, that attacking player creates a Treasure token.",
                "If you would create one or more Treasure tokens, instead create those tokens plus an additional Treasure token.",
                "Sacrifice five Treasures: Put five +1/+1 counters on Jolene.",
            ],
            |d, t| {
                // You attacking (always an opponent); with more than two players also anyone else
                // attacking one of your opponents, who gets the Treasure (game/mp_pd.rs).
                on(d, When::YouAttack, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
                let theirs = Effect::CreateToken { who: Who::ActivePlayer, def: t.treasure, n: 1 };
                on(d, When::MpPdOtherPlayerAttacksYourOpponents, vec![], vec![theirs]);
                d.treasures_plus_one = Some(t.treasure); // Xorn's replacement
                let n = activated(d, "", false, vec![], vec![Effect::CountersSelf { n: 5 }]);
                d.activated[n].sacrifice_subtype = Some("Treasure");
                d.activated[n].sacrifice_subtype_count = 5;
            },
        ),
        "Kher Keep" => s(
            &["{T}: Add {C}.", "{1}{R}, {T}: Create a 0/1 red Kobold creature token named Kobolds of Kher Keep."],
            |d, t| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                activated(d, "{1}{R}", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.kobold, n: 1 }]);
            },
        ),
        "Season of the Burrow" => s(
            &[
                "Choose up to five {P} worth of modes. You may choose the same mode more than once.",
                "{P} \u{2014} Create a 1/1 white Rabbit creature token.",
                "{P}{P} \u{2014} Exile target nonland permanent. Its controller draws a card.",
                "{P}{P}{P} \u{2014} Return target permanent card with mana value 3 or less from your graveyard to the battlefield with an indestructible counter on it.",
            ],
            |d, t| {
                // Every multiset of modes worth one to five {P} is one mode (15), as Rootcast
                // Apprenticeship's. A mode chosen twice has two separate "target" words, so both
                // may name the same object: neighbouring slots alternate `other` (a no-op for a
                // sorcery's targets), which keeps `Game::same_word_slots` from joining them.
                let nonland = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    nonland_permanents: true,
                    ..Filter::ANY
                };
                let card = Filter {
                    permanent_cards: true,
                    max_mana_value: Some(3),
                    ..graveyard_cards(false, Controller::You)
                };
                let mut sets = Vec::new();
                for returns in 0..=1u8 {
                    for exiles in 0..=2u8 {
                        for rabbits in 0..=5u8 {
                            let pips = rabbits + 2 * exiles + 3 * returns;
                            if pips == 0 || pips > 5 {
                                continue;
                            }
                            let mut targets = Vec::new();
                            let mut effects = Vec::new();
                            if rabbits > 0 {
                                effects.push(Effect::CreateToken { who: Who::You, def: t.rabbit, n: rabbits });
                            }
                            for _ in 0..exiles {
                                let slot = targets.len() as u8;
                                targets.push(Filter { other: slot % 2 == 1, ..nonland });
                                // Its controller draws as it's exiled (the draw first: the
                                // permanent's controller is still known).
                                effects.push(Effect::Draw { who: Who::ControllerOf(slot), n: 1 });
                                effects.push(Effect::Exile(slot));
                            }
                            for _ in 0..returns {
                                let slot = targets.len() as u8;
                                targets.push(Filter { other: slot % 2 == 1, ..card });
                                let k = Keywords::INDESTRUCTIBLE;
                                effects.push(Effect::ReturnWith { slot: Some(slot), counters: 0, subtype: None, keywords: k });
                            }
                            sets.push(Ability::new(targets, effects));
                        }
                    }
                }
                modes(d, sets);
            },
        ),
        "Springleaf Parade" => s(
            &[
                "When this enchantment enters, create X 1/1 colorless Shapeshifter creature tokens with changeling.",
                "Creature tokens you control have \"{T}: Add one mana of any color.\"",
            ],
            |d, t| {
                let shapeshifters = lane(LpBEffect::CreateTokensSourceX(t.shapeshifter_changeling_1));
                on(d, When::Enters, vec![], vec![shapeshifters]);
                d.lp_b.creature_tokens_tap_any_color = true;
            },
        ),
        "The Cabbage Merchant" => s(
            &[
                "Whenever an opponent casts a noncreature spell, create a Food token.",
                "Whenever a creature deals combat damage to you, sacrifice a Food token.",
                "Tap two untapped Foods you control: Add one mana of any color.",
            ],
            |d, t| {
                on(d, When::OpponentCastsNoncreature, vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]);
                on(d, When::CreatureDealsCombatDamageToYou, vec![], vec![lane(LpBEffect::SacrificeFoodToken)]);
                let food = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    any_permanent: true,
                    subtype: Some("Food"),
                    controller: Controller::You,
                    ..Filter::ANY
                };
                let n = activated(d, "", false, vec![], vec![Effect::AddManaAnyColor]);
                d.activated[n].tap_named_permanent = Some(food);
                d.activated[n].tap_named_count = 2;
            },
        ),
        "Wildfire Awakener" => s(
            &[
                "Convoke",
                "When this creature enters, create X 1/1 red Elemental creature tokens with \"Whenever this token becomes tapped, it deals 1 damage to target player.\"",
            ],
            |d, t| {
                d.mana_ext.convoke = true;
                on(d, When::Enters, vec![], vec![lane(LpBEffect::CreateTokensSourceX(t.elemental_tapped_ping))]);
            },
        ),
        _ => None,
    }
}

pub const PG_LP_B_SCRIPTED: &[&str] = &[
    "Bilbo's Gambit",
    "Bruna, the Fading Light",
    "Champions from Beyond",
    "Containment Priest",
    "Gauntlets of Light",
    "Linvala, Keeper of Silence",
    "Seal of Cleansing",
    "Secret Arcade // Dusty Parlor",
    "Brainsurge",
    "Read the Bones",
    "Black Mage's Rod",
    "Chrome Host Seedshark",
    "Circle of Power",
    "Cornered by Black Mages",
    "The Destined Black Mage",
    "Transpose",
    "Y'shtola Rhul",
    "Artifact Mutation",
    "Baylen, the Haymaker",
    "Farmer Cotton",
    "Jolene, the Plunder Queen",
    "Kher Keep",
    "Season of the Burrow",
    "Springleaf Parade",
    "The Cabbage Merchant",
    "Wildfire Awakener",
];
