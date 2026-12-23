//! Cards push 4, core lane addcost: extra and alternative costs of casting a spell. The rules are
//! bolt-core game/w4c_addcost.rs. Card text: assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_addcost.rs.

use super::*;
use bolt_core::{
    LpPaEffect, LpPdSlot, W4cAddcostEffect, W4cAdditional, W4cObjects, W4cPay, W4cPermanents, W4cSpells,
};

const NONLAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    nonland_permanents: true,
    ..Filter::ANY
};
const TAPPED: Filter = Filter {
    tapped_only: true,
    ..CREATURE
};
const BIG: Filter = Filter {
    creature_min_power: Some(4),
    ..CREATURE
};
const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

const SACRIFICE_CREATURE: W4cPay = W4cPay::Sacrifice(W4cPermanents::Creature);
const SACRIFICE_ARTIFACT_OR_CREATURE: W4cPay = W4cPay::Sacrifice(W4cPermanents::ArtifactOrCreature);

fn lane(e: W4cAddcostEffect) -> Effect {
    Effect::LaneW4cAddcost(e)
}

fn cost(c: &str) -> ManaCost {
    ManaCost::parse(c).expect("cost")
}

/// "As an additional cost to cast this spell, [`pay` `n` objects]."
fn must(d: &mut CardDef, pay: W4cPay, n: u8) {
    d.mana_ext.w4c_addcost.additional = W4cAdditional::Must(W4cObjects::new(pay, n));
}

/// "Kicker—[`pay` one object]" with "-2/-2 ... if this spell was kicked, `kicked` instead".
fn shrink(d: &mut CardDef, kicked: i32) {
    let pump = |n| Effect::Pump {
        slot: 0,
        power: n,
        toughness: n,
    };
    let kicker = W4cObjects::new(SACRIFICE_ARTIFACT_OR_CREATURE, 1);
    d.mana_ext.w4c_addcost.additional = W4cAdditional::Kicker(kicker);
    spell(d, vec![CREATURE], vec![pump(-2)]);
    d.kicked_spell = Some(Ability::new(vec![CREATURE], vec![pump(kicked)]));
}

/// "Sacrifice [a permanent] or pay {mana}. Destroy target ...".
fn kill_or_pay(d: &mut CardDef, what: W4cPermanents, mana: &str, target: Filter) {
    let objects = W4cObjects::new(W4cPay::Sacrifice(what), 1);
    d.mana_ext.w4c_addcost.additional = W4cAdditional::Or(objects, cost(mana));
    spell(d, vec![target], vec![Effect::Destroy(0)]);
}

/// "Web-slinging {cost}" (CR 702.188).
fn web_slinging(d: &mut CardDef, c: &str) {
    d.mana_ext.w4c_addcost.web_slinging = Some(cost(c));
}

/// One mode of a spell that may choose several: the targets it needs and what it does with them,
/// given its first target's slot.
type Mode<'a> = (Vec<Filter>, &'a dyn Fn(u8) -> Effect);

/// The modes numbered in `set`, chosen together, in the order printed (CR 700.2).
fn together(all: &[Mode], set: &[usize]) -> Ability {
    let (mut targets, mut effects) = (Vec::new(), Vec::new());
    for &k in set {
        effects.push((all[k].1)(targets.len() as u8));
        targets.extend(all[k].0.iter().copied());
    }
    Ability::new(targets, effects)
}

