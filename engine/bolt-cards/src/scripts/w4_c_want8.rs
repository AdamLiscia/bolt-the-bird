//! Cards push 4, core lane want8: Equipment and planeswalkers (bolt-core game/w4c_want8.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_want8.rs.

use super::*;
use bolt_core::{LpPdCheck, LpPdSlot};
use bolt_core::{W3cHEffect, W4cWant8Effect as Op, W4cWant8When as On};

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};
const YOUR_TOKEN: Filter = Filter {
    tokens_only: true,
    controller: Controller::You,
    ..PERMANENT
};
const YOUR_EQUIPMENT: Filter = Filter {
    subtype: Some("Equipment"),
    controller: Controller::You,
    ..ARTIFACT
};
const WORTHY: Filter = Filter {
    lp_pd_check: LpPdCheck::W4cWant8Worthy,
    ..YOUR_CREATURE
};
const THAT_CREATURE: Filter = Filter {
    triggering: true,
    ..CREATURE
};

fn op(e: Op) -> Effect {
    Effect::LaneW4cWant8(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Blacksmith's Skill" => s(
            &["Target permanent gains hexproof and indestructible until end of turn. If it's an artifact creature, it gets +2/+2 until end of turn."],
            |d, _| {
                let keywords = Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE);
                let pump = op(Op::PumpIfArtifactCreature { slot: 0, power: 2, toughness: 2 });
                spell(d, vec![PERMANENT], vec![Effect::Grant { slot: 0, keywords }, pump]);
            },
        ),
        "Caduceus, Staff of Hermes" => s(
            &[
                "Equipped creature has lifelink.",
                "As long as you have 30 or more life, equipped creature gets +5/+5 and has indestructible and \"Prevent all damage that would be dealt to this creature.\"",
                "Equip {W}{W}",
            ],
            |d, _| {
                attached(d, false, 0, 0, Keywords::LIFELINK);
                attached(d, false, 5, 5, Keywords::INDESTRUCTIBLE);
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::LifeAtLeast(30));
                d.mana_ext.w4c_want8.shields_equipped_at_30 = true;
                equip(d, "{W}{W}");
            },
        ),
        // Rev counters are its own kind (as Mace of the Valiant's charge counters).
        "Chainsaw" => s(
            &[
                "When this Equipment enters, it deals 3 damage to up to one target creature.",
                "Whenever one or more creatures die, put a rev counter on this Equipment.",
                "Equipped creature gets +X/+0, where X is the number of rev counters on this Equipment.",
                "Equip {3}",
            ],
            |d, _| {
                let ability = up_to(vec![CREATURE], vec![damage(3, Recipient::Target(0))]);
                d.triggers.push(Trigger { when: When::Enters, ability });
                on(d, When::W4cWant8(On::CreaturesDie), vec![], vec![Effect::KindCounterSelf(1)]);
                attached(d, false, 1, 0, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::PerKindCounter);
                equip(d, "{3}");
            },
        ),
        "Collective Inferno" => s(
            &[
                "Convoke",
                "As this enchantment enters, choose a creature type.",
                "Double all damage that sources you control of the chosen type would deal.",
            ],
            |d, _| {
                d.mana_ext.convoke = true;
                d.choose_creature_type = true;
                d.mana_ext.w4c_want8.doubles_chosen_type = true;
            },
        ),
        "Garruk, Veiled Butcher" => s(
            &[
                "If a creature an opponent controls would die, exile it instead.",
                "+2: Up to one target creature gets -4/-1 until your next turn.",
                "−2: Each player sacrifices a creature of their choice. If you sacrificed a creature this way, create a 4/4 green Beast creature token with trample.",
                "−3: Each opponent discards two cards. For each opponent who didn't discard two nonland cards this way, you draw a card.",
            ],
            |d, t| {
                d.opponents_creatures_die_exiled = true;
                let shrink = op(Op::PumpUntilYourNextTurn { slot: 0, power: -4, toughness: -1 });
                loyalty(d, 2, up_to(vec![CREATURE], vec![shrink]));
                let beast = op(Op::EachSacrificesCreatureThenToken { def: t.grown("beast_4_4_green_trample") });
                loyalty(d, -2, Ability::new(vec![], vec![beast]));
                loyalty(d, -3, Ability::new(vec![], vec![op(Op::EachOpponentDiscardsTwo)]));
            },
        ),
        "Hawkeye, Young Avenger" => s(
            &["If a source you control would deal noncombat damage to an opponent or a permanent an opponent controls, instead it deals that much damage plus X, where X is Hawkeye's power."],
            |d, _| d.mana_ext.w4c_want8.noncombat_plus_power = true,
        ),
        "Infiltration Lens" => s(
            &["Whenever equipped creature becomes blocked by a creature, you may draw two cards.", "Equip {1}"],
            |d, _| {
                may(d, When::W4cWant8(On::EquippedBlockedByCreature), vec![], vec![draw(2)]);
                equip(d, "{1}");
            },
        ),
        "Kaya, Spirits' Justice" => s(
            &[
                "Whenever one or more creatures you control and/or creature cards in your graveyard are put into exile, you may choose a creature card from among them. Until end of turn, target token you control becomes a copy of it, except it has flying.",
                "+2: Surveil 2, then exile a card from a graveyard.",
                "+1: Create a 1/1 white and black Spirit creature token with flying.",
                "−2: Exile target creature you control. For each other player, exile up to one target creature that player controls.",
            ],
            |d, t| {
                on(d, When::W4cWant8(On::YoursExiled), vec![YOUR_TOKEN], vec![op(Op::TokenBecomesExiledCard)]);
                let surveil = vec![Effect::Surveil { n: 2 }, op(Op::ExileCardFromAGraveyard)];
                loyalty(d, 2, Ability::new(vec![], surveil));
                let spirit = Effect::CreateToken { who: Who::You, def: t.spirit_wb, n: 1 };
                loyalty(d, 1, Ability::new(vec![], vec![spirit]));
                let mut targets = vec![YOUR_CREATURE];
                targets.extend(per_player(OPP_CREATURE, LpPdSlot::EachUpTo));
                let effects = (0..targets.len() as u8).map(Effect::Exile).collect();
                let mut a = Ability::new(targets, effects);
                a.min_targets = Some(1);
                loyalty(d, -2, a);
            },
        ),
        "Koth, Fire of Resistance" => s(
            &[
                "+2: Search your library for a basic Mountain card, reveal it, put it into your hand, then shuffle.",
                "−3: Koth deals damage to target creature equal to the number of Mountains you control.",
                "−7: You get an emblem with \"Whenever a Mountain you control enters, this emblem deals 4 damage to any target.\"",
            ],
            |d, _| {
                let mountain = SearchFor::LandTypes { types: land_types(&["Mountain"]), basic: true };
                loyalty(d, 2, Ability::new(vec![], vec![search(mountain, SearchTo::Hand)]));
                loyalty(d, -3, Ability::new(vec![CREATURE], vec![op(Op::DamagePerMountain { slot: 0 })]));
                // The emblem's trigger.
                let trigger = d.triggers.len();
                on(d, When::Never, vec![Filter::ANY], vec![damage(4, Recipient::Target(0))]);
                let when = When::W4cWant8(On::MountainEntersForEmblem);
                let emblem = Effect::Emblem(EmblemKind::Triggered { when, trigger });
                loyalty(d, -7, Ability::new(vec![], vec![emblem]));
            },
        ),
        "Mjölnir, Hammer of Thor" => s(
            &[
                "When Mjölnir enters, it deals 4 damage to up to one target creature.",
                "Double all damage equipped creature would deal.",
                "Equip worthy {1}",
                "{2}{R}, Discard this card: It deals 2 damage to each creature.",
            ],
            |d, _| {
                let ability = up_to(vec![CREATURE], vec![damage(4, Recipient::Target(0))]);
                d.triggers.push(Trigger { when: When::Enters, ability });
                d.mana_ext.w4c_want8.doubles_equipped = true;
                let n = activated(d, "{1}", false, vec![WORTHY], vec![Effect::Attach { slot: 0 }]);
                d.activated[n].sorcery = true;
                let each = Recipient::EachCreature { without_flying: false };
                let n = activated(d, "{2}{R}", false, vec![], vec![damage(2, each)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Reyav, Master Smith" => s(
            &["Whenever a creature you control that's enchanted or equipped attacks, that creature gains double strike until end of turn."],
            |d, _| {
                let double = Effect::Grant { slot: 0, keywords: Keywords::DOUBLE_STRIKE };
                on(d, When::W4cWant8(On::YourEnchantedOrEquippedAttacks), vec![THAT_CREATURE], vec![double]);
            },
        ),
        "Super-Soldier Serum" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +2/+2, has first strike and vigilance, and is a legendary Soldier in addition to its other types.",
                "Whenever enchanted creature attacks or blocks, attach any number of target Equipment you control to it.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 2, 2, Keywords::FIRST_STRIKE.with(Keywords::VIGILANCE));
                d.statics.last_mut().expect("just added").subtype = Some("Soldier");
                d.mana_ext.w4c_want8.makes_legendary = true;
                // "Any number": at most 12, as Sweet-Gum Recluse's.
                let ability = up_to(vec![YOUR_EQUIPMENT; 12], vec![op(Op::AttachTargetsToThatCreature)]);
                d.triggers.push(Trigger { when: When::W4cWant8(On::EnchantedAttacksOrBlocks), ability });
            },
        ),
        "Tezzeret the Seeker" => s(
            &[
                "+1: Untap up to two target artifacts.",
                "−X: Search your library for an artifact card with mana value X or less, put it onto the battlefield, then shuffle.",
                "−5: Artifacts you control become artifact creatures with base power and toughness 5/5 until end of turn.",
            ],
            |d, _| {
                let untap = vec![Effect::UntapTarget(0), Effect::UntapTarget(1)];
                loyalty(d, 1, up_to(vec![ARTIFACT, ARTIFACT], untap));
                let find = search(SearchFor::LpPaArtifactMvAtMostX, SearchTo::Battlefield { tapped: false });
                loyalty(d, bolt_core::card::LOYALTY_MINUS_X, Ability::new(vec![], vec![find]));
                let animate = op(Op::YourArtifactsBecomeCreatures { power: 5, toughness: 5 });
                loyalty(d, -5, Ability::new(vec![], vec![animate]));
            },
        ),
        "Vorpal Sword" => s(
            &[
                "Equipped creature gets +2/+0 and has deathtouch.",
                "{5}{B}{B}{B}: Until end of turn, this Equipment gains \"Whenever equipped creature deals combat damage to a player, that player loses the game.\"",
                "Equip {B}{B}",
            ],
            |d, _| {
                attached(d, false, 2, 0, Keywords::DEATHTOUCH);
                // The gained trigger.
                let trigger = d.triggers.len();
                on(d, When::Never, vec![], vec![Effect::LaneW3cH(W3cHEffect::ThatPlayerLoses)]);
                let gain = op(Op::GainsCombatDamageTrigger { trigger });
                activated(d, "{5}{B}{B}{B}", false, vec![], vec![gain]);
                equip(d, "{B}{B}");
            },
        ),
        _ => None,
    }
}

/// Lane want8's cards.
pub const W4_C_WANT8_SCRIPTED: &[&str] = &[
    "Blacksmith's Skill",
    "Caduceus, Staff of Hermes",
    "Chainsaw",
    "Collective Inferno",
    "Garruk, Veiled Butcher",
    "Hawkeye, Young Avenger",
    "Infiltration Lens",
    "Kaya, Spirits' Justice",
    "Koth, Fire of Resistance",
    "Mjölnir, Hammer of Thor",
    "Reyav, Master Smith",
    "Super-Soldier Serum",
    "Tezzeret the Seeker",
    "Vorpal Sword",
];
