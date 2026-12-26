//! Cards push 5, lane stdm1: the Standard meta cards core lane stdm1's pieces unlock (bolt-core
//! game/w5c_stdm1.rs), with the cards earlier lanes' pieces now cover. Card text:
//! assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_stdm1.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{LpPdCheck, W3cHKinds};
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAStat, W3cATo, W3cAWhat, W3cAWho};
use bolt_core::{
    G13Effect, LpPbEffect, W3cBAct, W3cBEffect, W3cBWho, W5cMeta6Effect, W5cMetaEffect, W5cPost1Count,
    W5cSmallCond, W5cStdm1Check, W5cStdm1Effect, W5cStdm1StaticCond, W5cStdm1When,
};

fn lane(e: W5cStdm1Effect) -> Effect {
    Effect::LaneW5cStdm1(e)
}

/// "Your speed." (core lane post1)
static SPEED: W3cACount = W3cACount::W5cPost1(W5cPost1Count::Speed);

/// "Max speed — This creature gets +P/+T and has [keywords]." (as core lane post1's cards)
fn max_static(d: &mut CardDef, power: i32, toughness: i32, keywords: Keywords) {
    static_on(d, Scope::This, false, keywords);
    let s = d.statics.last_mut().expect("just added");
    let max = StaticCondition::W5cSmallCountAtLeast(&SPEED, 4);
    (s.condition, s.power, s.toughness) = (Some(max), power, toughness);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- earlier lanes' pieces ----
        // As Gleaming Bastion (core lane meta5).
        "Hidden Lair" => s(
            &["{T}: Add {C}.", "{T}: Add {U} or {B}. Activate only if this land entered this turn or if you control a basic land."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.lp_pb.w5c_meta5.colors_if_new_or_basic = [false, true, true, false, false];
            },
        ),
        "Gathering Place" => s(
            &["{T}: Add {C}.", "{T}: Add {G} or {W}. Activate only if this land entered this turn or if you control a basic land."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.lp_pb.w5c_meta5.colors_if_new_or_basic = [true, false, false, false, true];
            },
        ),
        // Speed as core lane post1's cards.
        "Burnout Bashtronaut" => s(
            &["Start your engines!", "{2}: This creature gets +1/+0 until end of turn.", "Max speed \u{2014} This creature has double strike."],
            |d, _| {
                d.lp_pb.w5c_post1.start_engines = true;
                activated(d, "{2}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
                max_static(d, 0, 0, Keywords::DOUBLE_STRIKE);
            },
        ),
        // "Can't attack or block unless" as core lane post1's; delirium is core lane small's.
        "Patchwork Beastie" => s(
            &[
                "Delirium \u{2014} This creature can't attack or block unless there are four or more card types among cards in your graveyard.",
                "At the beginning of your upkeep, you may mill a card.",
            ],
            |d, _| {
                d.lp_pb.w5c_post1.fights_only_if = Some(Condition::W5cSmall(W5cSmallCond::Delirium));
                may(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Mill { who: Who::You, n: 1 }]);
            },
        ),
        "Tiger-Dillo" => s(
            &["This creature can't attack or block unless you control another creature with power 4 or greater."],
            |d, _| d.lp_pb.w5c_post1.fights_only_if = Some(Condition::ControlAnotherPowerAtLeast(4)),
        ),
        // The sacrifice as Khan, Vengeful Heart's (core lane meta6): `No` skips the rest.
        "The Sackville-Bagginses" => s(
            &[
                "When The Sackville-Bagginses enter, you may sacrifice another creature or artifact. If you do, draw a card and create a Treasure token.",
                "Whenever you sacrifice a token, target opponent loses 1 life.",
            ],
            |d, t| {
                let sac = Effect::LaneW5cMeta6(W5cMeta6Effect::MaySacrificeAnotherArtifactOrCreature);
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                on(d, When::Enters, vec![], vec![sac, draw(1), treasure]);
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                on(d, When::YouSacrificeToken, vec![opponent], vec![Effect::LoseLife { who: Who::TargetPlayer(0), n: 1 }]);
            },
        ),
        // ---- this lane's pieces ----
        "Georgiou, Terran Emperor" => s(
            &[
                "You don't lose the game for having 0 or less life.",
                "At the beginning of your end step, you lose 3 life and draw a card. Then if your life total is 0 or less, create ten 1/1 red Officer creature tokens.",
            ],
            |d, t| {
                d.lp_pb.w5c_stdm1.no_loss_for_life = true;
                let officers = lane(W5cStdm1Effect::TokensIfNoLife { def: t.grown("officer_1_1_red"), n: 10 });
                let fx = vec![Effect::LoseLife { who: Who::You, n: 3 }, draw(1), officers];
                on(d, When::EndStep { your_turn_only: true }, vec![], fx);
            },
        ),
        "Liliana the Faultless" => s(
            &[
                "Whenever another creature or planeswalker you control enters, you gain 1 life.",
                "{1}, {T}, Discard a card: Another target creature or planeswalker you control gains hexproof until end of turn.",
            ],
            |d, _| {
                let enters = When::LaneW5cStdm1(W5cStdm1When::AnotherCreatureOrPlaneswalkerYouControlEnters);
                on(d, enters, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
                let other = Filter { other: true, controller: Controller::You, ..CREATURE_OR_PLANESWALKER };
                let n = activated(d, "{1}", true, vec![other], vec![Effect::Grant { slot: 0, keywords: Keywords::HEXPROOF }]);
                d.activated[n].discard_any_card = true;
            },
        ),
        // The keyword is chosen as the spell resolves (`Mode(0)` double strike, `Mode(1)` lifelink).
        "Practiced Offense" => s(
            &[
                "Put a +1/+1 counter on each creature target player controls. Target creature gains your choice of double strike or lifelink until end of turn.",
                "Flashback {1}{W}",
            ],
            |d, _| {
                let counters = Effect::CountersAll { who: Who::TargetPlayer(0), n: 1 };
                spell(d, vec![Filter::PLAYER, CREATURE], vec![counters, lane(W5cStdm1Effect::DoubleStrikeOrLifelink(1))]);
                d.flashback = ManaCost::parse("{1}{W}");
            },
        ),
        // The shield counter as Diamond City's (core lane H).
        "Captain America, Super-Soldier" => s(
            &[
                "Captain America enters with a shield counter on him.",
                "As long as Captain America has a shield counter on him, you and other Heroes you control have hexproof.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                d.lp_pb.w3c_h.enters_with = Some((W3cHKinds::SHIELD, 1));
                d.lp_pb.w5c_stdm1.you_hexproof_while_shielded = true;
                static_on(d, Scope::OtherYourSubtype("Hero"), false, Keywords::HEXPROOF);
                let s = d.statics.last_mut().expect("just added");
                s.condition = Some(StaticCondition::W5cStdm1(W5cStdm1StaticCond::ShieldCounterOnThis));
            },
        ),
        // Empower Jace as Fatehold Charm's.
        "Rewrite Regrets" => s(
            &[
                "Return target creature or planeswalker card with mana value 6 or less from your graveyard to the battlefield.",
                "Empower Jace 2.",
            ],
            |d, t| {
                let card = Filter {
                    max_mana_value: Some(6),
                    lp_pd_check: LpPdCheck::W5cStdm1(W5cStdm1Check::CreatureOrPlaneswalkerCard),
                    ..graveyard_cards(false, Controller::You)
                };
                let empower = Effect::LaneLpPb(LpPbEffect::G13(G13Effect::EmpowerJace { n: 2, def: t.grown("jace_empower") }));
                spell(d, vec![card], vec![Effect::Reanimate(0), empower]);
            },
        ),
        "Molten Collapse" => s(
            &[
                "Choose one. If you descended this turn, you may choose both instead.",
                "\u{2022} Destroy target creature or planeswalker.",
                "\u{2022} Destroy target noncreature, nonland permanent with mana value 1 or less.",
            ],
            |d, _| {
                let small = Filter { max_mana_value: Some(1), noncreature: true, ..OPP_NONLAND.controlled_by(Controller::Any) };
                d.modes = vec![
                    Ability::new(vec![CREATURE_OR_PLANESWALKER], vec![Effect::Destroy(0)]),
                    Ability::new(vec![small], vec![Effect::Destroy(0)]),
                    Ability::new(vec![CREATURE_OR_PLANESWALKER, small], vec![Effect::Destroy(0), Effect::Destroy(1)]),
                ];
                d.lp_pb.w5c_stdm1.last_mode_needs_descended = true;
            },
        ),
        "Vengeful Tracker" => s(&["Whenever an opponent sacrifices an artifact, this creature deals 2 damage to them."], |d, _| {
            let sac = When::LaneW5cStdm1(W5cStdm1When::OpponentSacrificesArtifact);
            on(d, sac, vec![], vec![damage(2, Recipient::OpponentThatPlayer)]);
        }),
        "Meltstrider's Resolve" => s(
            &[
                "Enchant creature you control",
                "When this Aura enters, enchanted creature fights up to one target creature an opponent controls.",
                "Enchanted creature gets +0/+2 and can't be blocked by more than one creature.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![YOUR_CREATURE], vec![]));
                d.triggers.push(Trigger {
                    when: When::Enters,
                    ability: up_to(vec![OPP_CREATURE], vec![lane(W5cStdm1Effect::EnchantedFights(0))]),
                });
                attached(d, false, 0, 2, Keywords::NONE);
                d.lp_pb.w5c_stdm1.enchanted_max_one_blocker = true;
            },
        ),
        "Master of Barbs" => s(
            &["Whenever one or more opponents are dealt noncombat damage, creatures you control get +1/+0 until end of turn."],
            |d, _| {
                let when = When::LaneW5cStdm1(W5cStdm1When::OneOrMoreOpponentsDealtNoncombatDamage);
                on(d, when, vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 0 }]);
            },
        ),
        // Rev counters are its own kind (`kind_counters`).
        "Chainsaw" => s(
            &[
                "When this Equipment enters, it deals 3 damage to up to one target creature.",
                "Whenever one or more creatures die, put a rev counter on this Equipment.",
                "Equipped creature gets +X/+0, where X is the number of rev counters on this Equipment.",
                "Equip {3}",
            ],
            |d, _| {
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![CREATURE], vec![damage(3, Recipient::Target(0))]) });
                on(d, When::LaneW5cStdm1(W5cStdm1When::OneOrMoreCreaturesDie), vec![], vec![Effect::KindCounterSelf(1)]);
                attached(d, false, 1, 0, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::PerKindCounter);
                equip(d, "{3}");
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
                let when = When::LaneW5cStdm1(W5cStdm1When::AnotherPermanentYouControlLeavesYourTurnOnce);
                on(d, when, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("ally_1_1_white"), n: 1 }]);
            },
        ),
        // The X as Wildwood Mentor's (core lane cond): remembered as the trigger triggers.
        "Ajani's Anguish" => s(
            &["When this enchantment enters, it deals X damage to any target.", "Creatures you control have trample."],
            |d, _| {
                d.lp_pb.w5c_cond.enters_x_last_known = true;
                on(d, When::Enters, vec![Filter::ANY], vec![W3cAEffect::Run(W3cACount::X, W3cADo::Damage(W3cATo::Slot(0))).effect()]);
                static_on(d, Scope::YourCreatures, false, Keywords::TRAMPLE);
            },
        ),
        // The exile as Keen-Eyed Curator's (core lane meta1), whose list the return reads.
        "Ghost Vacuum" => s(
            &[
                "{T}: Exile target card from a graveyard.",
                "{6}, {T}, Sacrifice this artifact: Put each creature card exiled with this artifact onto the battlefield under your control with a flying counter on it. Each of them is a 1/1 Spirit in addition to its other types. Activate only as a sorcery.",
            ],
            |d, _| {
                let card = graveyard_cards(false, Controller::Any);
                activated(d, "", true, vec![card], vec![Effect::LaneW5cMeta(W5cMetaEffect::ExileTargetCardWithSource(0))]);
                let n = activated(d, "{6}", true, vec![], vec![lane(W5cStdm1Effect::ReturnExiledCreaturesAsSpirits)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        // Offspring as Manifold Mouse's; the token copy has the trigger too.
        "Pawpatch Recruit" => s(
            &[
                "Offspring {2}",
                "Whenever a creature you control becomes the target of a spell or ability an opponent controls, put a +1/+1 counter on target creature you control other than that creature.",
            ],
            |d, _| {
                d.offspring = ManaCost::parse("{2}");
                let other = Filter { lp_pd_check: LpPdCheck::W5cStdm1(W5cStdm1Check::NotExtra), ..YOUR_CREATURE };
                let when = When::LaneW5cStdm1(W5cStdm1When::YourCreatureBecomesOpponentsTarget);
                on(d, when, vec![other], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        // The counters as Bloodcrazed Paladin's (core lane A).
        "Callous Sell-Sword // Burn Together" => s(
            &[
                "This creature enters with a +1/+1 counter on it for each creature that died under your control this turn.",
                "Omen: Target creature you control deals damage equal to its power to any other target. Then sacrifice it.",
            ],
            |d, _| {
                d.subsystems.w3c_a.counts_deaths = true;
                d.subsystems.w3c_a.enters_counters = Some(W3cACount::CreaturesDied(W3cAWho::You, false));
                let other = Filter { lp_pd_check: LpPdCheck::W5cStdm1(W5cStdm1Check::NotFirstTarget), ..Filter::ANY };
                let burn = vec![Effect::DamageEqualSlotPower { from: 0, to: 1 }, Effect::LaneW3cB(W3cBEffect::Must { who: W3cBWho::You, act: W3cBAct::SacrificeSlot(0), then: &[], otherwise: &[] })];
                omen(d, Ability::new(vec![YOUR_CREATURE, other], burn));
                d.adventure = true;
            },
        ),
        "Hearth Elemental // Stoke Genius" => s(
            &[
                "This spell costs {X} less to cast, where X is the number of cards in your graveyard that are instant cards, sorcery cards, and/or have an Adventure.",
                "Omen: Discard your hand, then draw two cards.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::W5cStdm1PerInstantSorceryOrAdventureInGraveyard);
                omen(d, Ability::new(vec![], vec![Effect::YouDiscardHand, draw(2)]));
                d.adventure = true;
            },
        ),
        "Thranduil's Company" => s(
            &[
                "As long as you control another Elf, you may play an additional land on each of your turns.",
                "Landfall — Whenever a land you control enters, put two +1/+1 counters on target creature you control. It gains vigilance until end of turn.",
            ],
            |d, _| {
                d.lp_pb.w5c_stdm1.extra_land_with_another = Some("Elf");
                let grow = vec![Effect::Counters { slot: 0, n: 2 }, Effect::Grant { slot: 0, keywords: Keywords::VIGILANCE }];
                on(d, When::LandYouControlEnters, vec![YOUR_CREATURE], grow);
            },
        ),
        // "Choose target opponent": the discard as Render Speechless's.
        "Thought-Stalker Warlock" => s(
            &["When this creature enters, choose target opponent. If they lost life this turn, they reveal their hand, you choose a nonland card from it, and they discard that card. Otherwise, they discard a card."],
            |d, _| {
                let branch = lane(W5cStdm1Effect::IfTargetLostLife {
                    slot: 0,
                    then: &[Effect::ChooseDiscard { slot: 0 }],
                    otherwise: &[Effect::Discard { who: Who::TargetPlayer(0), n: 1 }],
                });
                on(d, When::Enters, vec![Filter::PLAYER.controlled_by(Controller::Opponent)], vec![branch]);
            },
        ),
        // Saddle as The Gitrog's; the sacrifice as Tyrant Guard's.
        "Bulwark Ox" => s(
            &[
                "Whenever this creature attacks while saddled, put a +1/+1 counter on target creature.",
                "Sacrifice this creature: Creatures you control with counters on them gain hexproof and indestructible until end of turn.",
                "Saddle 1",
            ],
            |d, _| {
                let when = When::LaneW5cStdm1(W5cStdm1When::AttacksWhileSaddled);
                on(d, when, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                let k = Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE);
                let n = activated(d, "", false, vec![], vec![Effect::GrantYourCreaturesWithCounters(k)]);
                d.activated[n].sacrifice_self = true;
                let n = activated(d, "", false, vec![], vec![Effect::BecomeSaddled]);
                d.activated[n].saddle = 1;
                d.activated[n].sorcery = true;
                d.activated[n].victim_in_extra = true;
            },
        ),
        // The Goblin Army as Moria's (lane T's goblin_army).
        "Azog, Moria's Ruin" => s(
            &["When Azog enters, destroy up to one other target creature. Its controller amasses Goblins X, where X is that creature's power. If you controlled that creature, draw a card."],
            |d, t| {
                let other = Filter { other: true, ..CREATURE };
                let fx = lane(W5cStdm1Effect::DestroyControllerAmasses { slot: 0, subtype: "Goblin", def: t.grown("goblin_army") });
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![other], vec![fx]) });
            },
        ),
        _ => None,
    }
}

pub const W5_STDM1_SCRIPTED: &[&str] = &[
    "Ghost Vacuum",
    "Hidden Lair",
    "Gathering Place",
    "Burnout Bashtronaut",
    "Patchwork Beastie",
    "Tiger-Dillo",
    "The Sackville-Bagginses",
    "Georgiou, Terran Emperor",
    "Liliana the Faultless",
    "Practiced Offense",
    "Captain America, Super-Soldier",
    "Rewrite Regrets",
    "Molten Collapse",
    "Vengeful Tracker",
    "Meltstrider's Resolve",
    "Master of Barbs",
    "Chainsaw",
    "Suki, Courageous Rescuer",
    "Ajani's Anguish",
    "Pawpatch Recruit",
    "Callous Sell-Sword // Burn Together",
    "Hearth Elemental // Stoke Genius",
    "Thranduil's Company",
    "Thought-Stalker Warlock",
    "Bulwark Ox",
    "Azog, Moria's Ruin",
];