const ONE_OR_MORE_OF_THREE: [&[usize]; 7] = [&[0], &[1], &[2], &[0, 1], &[0, 2], &[1, 2], &[0, 1, 2]];

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- objects as an additional cost ----
        // The stack entry's amount is the sacrificed creature's power as it last existed.
        "Fling" => s(
            &[
                "As an additional cost to cast this spell, sacrifice a creature.",
                "Fling deals damage equal to the sacrificed creature's power to any target.",
            ],
            |d, _| {
                must(d, SACRIFICE_CREATURE, 1);
                spell(d, vec![Filter::ANY], vec![Effect::DamageAmountToAny(0)]);
            },
        ),
        "Skeletal Scrying" => s(
            &[
                "As an additional cost to cast this spell, exile X cards from your graveyard.",
                "You draw X cards and you lose X life.",
            ],
            |d, _| {
                d.mana_ext.w4c_addcost.additional = W4cAdditional::Must(W4cObjects::x(W4cPay::ExileFromGraveyard));
                spell(d, vec![], vec![Effect::DrawX, lane(W4cAddcostEffect::YouLoseXLife)]);
            },
        ),
        "Trash for Treasure" => s(
            &[
                "As an additional cost to cast this spell, sacrifice an artifact.",
                "Return target artifact card from your graveyard to the battlefield.",
            ],
            |d, _| {
                must(d, W4cPay::Sacrifice(W4cPermanents::Artifact), 1);
                let artifact = Filter { artifact_cards: true, ..graveyard_cards(false, Controller::You) };
                spell(d, vec![artifact], vec![Effect::Reanimate(0)]);
            },
        ),
        "Eliminate the Competition" => s(
            &["As an additional cost to cast this spell, sacrifice X creatures.", "Destroy X target creatures."],
            |d, _| {
                d.mana_ext.w4c_addcost.additional = W4cAdditional::Must(W4cObjects::x(SACRIFICE_CREATURE));
                let mut a = up_to(vec![CREATURE; 20], (0..20).map(Effect::Destroy).collect());
                a.targets_exactly_x = true;
                d.spell = Some(a);
            },
        ),
        "Stir Up Trouble" => s(
            &[
                "As an additional cost to cast this spell, sacrifice an artifact or creature or pay {4}.",
                "Destroy target creature.",
            ],
            |d, _| kill_or_pay(d, W4cPermanents::ArtifactOrCreature, "{4}", CREATURE),
        ),
        "Deadly Precision" => s(
            &[
                "As an additional cost to cast this spell, pay {4} or sacrifice an artifact or creature.",
                "Destroy target creature.",
            ],
            |d, _| kill_or_pay(d, W4cPermanents::ArtifactOrCreature, "{4}", CREATURE),
        ),
        "Silence the Echo" => s(
            &[
                "As an additional cost to cast this spell, sacrifice a creature or planeswalker or pay {3}.",
                "Destroy target creature or planeswalker.",
            ],
            |d, _| kill_or_pay(d, W4cPermanents::CreatureOrPlaneswalker, "{3}", CREATURE_OR_PLANESWALKER),
        ),
        "Goblin Grenade" => s(
            &[
                "As an additional cost to cast this spell, sacrifice a Goblin.",
                "Goblin Grenade deals 5 damage to any target.",
            ],
            |d, _| {
                must(d, W4cPay::Sacrifice(W4cPermanents::Subtype("Goblin")), 1);
                spell(d, vec![Filter::ANY], vec![damage(5, Recipient::Target(0))]);
            },
        ),
        "Magmatic Insight" => s(
            &["As an additional cost to cast this spell, discard a land card.", "Draw two cards."],
            |d, _| {
                must(d, W4cPay::Discard { land: true }, 1);
                spell(d, vec![], vec![draw(2)]);
            },
        ),
        "Grab the Prize" => s(
            &[
                "As an additional cost to cast this spell, discard a card.",
                "Draw two cards. If the discarded card wasn't a land card, Grab the Prize deals 2 damage to each opponent.",
            ],
            |d, _| {
                must(d, W4cPay::Discard { land: false }, 1);
                const BURN: &[Effect] = &[Effect::Damage {
                    amount: 2,
                    kicked: None,
                    to: Recipient::EachOpponent,
                }];
                spell(d, vec![], vec![draw(2), lane(W4cAddcostEffect::IfNonlandDiscarded(BURN))]);
            },
        ),
        "Rite of Oblivion" => s(
            &[
                "As an additional cost to cast this spell, sacrifice a nonland permanent.",
                "Exile target nonland permanent.",
                "Flashback {2}{W}{B}",
            ],
            |d, _| {
                must(d, W4cPay::Sacrifice(W4cPermanents::Nonland), 1);
                spell(d, vec![NONLAND], vec![Effect::Exile(0)]);
                d.flashback = Some(cost("{2}{W}{B}"));
            },
        ),
        // X target permanents as Distorting Wake (w3_d10).
        "Immoral Bargain" => s(
            &[
                "As an additional cost to cast this spell, sacrifice X creatures.",
                "Destroy X target nonland permanents.",
            ],
            |d, _| {
                d.mana_ext.w4c_addcost.additional = W4cAdditional::Must(W4cObjects::x(SACRIFICE_CREATURE));
                let mut a = up_to(vec![NONLAND; 20], (0..20).map(Effect::Destroy).collect());
                a.targets_exactly_x = true;
                d.spell = Some(a);
            },
        ),
        "Pumpkin Bombardment" => s(
            &[
                "As an additional cost to cast this spell, discard a card or pay {2}.",
                "Pumpkin Bombardment deals 3 damage to target creature.",
            ],
            |d, _| {
                let discard = W4cObjects::new(W4cPay::Discard { land: false }, 1);
                d.mana_ext.w4c_addcost.additional = W4cAdditional::Or(discard, cost("{2}"));
                spell(d, vec![CREATURE], vec![damage(3, Recipient::Target(0))]);
            },
        ),
        "Soaring Stoneglider" => s(
            &["As an additional cost to cast this spell, exile two cards from your graveyard or pay {1}{W}."],
            |d, _| {
                let exile = W4cObjects::new(W4cPay::ExileFromGraveyard, 2);
                d.mana_ext.w4c_addcost.additional = W4cAdditional::Or(exile, cost("{1}{W}"));
            },
        ),
        "My Precious // Allure of Power" => s(
            &[
                "Equipped creature has hexproof and can't be blocked.",
                "Equip\u{2014}{2}, Pay 2 life.",
                "Omen: As an additional cost to cast this spell, sacrifice a creature.",
                "Omen: Draw two cards.",
            ],
            |d, _| {
                attached(d, false, 0, 0, Keywords::HEXPROOF.with(Keywords::UNBLOCKABLE));
                equip(d, "{2}");
                d.activated.last_mut().expect("equip").life = 2;
                omen(d, Ability::new(vec![], vec![draw(2)]));
                d.adventure = true;
                d.mana_ext.w4c_addcost.half = Some(W4cObjects::new(SACRIFICE_CREATURE, 1));
            },
        ),
        // ---- kickers ----
        "Eject the Warp Core" => s(
            &[
                "Kicker\u{2014}Sacrifice an artifact or creature.",
                "Target creature gets -2/-2 until end of turn. If this spell was kicked, that creature gets -6/-6 until end of turn instead.",
            ],
            |d, _| shrink(d, -6),
        ),
        "Stomped by the Foot" => s(
            &[
                "Kicker\u{2014}Sacrifice an artifact or creature.",
                "Target creature gets -2/-2 until end of turn. If this spell was kicked, that creature gets -5/-5 until end of turn instead.",
            ],
            |d, _| shrink(d, -5),
        ),
        "Vayne's Treachery" => s(
            &[
                "Kicker\u{2014}Sacrifice an artifact or creature.",
                "Target creature gets -2/-2 until end of turn. If this spell was kicked, that creature gets -6/-6 until end of turn instead.",
            ],
            |d, _| shrink(d, -6),
        ),
        "Chocobo Kick" => s(
            &[
                "Kicker\u{2014}Return a land you control to its owner's hand.",
                "Target creature you control deals damage equal to its power to target creature an opponent controls. If this spell was kicked, the creature you control deals twice that much damage instead.",
            ],
            |d, _| {
                let land = W4cObjects::new(W4cPay::Return(W4cPermanents::Land), 1);
                d.mana_ext.w4c_addcost.additional = W4cAdditional::Kicker(land);
                let bite = lane(W4cAddcostEffect::BiteTwiceIfKicked { from: 0, to: 1 });
                spell(d, vec![YOUR_CREATURE, OPP_CREATURE], vec![bite]);
            },
        ),
        "Thieving Skydiver" => s(
            &[
                "Kicker {X}. X can't be 0.",
                "When this creature enters, if it was kicked, gain control of target artifact with mana value X or less. If that artifact is an Equipment, attach it to this creature.",
            ],
            |d, _| {
                d.mana_ext.w4c_addcost.kicker_x = true;
                let artifact = Filter { mana_value_at_most_x: true, ..ARTIFACT };
                let steal = Effect::LaneLpPa(LpPaEffect::GainControl(0));
                let attach = lane(W4cAddcostEffect::AttachSlotToSourceIfEquipment(0));
                on_if(d, Condition::Kicked, vec![artifact], vec![steal, attach]);
            },
        ),
        // Modes 0-2 unkicked, then every set of them, none included ("any number"), kicked.
        "Inscription of Abundance" => s(
            &[
                "Kicker {2}{G}",
                "Choose one. If this spell was kicked, choose any number instead.",
                "\u{2022} Put two +1/+1 counters on target creature.",
                "\u{2022} Target player gains X life, where X is the greatest power among creatures they control.",
                "\u{2022} Target creature you control fights target creature you don't control.",
            ],
            |d, _| {
                let all: [Mode; 3] = [
                    (vec![CREATURE], &|slot| Effect::Counters { slot, n: 2 }),
                    (vec![Filter::PLAYER], &|slot| lane(W4cAddcostEffect::TargetGainsGreatestPower(slot))),
                    (vec![YOUR_CREATURE, OPP_CREATURE], &|a| Effect::FightBetween { a, b: a + 1 }),
                ];
                let unkicked = [&[0][..], &[1], &[2]];
                let kicked = std::iter::once(&[][..]).chain(ONE_OR_MORE_OF_THREE);
                d.modes = unkicked.into_iter().chain(kicked).map(|set| together(&all, set)).collect();
                let k = unkicked.len();
                d.mode_costs = (0..d.modes.len()).map(|m| cost(if m < k { "{0}" } else { "{2}{G}" })).collect();
                d.mana_ext.w4c_addcost.kicked_from = Some(k as u8);
            },
        ),
        // ---- escalate, tiered, strive ----
        "Collective Effort" => s(
            &[
                "Escalate\u{2014}Tap an untapped creature you control.",
                "Choose one or more \u{2014}",
                "\u{2022} Destroy target creature with power 4 or greater.",
                "\u{2022} Destroy target enchantment.",
                "\u{2022} Put a +1/+1 counter on each creature target player controls.",
            ],
            |d, _| {
                let all: [Mode; 3] = [
                    (vec![BIG], &Effect::Destroy),
                    (vec![ENCHANTMENT], &Effect::Destroy),
                    (vec![Filter::PLAYER], &|n| Effect::CountersAll { who: Who::TargetPlayer(n), n: 1 }),
                ];
                d.modes = ONE_OR_MORE_OF_THREE.iter().map(|set| together(&all, set)).collect();
                let e = &mut d.mana_ext.w4c_addcost;
                e.escalate = Some(W4cPay::Tap(W4cPermanents::Creature));
                e.modes_chosen = ONE_OR_MORE_OF_THREE.iter().map(|set| set.len() as u8).collect();
            },
        ),
        "Cloud's Limit Break" => s(
            &[
                "Tiered",
                "\u{2022} Cross-Slash \u{2014} {0} \u{2014} Destroy target tapped creature.",
                "\u{2022} Blade Beam \u{2014} {1} \u{2014} Destroy any number of target tapped creatures with different controllers.",
                "\u{2022} Omnislash \u{2014} {3}{W} \u{2014} Destroy all tapped creatures.",
            ],
            |d, _| {
                d.modes = vec![
                    Ability::new(vec![TAPPED], vec![Effect::Destroy(0)]),
                    up_to(per_player(TAPPED, LpPdSlot::EachUpTo), per_slot(TAPPED, Effect::Destroy)),
                    Ability::new(vec![], vec![lane(W4cAddcostEffect::DestroyAllTappedCreatures)]),
                ];
                d.mode_costs = ["{0}", "{1}", "{3}{W}"].map(cost).to_vec();
            },
        ),
        // The granted ability is trigger 0, which never triggers on the sorcery itself.
        "Launch the Fleet" => s(
            &[
                "Strive \u{2014} This spell costs {1} more to cast for each target beyond the first.",
                "Until end of turn, any number of target creatures each gain \"Whenever this creature attacks, create a 1/1 white Soldier creature token that's tapped and attacking.\"",
            ],
            |d, t| {
                const UP_TO: u8 = 30;
                let grant = |slot| Effect::GrantAttackTrigger { slot, trigger: 0 };
                d.spell = Some(up_to(vec![CREATURE; UP_TO as usize], (0..UP_TO).map(grant).collect()));
                d.mana_ext.w4c_addcost.strive = Some(cost("{1}"));
                let soldier = W4cAddcostEffect::CreateTokenAttacking { def: t.soldier };
                on(d, When::Attacks, vec![], vec![lane(soldier)]);
            },
        ),
        // ---- flashback costs ----
        "Deep Analysis" => s(
            &["Target player draws two cards.", "Flashback\u{2014}{1}{U}, Pay 3 life."],
            |d, _| {
                spell(d, vec![Filter::PLAYER], vec![Effect::Draw { who: Who::TargetPlayer(0), n: 2 }]);
                d.flashback = Some(cost("{1}{U}"));
                d.mana_ext.w4c_addcost.flashback_life = 3;
            },
        ),
        "Battle Screech" => s(
            &[
                "Create two 1/1 white Bird creature tokens with flying.",
                "Flashback\u{2014}Tap three untapped white creatures you control.",
            ],
            |d, t| {
                let birds = Effect::CreateToken { who: Who::You, def: t.grown("bird_1_1_white_flying"), n: 2 };
                spell(d, vec![], vec![birds]);
                d.flashback = Some(ManaCost::default());
                let white = W4cPay::Tap(W4cPermanents::CreatureOfColor(Color::White as u8));
                d.mana_ext.w4c_addcost.flashback_objects = Some(W4cObjects::new(white, 3));
            },
        ),
        // ---- life instead of mana ----
        "Demon of Fate's Design" => s(
            &[
                "Once during each of your turns, you may cast an enchantment spell by paying life equal to its mana value rather than paying its mana cost.",
                "{2}{B}, Sacrifice another enchantment: This creature gets +X/+0 until end of turn, where X is the sacrificed enchantment's mana value.",
            ],
            |d, _| {
                d.mana_ext.w4c_addcost.life_instead = Some(W4cSpells::Enchantment);
                let n = activated(d, "{2}{B}", false, vec![], vec![lane(W4cAddcostEffect::SourceGetsPowerX)]);
                d.activated[n].w4c_sacrifice_enchantment = true;
                d.activated[n].x_from_victim_mana_value = true;
            },
        ),
        "Anrakyr the Traveller" => s(
            &["Lord of the Pyrrhian Legions \u{2014} Whenever Anrakyr the Traveller attacks, you may cast an artifact spell from your hand or graveyard by paying life equal to its mana value rather than paying its mana cost."],
            |d, _| on(d, When::Attacks, vec![], vec![lane(W4cAddcostEffect::CastArtifactForLife)]),
        ),
        "Liesa, Shroud of Dusk" => s(
            &[
                "Rather than pay {2} for each previous time you've cast this spell from the command zone this game, pay 2 life that many times.",
                "Whenever a player casts a spell, they lose 2 life.",
            ],
            |d, _| {
                d.mana_ext.w4c_addcost.tax_in_life = true;
                on(d, When::YouCast, vec![], vec![Effect::LoseLife { who: Who::You, n: 2 }]);
                on(d, When::OpponentCasts, vec![], vec![Effect::LoseLife { who: Who::ThatPlayer, n: 2 }]);
            },
        ),
        // ---- timing ----
        "Rout" => s(
            &[
                "You may cast this spell as though it had flash if you pay {2} more to cast it.",
                "Destroy all creatures. They can't be regenerated.",
            ],
            |d, _| {
                d.mana_ext.w4c_addcost.flash_more = Some(cost("{2}"));
                spell(d, vec![], vec![Effect::DestroyAllCreaturesNoRegen]);
            },
        ),
        "Harbinger of the Tides" => s(
            &[
                "You may cast this spell as though it had flash if you pay {2} more to cast it.",
                "When this creature enters, you may return target tapped creature an opponent controls to its owner's hand.",
            ],
            |d, _| {
                d.mana_ext.w4c_addcost.flash_more = Some(cost("{2}"));
                let tapped = TAPPED.controlled_by(Controller::Opponent);
                may(d, When::Enters, vec![tapped], vec![Effect::Bounce(0)]);
            },
        ),
        // ---- ninjutsu ----
        "Yuriko, the Tiger's Shadow" => s(
            &[
                "Commander ninjutsu {U}{B}",
                "Whenever a Ninja you control deals combat damage to a player, reveal the top card of your library and put that card into your hand. Each opponent loses life equal to that card's mana value.",
            ],
            |d, _| {
                // One ability from the hand and the same one from the command zone (CR 702.49d).
                for from_command in [false, true] {
                    let enter = vec![lane(W4cAddcostEffect::CommanderNinjutsu)];
                    let n = activated(d, "{U}{B}", false, vec![], enter);
                    d.activated[n].w4c_ninjutsu = true;
                    d.activated[n].from_command_zone = from_command;
                    if !from_command {
                        d.lp_pb.g13_from_hand = Some(n);
                    }
                }
                let reveal = lane(W4cAddcostEffect::RevealTopToHandOpponentsLoseManaValue);
                on(d, When::LpPYourSubtypeDealsCombatDamageToPlayer("Ninja"), vec![], vec![reveal]);
            },
        ),
        // ---- web-slinging ----
        "Spider-Man, Brooklyn Visionary" => s(
            &[
                "Web-slinging {2}{G}",
                "When Spider-Man enters, search your library for a basic land card, put it onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                web_slinging(d, "{2}{G}");
                let land = search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true });
                on(d, When::Enters, vec![], vec![land]);
            },
        ),
        "Spider-Man, Web-Slinger" => s(&["Web-slinging {W}"], |d, _| web_slinging(d, "{W}")),
        "Spider-Man India" => s(
            &[
                "Web-slinging {1}{G}{W}",
                "Pavitr's Sev\u{101} \u{2014} Whenever you cast a creature spell, put a +1/+1 counter on target creature you control. It gains flying until end of turn.",
            ],
            |d, _| {
                web_slinging(d, "{1}{G}{W}");
                let effects = vec![
                    Effect::Counters { slot: 0, n: 1 },
                    Effect::Grant { slot: 0, keywords: Keywords::FLYING },
                ];
                on(d, When::YouCastCreature, vec![YOUR_CREATURE], effects);
            },
        ),
        "Spider-UK" => s(
            &[
                "Web-slinging {2}{W}",
                "At the beginning of your end step, if two or more creatures entered the battlefield under your control this turn, you draw a card and gain 2 life.",
            ],
            |d, _| {
                web_slinging(d, "{2}{W}");
                let effects = vec![draw(1), Effect::GainLife { who: Who::You, n: 2 }];
                let end = When::EndStep { your_turn_only: true };
                conditional(d, end, Condition::W4cAddcostCreaturesEntered(2), vec![], effects);
            },
        ),
        "Spiders-Man, Heroic Horde" => s(
            &[
                "Web-slinging {4}{G}{G}",
                "When Spiders-Man enters, if they were cast using web-slinging, you gain 3 life and create two 2/1 green Spider creature tokens with reach.",
            ],
            |d, t| {
                web_slinging(d, "{4}{G}{G}");
                let spiders = Effect::CreateToken { who: Who::You, def: t.grown("spider_2_1_green_reach"), n: 2 };
                let effects = vec![Effect::GainLife { who: Who::You, n: 3 }, spiders];
                conditional(d, When::Enters, Condition::W4cAddcostWebSlung, vec![], effects);
            },
        ),
        "Scarlet Spider, Ben Reilly" => s(
            &[
                "Web-slinging {R}{G}",
                "Sensational Save \u{2014} If Scarlet Spider was cast using web-slinging, he enters with X +1/+1 counters on him, where X is the mana value of the returned creature.",
            ],
            |d, _| {
                web_slinging(d, "{R}{G}");
                d.mana_ext.w4c_addcost.web_returned_x = true;
                d.enters_with_x_counters = true;
            },
        ),
        _ => None,
    }
}

