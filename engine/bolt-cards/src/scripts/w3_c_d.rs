//! Cards push 3, lane C_D: cards unlocked by this lane's piece: cost reductions and discounts
//! (bolt-core game/w3c_d.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_c_d.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{
    LpJEffect, W3cDAbilities, W3cDAbilityCost, W3cDAmount, W3cDCond, W3cDCount, W3cDEffect, W3cDPermanents,
    W3cDSpellCost, W3cDSpells, W3cDWhose,
};

/// "This spell costs {n} less to cast if ..."
fn less_if(d: &mut CardDef, n: u8, cond: W3cDCond) {
    d.mana_ext.w3c_d.reduction = Some(W3cDAmount::If(cond, n));
}

/// "This spell costs {n} less to cast for each ..."
fn less_per(d: &mut CardDef, n: u8, count: W3cDCount) {
    d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(count, n));
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- "This spell costs {N} less to cast ..." ----
        "Eris, Roar of the Storm" => s(
            &[
                "This spell costs {2} less to cast for each different mana value among instant and sorcery cards in your graveyard.",
                "Flying, prowess",
                "Whenever you cast your second spell each turn, create a 4/4 red Dragon Elemental creature token with flying and prowess.",
            ],
            |d, t| {
                less_per(d, 2, W3cDCount::InstantSorceryManaValuesInYourGraveyard);
                d.keywords = d.keywords.with(Keywords::FLYING);
                on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
                let def = t.grown("dragon_elemental_4_4_red_flying_prowess");
                on(d, When::YouCastSecondSpell, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 1 }]);
            },
        ),
        "Octavia, Living Thesis" => s(
            &[
                "This spell costs {8} less to cast if you have eight or more instant and/or sorcery cards in your graveyard.",
                "Ward {8}",
                "Magecraft — Whenever you cast or copy an instant or sorcery spell, target creature has base power and toughness 8/8 until end of turn.",
            ],
            |d, _| {
                less_if(d, 8, W3cDCond::InstantsSorceriesInYourGraveyard(8));
                d.ward = ManaCost::parse("{8}");
                let big = Effect::BasePtEot { slot: 0, power: 8, toughness: 8 };
                on(d, When::YouCastOrCopyInstantOrSorcery, vec![CREATURE], vec![big]);
            },
        ),
        "Bitter Downfall" => s(
            &[
                "This spell costs {3} less to cast if it targets a creature that was dealt damage this turn.",
                "Destroy target creature. Its controller loses 2 life.",
            ],
            |d, _| {
                less_if(d, 3, W3cDCond::TargetsDamagedCreature);
                spell(d, vec![CREATURE], vec![Effect::Destroy(0), Effect::LoseLife { who: Who::ControllerOf(0), n: 2 }]);
            },
        ),
        "Seeds of Renewal" => s(
            &["Undaunted", "Return up to two target cards from your graveyard to your hand. Exile Seeds of Renewal."],
            |d, _| {
                less_per(d, 1, W3cDCount::Opponents);
                let f = graveyard_cards(false, Controller::You);
                d.spell = Some(up_to(vec![f, f], vec![Effect::Bounce(0), Effect::Bounce(1), Effect::ExileSourceSpell]));
            },
        ),
        "Coastal Breach" => s(&["Undaunted", "Return all nonland permanents to their owners' hands."], |d, _| {
            less_per(d, 1, W3cDCount::Opponents);
            spell(d, vec![], vec![Effect::BounceAllExceptLandsAndSubtypes(&[])]);
        }),
        "Avatar of Woe" => s(
            &[
                "If there are ten or more creature cards total in all graveyards, this spell costs {6} less to cast.",
                "{T}: Destroy target creature. It can't be regenerated.",
            ],
            |d, _| {
                less_if(d, 6, W3cDCond::CreatureCardsInAllGraveyards(10));
                activated(d, "", true, vec![CREATURE], vec![Effect::DestroyNoRegen(0)]);
            },
        ),
        "Winged Words" => s(
            &["This spell costs {1} less to cast if you control a creature with flying.", "Draw two cards."],
            |d, _| {
                less_if(d, 1, W3cDCond::CreatureWithFlying);
                spell(d, vec![], vec![draw(2)]);
            },
        ),
        "Bolt Bend" => s(
            &[
                "This spell costs {3} less to cast if you control a creature with power 4 or greater.",
                "Change the target of target spell or ability with a single target.",
            ],
            |d, _| {
                less_if(d, 3, W3cDCond::CreatureWithPower(4));
                let one = Filter { single_target: true, abilities: true, ..SPELL };
                spell(d, vec![one], vec![Effect::W3cPChangeTarget(0)]); // must change if it can (CR 115.7a, lane P)
            },
        ),
        "Walking Skyscraper" => s(
            &[
                "This spell costs {1} less to cast for each modified creature you control.",
                "This creature has hexproof as long as it's untapped.",
            ],
            |d, _| {
                less_per(d, 1, W3cDCount::YouControl(W3cDPermanents::ModifiedCreatures));
                d.lp_pd.hexproof_while_untapped = true;
            },
        ),
        "Lumbering Megasloth" => s(
            &[
                "This spell costs {1} less to cast for each counter among players and permanents.",
                "This creature enters tapped.",
            ],
            |d, _| {
                less_per(d, 1, W3cDCount::CountersAmongPlayersAndPermanents);
                d.enters_tapped = true;
            },
        ),
        "Fast Forward" => s(
            &[
                "This spell costs {1} less to cast for each opponent you attacked this turn.",
                "Goad all creatures your opponents control.",
            ],
            |d, _| {
                less_per(d, 1, W3cDCount::OpponentsYouAttackedThisTurn);
                spell(d, vec![], vec![Effect::LaneLpJ(LpJEffect::GoadEachCreatureOpponentsControl)]);
            },
        ),
        "Game Over" => s(
            &[
                "This spell costs {2} less to cast if a player's life total is less than or equal to half their starting life total.",
                "Destroy all creatures.",
            ],
            |d, _| {
                less_if(d, 2, W3cDCond::PlayerAtHalfLife);
                spell(d, vec![], vec![Effect::DestroyAllCreatures]);
            },
        ),
        "Tomik, Wielder of Law" => s(
            &[
                "Affinity for planeswalkers",
                "Whenever an opponent attacks with creatures, if two or more of those creatures are attacking you and/or planeswalkers you control, that opponent loses 3 life and you draw a card.",
            ],
            |d, _| {
                less_per(d, 1, W3cDCount::YouControl(W3cDPermanents::Planeswalkers));
                let lose = Effect::LoseLife { who: Who::ActivePlayer, n: 3 };
                on(d, When::OpponentAttacksWithAtLeastTwo, vec![], vec![lose, draw(1)]);
            },
        ),
        "Avenge" => s(
            &[
                "This spell costs {2} less to cast if a player attacked you during their last turn.",
                "Destroy all creatures. You gain 1 life for each creature destroyed this way.",
            ],
            |d, _| {
                less_if(d, 2, W3cDCond::PlayerAttackedYouLastTurn);
                spell(d, vec![], vec![Effect::LaneLpPa(bolt_core::LpPaEffect::DestroyAllCreaturesGainPerDestroyed)]);
            },
        ),
        "Traxos, Academy Guardian" => s(
            &["This spell costs {2} less to cast if you've cast a noncreature spell this turn.", "Prowess"],
            |d, _| {
                less_if(d, 2, W3cDCond::YouCastNoncreatureThisTurn);
                on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
            },
        ),
        // ---- "[Spells] [you, your opponents, anyone] cast cost {N} less (more) to cast." ----
        "Thalia, the Survivor" => s(&["Noncreature spells your opponents cast cost {1} more to cast."], |d, _| {
            d.mana_ext.w3c_d.spell_costs.push(W3cDSpellCost::opponents_more(W3cDSpells::Noncreature, W3cDAmount::Flat(1)));
        }),
        "Helm of Awakening" => s(&["Spells cost {1} less to cast."], |d, _| {
            let mut c = W3cDSpellCost::less(W3cDSpells::Any, W3cDAmount::Flat(1));
            c.whose = W3cDWhose::Anyone;
            d.mana_ext.w3c_d.spell_costs.push(c);
        }),
        "Aura of Silence" => s(
            &[
                "Artifact and enchantment spells your opponents cast cost {2} more to cast.",
                "Sacrifice this enchantment: Destroy target artifact or enchantment.",
            ],
            |d, _| {
                let c = W3cDSpellCost::opponents_more(W3cDSpells::ArtifactOrEnchantment, W3cDAmount::Flat(2));
                d.mana_ext.w3c_d.spell_costs.push(c);
                let n = activated(d, "", false, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Ezzaroot Channeler" => s(
            &[
                "Creature spells you cast cost {X} less to cast, where X is the amount of life you gained this turn.",
                "{T}: You gain 2 life.",
            ],
            |d, _| {
                let n = W3cDAmount::Per(W3cDCount::LifeYouGainedThisTurn, 1);
                d.mana_ext.w3c_d.spell_costs.push(W3cDSpellCost::less(W3cDSpells::Creature, n));
                activated(d, "", true, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
            },
        ),
        "Elderwood Scion" => s(
            &[
                "Spells you cast that target this creature cost {2} less to cast.",
                "Spells your opponents cast that target this creature cost {2} more to cast.",
            ],
            |d, _| {
                let two = W3cDAmount::Flat(2);
                d.mana_ext.w3c_d.spell_costs.push(W3cDSpellCost::less(W3cDSpells::TargetsSource, two));
                d.mana_ext.w3c_d.spell_costs.push(W3cDSpellCost::opponents_more(W3cDSpells::TargetsSource, two));
            },
        ),
        // The look as Eclipsed Elf's.
        "Director Nick Fury" => s(
            &[
                "Hero spells you cast cost {1} less to cast.",
                "Whenever you attack, look at the top four cards of your library. You may reveal a Hero card from among them and put that card into your hand. Put the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                let c = W3cDSpellCost::less(W3cDSpells::Subtype("Hero"), W3cDAmount::Flat(1));
                d.mana_ext.w3c_d.spell_costs.push(c);
                let look = Effect::LookAtTop {
                    n: 4,
                    pick: Pick::SubtypesAny(&["Hero"]),
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomRandom,
                };
                on(d, When::YouAttack, vec![], vec![look]);
            },
        ),
        // ---- "... you cast this turn cost {N} less to cast." ----
        "Rowan, Scion of War" => s(
            &["{T}: Spells you cast this turn that are black and/or red cost {X} less to cast, where X is the amount of life you lost this turn. Activate only as a sorcery."],
            |d, _| {
                let less = W3cDEffect::SpellsThisTurnLess {
                    spells: W3cDSpells::EitherColor(2, 3),
                    amount: W3cDAmount::Per(W3cDCount::LifeYouLostThisTurn, 1),
                    next: false,
                    fixed: true,
                };
                let n = activated(d, "", true, vec![], vec![Effect::LaneW3cD(less)]);
                d.activated[n].sorcery = true;
            },
        ),
        "Kaza, Roil Chaser" => s(
            &["{T}: The next instant or sorcery spell you cast this turn costs {X} less to cast, where X is the number of Wizards you control as this ability resolves."],
            |d, _| {
                let less = W3cDEffect::SpellsThisTurnLess {
                    spells: W3cDSpells::InstantOrSorcery,
                    amount: W3cDAmount::Per(W3cDCount::YouControl(W3cDPermanents::Subtype("Wizard")), 1),
                    next: true,
                    fixed: true,
                };
                activated(d, "", true, vec![], vec![Effect::LaneW3cD(less)]);
            },
        ),
        "Võx, Child of the Collective" => s(
            &["When Võx enters and at the beginning of your first main phase, the next artifact creature spell and the next Spacecraft spell you cast this turn have undaunted."],
            |d, _| {
                let next = |spells| {
                    Effect::LaneW3cD(W3cDEffect::SpellsThisTurnLess {
                        spells,
                        amount: W3cDAmount::Per(W3cDCount::Opponents, 1),
                        next: true,
                        fixed: false,
                    })
                };
                let both = vec![next(W3cDSpells::ArtifactCreature), next(W3cDSpells::Subtype("Spacecraft"))];
                on(d, When::Enters, vec![], both.clone());
                on(d, When::FirstMainPhaseYourTurn, vec![], both);
            },
        ),
        // ---- "This ability costs {N} less to activate ..." ----
        // As Mutavault's animation (`BecomeCreatureUntilEotWith`).
        "Mobilized District" => s(
            &[
                "{T}: Add {C}.",
                "{4}: This land becomes a 3/3 Citizen creature with vigilance until end of turn. It's still a land. This ability costs {1} less to activate for each legendary creature and planeswalker you control.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 3,
                    toughness: 3,
                    subtypes: &["Citizen"],
                    keywords: Keywords::VIGILANCE,
                    colors: None,
                    artifact: false,
                    all_creature_types: false,
                };
                let n = activated(d, "{4}", false, vec![], vec![animate]);
                let each = W3cDCount::YouControl(W3cDPermanents::LegendaryCreaturesAndPlaneswalkers);
                d.activated[n].w3c_d_less = Some(W3cDAmount::Per(each, 1));
            },
        ),
        "Towashi Guide-Bot" => s(
            &[
                "When this creature enters, put a +1/+1 counter on target creature you control.",
                "{4}, {T}: Draw a card. This ability costs {1} less to activate for each modified creature you control.",
            ],
            |d, _| {
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                let n = activated(d, "{4}", true, vec![], vec![draw(1)]);
                let each = W3cDCount::YouControl(W3cDPermanents::ModifiedCreatures);
                d.activated[n].w3c_d_less = Some(W3cDAmount::Per(each, 1));
            },
        ),
        "Belt of Giant Strength" => s(
            &[
                "Equipped creature has base power and toughness 10/10.",
                "Equip {10}. This ability costs {X} less to activate, where X is the power of the creature it targets.",
            ],
            |d, _| {
                d.statics.push(Static {
                    scope: Scope::Attached,
                    subtype: None,
                    lose_abilities: false,
                    base_pt: Some((10, 10)),
                    protection: [false; 5],
                    scale: None,
                    your_turn_only: false,
                    condition: None,
                    power: 0,
                    toughness: 0,
                    keywords: Keywords::NONE,
                    set_colors: None,
                    becomes_land: false,
                });
                equip(d, "{10}");
                let n = d.activated.len() - 1;
                d.activated[n].w3c_d_less = Some(W3cDAmount::Per(W3cDCount::PowerOfTarget, 1));
            },
        ),
        // ---- "[Abilities] cost {N} less (more) to activate." ----
        "Suppression Field" => s(
            &["Activated abilities cost {2} more to activate unless they're mana abilities."],
            |d, _| d.mana_ext.w3c_d.ability_costs.push(W3cDAbilityCost::more(W3cDWhose::Anyone, W3cDAbilities::NonMana, 2)),
        ),
        "Bladegraft Aspirant" => s(
            &[
                "Equipment spells you cast cost {1} less to cast.",
                "Activated abilities of Equipment you control that target this creature cost {1} less to activate.",
            ],
            |d, _| {
                let one = W3cDAmount::Flat(1);
                d.mana_ext.w3c_d.spell_costs.push(W3cDSpellCost::less(W3cDSpells::Subtype("Equipment"), one));
                let equipment = W3cDAbilities::OfSubtypeTargetingSource("Equipment");
                d.mana_ext.w3c_d.ability_costs.push(W3cDAbilityCost::less(equipment, one));
            },
        ),
        "Forensic Gadgeteer" => s(
            &[
                "Whenever you cast an artifact spell, investigate.",
                "Activated abilities of artifacts you control cost {1} less to activate. This effect can't reduce the mana in that cost to less than one mana.",
            ],
            |d, t| {
                on(d, When::YouCastArtifact, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
                let mut c = W3cDAbilityCost::less(W3cDAbilities::OfArtifacts, W3cDAmount::Flat(1));
                c.keeps_one = true;
                d.mana_ext.w3c_d.ability_costs.push(c);
            },
        ),
        "Fluctuator" => s(&["Cycling abilities you activate cost {2} less to activate."], |d, _| {
            d.mana_ext.w3c_d.ability_costs.push(W3cDAbilityCost::less(W3cDAbilities::Cycling, W3cDAmount::Flat(2)));
        }),
        "Convergence of Dominion" => s(
            &[
                "Dynastic Command Node — As long as you control your commander, activated abilities of cards in your graveyard cost {2} less to activate. This effect can't reduce the mana in that ability's activation cost to less than one mana.",
                "Translocation Protocols — {3}, {T}: Mill three cards.",
            ],
            |d, _| {
                let two = W3cDAmount::If(W3cDCond::YouControlYourCommander, 2);
                let mut c = W3cDAbilityCost::less(W3cDAbilities::OfGraveyardCards, two);
                c.keeps_one = true;
                d.mana_ext.w3c_d.ability_costs.push(c);
                activated(d, "{3}", true, vec![], vec![Effect::Mill { who: Who::You, n: 3 }]);
            },
        ),
        "Doc Aurlock, Grizzled Genius" => s(
            &[
                "Spells you cast from your graveyard or from exile cost {2} less to cast.",
                "Plotting cards from your hand costs {2} less.",
            ],
            |d, _| {
                let two = W3cDAmount::Flat(2);
                d.mana_ext.w3c_d.spell_costs.push(W3cDSpellCost::less(W3cDSpells::FromGraveyardOrExile, two));
                d.mana_ext.w3c_d.ability_costs.push(W3cDAbilityCost::less(W3cDAbilities::Plotting, two));
            },
        ),
        "Kopala, Warden of Waves" => s(
            &[
                "Spells your opponents cast that target a Merfolk you control cost {2} more to cast.",
                "Abilities your opponents activate that target a Merfolk you control cost {2} more to activate.",
            ],
            |d, _| {
                let two = W3cDAmount::Flat(2);
                d.mana_ext.w3c_d.spell_costs.push(W3cDSpellCost::opponents_more(W3cDSpells::TargetsYour("Merfolk"), two));
                let theirs = W3cDAbilities::TargetsYour("Merfolk");
                d.mana_ext.w3c_d.ability_costs.push(W3cDAbilityCost::more(W3cDWhose::Opponents, theirs, 2));
            },
        ),
        // ---- "... rather than pay this spell's mana cost." ----
        "Mine Collapse" => s(
            &[
                "If it's your turn, you may sacrifice a Mountain rather than pay this spell's mana cost.",
                "Mine Collapse deals 5 damage to target creature or planeswalker.",
            ],
            |d, _| {
                d.alt_cost = Some((ManaCost::default(), 0));
                d.mana_ext.w3c_d.alt_if = Some(W3cDCond::YourTurn);
                d.mana_ext.w3c_d.alt_sacrifice = Some("Mountain");
                spell(d, vec![CREATURE_OR_PLANESWALKER], vec![damage(5, Recipient::Target(0))]);
            },
        ),
        "Mogg Salvage" => s(
            &[
                "If an opponent controls an Island and you control a Mountain, you may cast this spell without paying its mana cost.",
                "Destroy target artifact.",
            ],
            |d, _| {
                d.alt_cost = Some((ManaCost::default(), 0));
                d.mana_ext.w3c_d.alt_if = Some(W3cDCond::OpponentAndYouControl("Island", "Mountain"));
                spell(d, vec![ARTIFACT], vec![Effect::Destroy(0)]);
            },
        ),
        "Whiplash Trap" => s(
            &[
                "If an opponent had two or more creatures enter the battlefield under their control this turn, you may pay {U} rather than pay this spell's mana cost.",
                "Return two target creatures to their owners' hands.",
            ],
            |d, _| {
                d.alt_cost = Some((ManaCost::parse("{U}").expect("cost"), 0));
                d.mana_ext.w3c_d.alt_if = Some(W3cDCond::OpponentHadCreaturesEnter(2));
                spell(d, vec![CREATURE, CREATURE], vec![Effect::Bounce(0), Effect::Bounce(1)]);
            },
        ),
        _ => None,
    }
}

pub const W3_C_D_SCRIPTED: &[&str] = &[
    "Eris, Roar of the Storm",
    "Octavia, Living Thesis",
    "Bitter Downfall",
    "Seeds of Renewal",
    "Coastal Breach",
    "Avatar of Woe",
    "Winged Words",
    "Bolt Bend",
    "Walking Skyscraper",
    "Lumbering Megasloth",
    "Fast Forward",
    "Game Over",
    "Tomik, Wielder of Law",
    "Avenge",
    "Traxos, Academy Guardian",
    "Thalia, the Survivor",
    "Rowan, Scion of War",
    "Helm of Awakening",
    "Aura of Silence",
    "Ezzaroot Channeler",
    "Elderwood Scion",
    "Director Nick Fury",
    "Kaza, Roil Chaser",
    "Võx, Child of the Collective",
    "Mobilized District",
    "Towashi Guide-Bot",
    "Belt of Giant Strength",
    "Suppression Field",
    "Bladegraft Aspirant",
    "Forensic Gadgeteer",
    "Fluctuator",
    "Convergence of Dominion",
    "Doc Aurlock, Grizzled Genius",
    "Kopala, Warden of Waves",
    "Mine Collapse",
    "Mogg Salvage",
    "Whiplash Trap",
];
