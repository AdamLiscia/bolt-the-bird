//! Push 4 core, lane ASL: "as long as ..." bonuses with new conditions (some from the graveyard), and
//! putting cards of a given kind from a hand or graveyard onto the battlefield.
//! Engine: bolt-core/src/game/w4c_asl.rs. Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_asl.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::StaticCondition;
use bolt_core::{W4cAslEffect, W4cAslFrom, W4cAslHaste, W4cAslKind, W4cAslPut, W4cAslStatic, W4cAslWhen};

fn asl(e: W4cAslEffect) -> Effect {
    Effect::LaneW4cAsl(e)
}

/// "You may put a [kinds] card from [from] onto the battlefield."
fn put_one(kinds: &'static [W4cAslKind], from: W4cAslFrom) -> Effect {
    asl(W4cAslEffect::Put(W4cAslPut::one(kinds, from)))
}

/// `attached`, only while `condition` holds.
fn attached_while(
    d: &mut CardDef,
    condition: StaticCondition,
    power: i32,
    toughness: i32,
    keywords: Keywords,
) {
    attached(d, false, power, toughness, keywords);
    d.statics.last_mut().expect("just added").condition = Some(condition);
}

const LEGENDARY: StaticCondition = StaticCondition::W4cAsl(W4cAslStatic::AttachedIsLegendary);