pub const W4_C_ADDCOST_SCRIPTED: &[&str] = &[
    "Fling",
    "Trash for Treasure",
    "Skeletal Scrying",
    "Eliminate the Competition",
    "Stir Up Trouble",
    "Deadly Precision",
    "Silence the Echo",
    "Eject the Warp Core",
    "Rout",
    "Goblin Grenade",
    "Magmatic Insight",
    "Grab the Prize",
    "Rite of Oblivion",
    "Immoral Bargain",
    "Pumpkin Bombardment",
    "Soaring Stoneglider",
    "My Precious // Allure of Power",
    "Stomped by the Foot",
    "Vayne's Treachery",
    "Chocobo Kick",
    "Thieving Skydiver",
    "Inscription of Abundance",
    "Collective Effort",
    "Cloud's Limit Break",
    "Launch the Fleet",
    "Deep Analysis",
    "Battle Screech",
    "Demon of Fate's Design",
    "Anrakyr the Traveller",
    "Liesa, Shroud of Dusk",
    "Harbinger of the Tides",
    "Yuriko, the Tiger's Shadow",
    "Spider-Man, Brooklyn Visionary",
    "Spider-Man, Web-Slinger",
    "Spider-Man India",
    "Spider-UK",
    "Spiders-Man, Heroic Horde",
    "Scarlet Spider, Ben Reilly",
];
