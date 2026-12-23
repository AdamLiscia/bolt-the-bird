//! Cards push 4, core piece "reduce": the precons' last cost reductions (bolt-core game/w3c_d.rs and
//! game/w4c_reduce.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_reduce.rs.

use super::*;
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAWho};
use bolt_core::{
    LpHEffect, W3cDAbilities, W3cDAbilityCost, W3cDAmount, W3cDCond, W3cDCount, W3cDEffect, W3cDSpellCost,
    W3cDSpells, W3cHCount, W3cHEffect, W3cHFrom, W3cHKinds, W4cReduceEffect,
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Tamiyo's Logbook" => s(
            &["{5}{U}, {T}: Draw a card. This ability costs {1} less to activate for each other artifact you control."],
            |d, _| {
                let n = activated(d, "{5}{U}", true, vec![], vec![draw(1)]);
                d.activated[n].w3c_d_less = Some(W3cDAmount::Per(W3cDCount::OtherArtifactsYouControl, 1));
            },
        ),
        "Professor Hojo" => s(
            &[
                "The first activated ability you activate during your turn that targets a creature you control costs {2} less to activate.",
                "Whenever one or more creatures you control become the target of an activated ability, draw a card. This ability triggers only once each turn.",
            ],
            |d, _| {
                let first = W3cDAbilities::FirstTargetingYourCreature;
                d.mana_ext.w3c_d.ability_costs.push(W3cDAbilityCost::less(first, W3cDAmount::Flat(2)));
                on(d, When::W4cReduceTargeted, vec![], vec![draw(1)]);
            },
        ),
        "Pteramander" => s(
            &[
                "{7}{U}: Adapt 4. This ability costs {1} less to activate for each instant and sorcery card in your graveyard.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::FLYING);
                let n = activated(d, "{7}{U}", false, vec![], vec![Effect::AdaptSelf(4)]);
                d.activated[n].w3c_d_less = Some(W3cDAmount::Per(W3cDCount::InstantsSorceriesInYourGraveyard, 1));
            },
        ),
        "Rumbleweed" => s(
            &[
                "This spell costs {1} less to cast for each land card in your graveyard.",
                "When this creature enters, other creatures you control get +3/+3 and gain trample until end of turn.",
            ],
            |d, _| {
                d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(W3cDCount::LandCardsInYourGraveyard, 1));
                d.keywords = d.keywords.with(Keywords::REACH).with(Keywords::VIGILANCE).with(Keywords::TRAMPLE);
                let pump = Effect::PumpOthersAndGrant { power: 3, toughness: 3, keywords: Keywords::TRAMPLE };
                on(d, When::Enters, vec![], vec![pump]);
            },
        ),
        "Blood for the Blood God!" => s(
            &[
                "This spell costs {1} less to cast for each creature that died this turn.",
                "Discard your hand, then draw eight cards. Blood for the Blood God! deals 8 damage to each opponent. Exile Blood for the Blood God!",
            ],
            |d, _| {
                d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(W3cDCount::CreaturesDiedThisTurn, 1));
                let burn = damage(8, Recipient::EachOpponent);
                spell(d, vec![], vec![Effect::YouDiscardHand, draw(8), burn, Effect::ExileSourceSpell]);
            },
        ),
        "Hour of Revelation" => s(
            &[
                "This spell costs {3} less to cast if there are ten or more nonland permanents on the battlefield.",
                "Destroy all nonland permanents.",
            ],
            |d, _| {
                d.mana_ext.w3c_d.reduction = Some(W3cDAmount::If(W3cDCond::NonlandPermanents(10), 3));
                spell(d, vec![], vec![Effect::LaneLpH(LpHEffect::DestroyAllNonland)]);
            },
        ),
        "Arm-Mounted Anchor" => s(
            &[
                "Equipped creature gets +2/+2 and has menace.",
                "Whenever equipped creature deals combat damage to a player, draw two cards. Then discard two cards unless you discard a Pirate card.",
                "Equip {2}. This ability costs {2} less to activate if you have one or fewer cards in hand.",
            ],
            |d, _| {
                attached(d, false, 2, 2, Keywords::MENACE);
                let discard = Effect::LaneW4cReduce(W4cReduceEffect::DiscardTwoUnless("Pirate"));
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![draw(2), discard]);
                equip(d, "{2}");
                let n = d.activated.len() - 1;
                d.activated[n].w3c_d_less = Some(W3cDAmount::If(W3cDCond::CardsInYourHandAtMost(1), 2));
            },
        ),
        "Sentry Bot" => s(
            &[
                "This spell costs {1} less to cast for each creature attacking you.",
                "When this creature enters, you get {E} for each creature attacking you.",
                "At the beginning of combat on your turn, you may pay {E}{E}{E}. If you do, put a +1/+1 counter on each creature you control.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::FLASH);
                d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(W3cDCount::CreaturesAttackingYou, 1));
                let energy = W3cAEffect::Run(W3cACount::AttackersOf(W3cAWho::You), W3cADo::Energy).effect();
                on(d, When::Enters, vec![], vec![energy]);
                const THEN: &[Effect] = &[Effect::CountersAll { who: Who::You, n: 1 }];
                let pay = Effect::LaneW3cH(W3cHEffect::MayPayEnergy { n: W3cHCount::Fixed(3), then: THEN });
                on(d, When::BeginCombatYourTurn, vec![], vec![pay]);
            },
        ),
        "Strong Back" => s(
            &[
                "Enchant creature",
                "Equip abilities you activate that target enchanted creature cost {3} less to activate.",
                "Aura spells you cast that target enchanted creature cost {3} less to cast.",
                "Enchanted creature gets +2/+2 for each Aura and Equipment attached to it.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                let three = W3cDAmount::Flat(3);
                let equips = W3cDAbilityCost::less(W3cDAbilities::EquipTargetingAttached, three);
                d.mana_ext.w3c_d.ability_costs.push(equips);
                let auras = W3cDSpellCost::less(W3cDSpells::AuraTargetingAttached, three);
                d.mana_ext.w3c_d.spell_costs.push(auras);
                attached(d, false, 2, 2, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::PerAuraOrEquipmentAttachedToIt);
            },
        ),
        "Ephara's Dispersal" => s(
            &[
                "This spell costs {2} less to cast if it targets an attacking creature.",
                "Return target creature to its owner's hand. Surveil 2.",
            ],
            |d, _| {
                d.mana_ext.w3c_d.reduction = Some(W3cDAmount::If(W3cDCond::TargetsAttackingCreature, 2));
                spell(d, vec![CREATURE], vec![Effect::Bounce(0), Effect::Surveil { n: 2 }]);
            },
        ),
        "Price of Fame" => s(
            &[
                "This spell costs {2} less to cast if it targets a legendary creature.",
                "Destroy target creature.",
                "Surveil 2.",
            ],
            |d, _| {
                d.mana_ext.w3c_d.reduction = Some(W3cDAmount::If(W3cDCond::TargetsLegendaryCreature, 2));
                spell(d, vec![CREATURE], vec![Effect::Destroy(0), Effect::Surveil { n: 2 }]);
            },
        ),
        "Savage Stomp" => s(
            &[
                "This spell costs {2} less to cast if it targets a Dinosaur you control.",
                "Put a +1/+1 counter on target creature you control. Then that creature fights target creature you don't control.",
            ],
            |d, _| {
                d.mana_ext.w3c_d.reduction = Some(W3cDAmount::If(W3cDCond::TargetsYour("Dinosaur"), 2));
                let effects = vec![Effect::Counters { slot: 0, n: 1 }, Effect::FightBetween { a: 0, b: 1 }];
                spell(d, vec![YOUR_CREATURE, OPP_CREATURE], effects);
            },
        ),
        "Mutated Cultist" => s(
            &[
                "Devoid",
                "When you cast this spell, remove all counters from up to one target permanent or opponent. The next spell you cast this turn costs {1} less to cast for each counter removed this way.",
            ],
            |d, _| {
                d.colors = [false; 5]; // devoid (CR 702.114a)
                d.keywords = d.keywords.with(Keywords::DEATHTOUCH);
                let target = Filter { any_permanent: true, w4c_reduce_opponent_player: true, ..Filter::ANY };
                let remove = W3cHEffect::RemoveAll { from: W3cHFrom::Slot(0), kinds: W3cHKinds::Any };
                let less = W3cDEffect::SpellsThisTurnLess {
                    spells: W3cDSpells::Any,
                    amount: W3cDAmount::Per(W3cDCount::CountersRemoved, 1),
                    next: true,
                    fixed: true,
                };
                let effects = vec![Effect::LaneW3cH(remove), Effect::LaneW3cD(less)];
                d.triggers.push(Trigger { when: When::YouCastThis, ability: up_to(vec![target], effects) });
            },
        ),
        "Nyxborn Behemoth" => s(
            &[
                "This spell costs {X} less to cast, where X is the total mana value of noncreature enchantments you control.",
                "{1}{G}, Sacrifice another enchantment: This creature gains indestructible until end of turn.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::TRAMPLE);
                let count = W3cDCount::ManaValueOfYourNoncreatureEnchantments;
                d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(count, 1));
                let effects = vec![Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE }];
                let n = activated(d, "{1}{G}", false, vec![], effects);
                d.activated[n].w4c_sacrifice_enchantment = true; // game/w4c_addcost.rs
            },
        ),
        _ => None,
    }
}

pub const W4_C_REDUCE_SCRIPTED: &[&str] = &[
    "Tamiyo's Logbook",
    "Professor Hojo",
    "Pteramander",
    "Rumbleweed",
    "Blood for the Blood God!",
    "Hour of Revelation",
    "Arm-Mounted Anchor",
    "Sentry Bot",
    "Strong Back",
    "Ephara's Dispersal",
    "Price of Fame",
    "Savage Stomp",
    "Mutated Cultist",
    "Nyxborn Behemoth",
];