/// "As long as this card is in your graveyard and you control a [land], creatures you control have
/// [keyword]."
fn from_graveyard(d: &mut CardDef, land: &'static str, keyword: Keywords) {
    d.lp_pc.w4c_asl.graveyard_grant = Some((land, keyword));
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Anger" => s(
            &["As long as this card is in your graveyard and you control a Mountain, creatures you control have haste."],
            |d, _| from_graveyard(d, "Mountain", Keywords::HASTE),
        ),
        "Wonder" => s(
            &["As long as this card is in your graveyard and you control an Island, creatures you control have flying."],
            |d, _| from_graveyard(d, "Island", Keywords::FLYING),
        ),
        "Brawn" => s(
            &["As long as this card is in your graveyard and you control a Forest, creatures you control have trample."],
            |d, _| from_graveyard(d, "Forest", Keywords::TRAMPLE),
        ),
        "Champion's Helm" => s(
            &[
                "Equipped creature gets +2/+2.",
                "As long as equipped creature is legendary, it has hexproof.",
                "Equip {1}",
            ],
            |d, _| {
                attached(d, false, 2, 2, Keywords::NONE);
                attached_while(d, LEGENDARY, 0, 0, Keywords::HEXPROOF);
                equip(d, "{1}");
            },
        ),
        // The draw belongs to the creature's controller (it has the ability); so does the ward.
        "Combat Research" => s(
            &[
                "Enchant creature",
                "Enchanted creature has \"Whenever this creature deals combat damage to a player, draw a card.\"",
                "As long as enchanted creature is legendary, it gets +1/+1 and has ward {1}.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                on(d, When::W4cAsl(W4cAslWhen::AttachedDealsCombatDamageToPlayer), vec![], vec![draw(1)]);
                attached_while(d, LEGENDARY, 1, 1, Keywords::NONE);
                d.lp_pc.w4c_asl.ward_if_attached_legendary = Some(ManaCost::parse("{1}").expect("cost"));
            },
        ),
        "Tenza, Godo's Maul" => s(
            &[
                "Equipped creature gets +1/+1. As long as it's legendary, it gets an additional +2/+2. As long as it's red, it has trample.",
                "Equip {1}",
            ],
            |d, _| {
                attached(d, false, 1, 1, Keywords::NONE);
                attached_while(d, LEGENDARY, 2, 2, Keywords::NONE);
                attached_while(d, StaticCondition::AttachedIsColor(3), 0, 0, Keywords::TRAMPLE);
                equip(d, "{1}");
            },
        ),
        "Agent Frank Horrigan" => s(
            &[
                "Agent Frank Horrigan has indestructible as long as it attacked this turn.",
                "Whenever Agent Frank Horrigan enters or attacks, proliferate twice.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::INDESTRUCTIBLE);
                d.statics.last_mut().expect("just added").condition =
                    Some(StaticCondition::W4cAsl(W4cAslStatic::AttackedThisTurn));
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![], vec![Effect::Proliferate, Effect::Proliferate]);
                }
            },
        ),
        "Hero's Heirloom" => s(
            &[
                "Equipped creature gets +2/+1.",
                "As long as equipped creature is legendary, it has trample and haste.",
                "Equip {2}",
            ],
            |d, _| {
                attached(d, false, 2, 1, Keywords::NONE);
                attached_while(d, LEGENDARY, 0, 0, Keywords::TRAMPLE.with(Keywords::HASTE));
                equip(d, "{2}");
            },
        ),
        "Goblin Lackey" => s(
            &["Whenever this creature deals damage to a player, you may put a Goblin permanent card from your hand onto the battlefield."],
            |d, _| {
                let put = put_one(&[W4cAslKind::Subtype("Goblin")], W4cAslFrom::YourHand);
                on(d, When::W4cAsl(W4cAslWhen::DealsDamageToPlayer), vec![], vec![put]);
            },
        ),
        // The graveyard landfall as Hormagaunt Horde's.
        "Silvan Reveler" => s(
            &[
                "When this creature enters, draw a card, then discard a card. If you discard a land card this way, put it from your graveyard onto the battlefield tapped.",
                "Landfall — Whenever a land you control enters, you may pay {1}{G}{U}. If you do, return this card from your graveyard to your hand.",
            ],
            |d, _| {
                let loot = vec![
                    draw(1),
                    asl(W4cAslEffect::NoteDiscard),
                    discard(1),
                    asl(W4cAslEffect::PutDiscardedLandTapped),
                ];
                on(d, When::Enters, vec![], loot);
                d.gr_pc.graveyard_triggers = true;
                let pay = Effect::MayPay(ManaCost::parse("{1}{G}{U}").expect("cost"));
                on(d, When::GrPcGraveyardLandYouControlEnters, vec![], vec![pay, Effect::ReturnSelfToHand]);
            },
        ),
        // Every multiset of three modes is one mode (10), as Righteous Confluence (w3_d1). Slots of
        // the same mode differ in `other`, so that they may take the same permanent.
        "Eldrazi Confluence" => s(
            &[
                "Choose three. You may choose the same mode more than once.",
                "\u{2022} Target creature gets +3/-3 until end of turn.",
                "\u{2022} Exile target nonland permanent, then return it to the battlefield tapped under its owner's control.",
                "\u{2022} Create a 1/1 colorless Eldrazi Scion creature token with \"Sacrifice this token: Add {C}.\"",
            ],
            |d, t| {
                let nonland = Filter { controller: Controller::Any, ..OPP_NONLAND };
                let mut sets = Vec::new();
                for a in 0..3 {
                    for b in a..3 {
                        for c in b..3 {
                            let mut targets: Vec<Filter> = Vec::new();
                            let mut effects = Vec::new();
                            for i in [a, b, c] {
                                let slot = targets.len() as u8;
                                let other = slot % 2 == 1;
                                match i {
                                    0 => {
                                        targets.push(Filter { other, ..CREATURE });
                                        effects.push(Effect::Pump { slot, power: 3, toughness: -3 });
                                    }
                                    1 => {
                                        targets.push(Filter { other, ..nonland });
                                        effects.push(asl(W4cAslEffect::BlinkTapped(slot)));
                                    }
                                    _ => effects.push(Effect::CreateToken { who: Who::You, def: t.eldrazi_scion, n: 1 }),
                                }
                            }
                            sets.push(Ability::new(targets, effects));
                        }
                    }
                }
                modes(d, sets);
            },
        ),
        "Worldsoul's Rage" => s(
            &["Worldsoul's Rage deals X damage to any target. Put up to X land cards from your hand and/or graveyard onto the battlefield tapped."],
            |d, _| {
                let lands = W4cAslPut {
                    up_to_x: true,
                    tapped: true,
                    ..W4cAslPut::one(&[W4cAslKind::Land], W4cAslFrom::YourHandOrGraveyard)
                };
                spell(
                    d,
                    vec![Filter::ANY],
                    vec![Effect::DamageX { to: Recipient::Target(0) }, asl(W4cAslEffect::Put(lands))],
                );
            },
        ),
        "Sorin, Imperious Bloodlord" => s(
            &[
                "+1: Target creature you control gains deathtouch and lifelink until end of turn. If it's a Vampire, put a +1/+1 counter on it.",
                "+1: You may sacrifice a Vampire. When you do, Sorin deals 3 damage to any target and you gain 3 life.",
                "\u{2212}3: You may put a Vampire creature card from your hand onto the battlefield.",
            ],
            |d, _| {
                let grant = Effect::Grant { slot: 0, keywords: Keywords::DEATHTOUCH.with(Keywords::LIFELINK) };
                let counter = Effect::CountersSlotMoreIfSubtype { slot: 0, n: 0, subtype: "Vampire", subtype_n: 1 };
                loyalty(d, 1, Ability::new(vec![YOUR_CREATURE], vec![grant, counter]));
                on(
                    d,
                    When::Never,
                    vec![Filter::ANY],
                    vec![damage(3, Recipient::Target(0)), Effect::GainLife { who: Who::You, n: 3 }],
                );
                let sacrifice = asl(W4cAslEffect::MaySacrificeSubtype("Vampire"));
                loyalty(d, 1, Ability::new(vec![], vec![sacrifice, Effect::Reflexive(0)]));
                let put = put_one(&[W4cAslKind::CreatureOf("Vampire")], W4cAslFrom::YourHand);
                loyalty(d, -3, Ability::new(vec![], vec![put]));
            },
        ),
        "Incandescent Soulstoke" => s(
            &[
                "Other Elemental creatures you control get +1/+1.",
                "{1}{R}, {T}: You may put an Elemental creature card from your hand onto the battlefield. That creature gains haste until end of turn. Sacrifice it at the beginning of the next end step.",
            ],
            |d, _| {
                lord(d, "Elemental");
                on(d, When::Never, vec![], vec![asl(W4cAslEffect::SacrificeRemembered)]);
                let put = W4cAslPut {
                    haste: W4cAslHaste::UntilEndOfTurn,
                    sacrifice_trigger: Some(0),
                    ..W4cAslPut::one(&[W4cAslKind::CreatureOf("Elemental")], W4cAslFrom::YourHand)
                };
                activated(d, "{1}{R}", true, vec![], vec![asl(W4cAslEffect::Put(put))]);
            },
        ),
        "Soul of Windgrace" => s(
            &[
                "Whenever Soul of Windgrace enters or attacks, you may put a land card from a graveyard onto the battlefield tapped under your control.",
                "{G}, Discard a land card: You gain 3 life.",
                "{1}{R}, Discard a land card: Draw a card.",
                "{2}{B}, Discard a land card: Soul of Windgrace gains indestructible until end of turn. Tap it.",
            ],
            |d, _| {
                let land = W4cAslPut {
                    tapped: true,
                    ..W4cAslPut::one(&[W4cAslKind::Land], W4cAslFrom::AnyGraveyard)
                };
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![], vec![asl(W4cAslEffect::Put(land))]);
                }
                let tough = vec![Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE }, Effect::TapSelf];
                for (cost, effects) in [
                    ("{G}", vec![Effect::GainLife { who: Who::You, n: 3 }]),
                    ("{1}{R}", vec![draw(1)]),
                    ("{2}{B}", tough),
                ] {
                    let n = activated(d, cost, false, vec![], effects);
                    d.activated[n].discard_land_card = true;
                }
            },
        ),
        "Oviya, Automech Artisan" => s(
            &[
                "Each creature that's attacking one of your opponents has trample.",
                "{G}, {T}: You may put a creature or Vehicle card from your hand onto the battlefield. If you put an artifact onto the battlefield this way, put two +1/+1 counters on it.",
            ],
            |d, _| {
                static_on(d, Scope::W4cAslAttackingYourOpponents, false, Keywords::TRAMPLE);
                let put = W4cAslPut {
                    counters_if_artifact: 2,
                    ..W4cAslPut::one(&[W4cAslKind::Creature, W4cAslKind::Subtype("Vehicle")], W4cAslFrom::YourHand)
                };
                activated(d, "{G}", true, vec![], vec![asl(W4cAslEffect::Put(put))]);
            },
        ),
        // ---- Part 3: cards these pieces make possible ----
        "Meek Attack" => s(
            &["{1}{R}: You may put a creature card with total power and toughness 5 or less from your hand onto the battlefield. That creature gains haste. At the beginning of the next end step, sacrifice that creature."],
            |d, _| {
                on(d, When::Never, vec![], vec![asl(W4cAslEffect::SacrificeRemembered)]);
                let put = W4cAslPut {
                    haste: W4cAslHaste::Gains,
                    sacrifice_trigger: Some(0),
                    ..W4cAslPut::one(&[W4cAslKind::CreatureTotalAtMost(5)], W4cAslFrom::YourHand)
                };
                activated(d, "{1}{R}", false, vec![], vec![asl(W4cAslEffect::Put(put))]);
            },
        ),
        "Vault 101: Birthday Party" => s(
            &[
                "I — Create a 1/1 white Human Soldier creature token and a Food token.",
                "II, III — You may put an Aura or Equipment card from your hand or graveyard onto the battlefield. If an Equipment is put onto the battlefield this way, you may attach it to a creature you control.",
            ],
            |d, t| {
                let token = |def| Effect::CreateToken { who: Who::You, def, n: 1 };
                chapter(d, 1, Ability::new(vec![], vec![token(t.human_soldier), token(t.food)]));
                for n in [2, 3] {
                    let put = put_one(
                        &[W4cAslKind::Subtype("Aura"), W4cAslKind::Subtype("Equipment")],
                        W4cAslFrom::YourHandOrGraveyard,
                    );
                    chapter(d, n, Ability::new(vec![], vec![put, asl(W4cAslEffect::MayAttachPutEquipment)]));
                }
            },
        ),
        "Moira and Teshar" => s(
            &["Whenever you cast a historic spell, return target nonland permanent card from your graveyard to the battlefield. It gains haste. Exile it at the beginning of the next end step. If it would leave the battlefield, exile it instead of putting it anywhere else."],
            |d, _| {
                let card = Filter { permanent_cards: true, nonland_cards: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::LpPcYouCastHistoric, vec![card], vec![asl(W4cAslEffect::ReturnSlotUnearthed(0))]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_ASL_SCRIPTED: &[&str] = &[
    "Agent Frank Horrigan",
    "Anger",
    "Brawn",
    "Champion's Helm",
    "Combat Research",
    "Eldrazi Confluence",
    "Goblin Lackey",
    "Hero's Heirloom",
    "Incandescent Soulstoke",
    "Meek Attack",
    "Moira and Teshar",
    "Oviya, Automech Artisan",
    "Silvan Reveler",
    "Sorin, Imperious Bloodlord",
    "Soul of Windgrace",
    "Tenza, Godo's Maul",
    "Vault 101: Birthday Party",
    "Wonder",
    "Worldsoul's Rage",
];
